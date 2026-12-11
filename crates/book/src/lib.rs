mod chapter_content;
mod encryption;
mod fingerprint;
mod open_error;
mod tree;

use std::collections::HashMap;
use std::fmt;
use std::path::Path;

use content::{
    Block, Chapter, ChapterIndex, LanguageTag, Picture, PictureFile, PictureHref, PictureSize,
};
pub use css::Column;
use css::Stylesheet;
use imagesize::ImageType;
use rbook::Epub;

use chapter_content::FilesOfBook;
pub use fingerprint::Fingerprint;
pub use open_error::{OpenError, OpenFailure};

const PICTURE_TYPES_THAT_CAN_BE_SHOWN: [ImageType; 5] = [
    ImageType::Png,
    ImageType::Jpeg,
    ImageType::Gif,
    ImageType::Webp,
    ImageType::Bmp,
];

const CHARACTER_THAT_NO_TEXT_HOLDS: char = '\0';
const START_OF_THE_MEDIA_TYPE_OF_A_PICTURE: &str = "image/";
const ENCRYPTION_FILE: &str = "/META-INF/encryption.xml";
const DEPTH_OF_THE_TOP_LEVEL: usize = 1;

enum ChapterSource {
    Picture(PictureFile),
    Markup(String),
}

struct FilesBesideChapter<'a> {
    epub: &'a Epub,
    chapter_href: String,
}

pub struct Book {
    epub: Epub,
    fingerprint: Fingerprint,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ContentsEntry {
    pub name: String,
    pub level: ContentsLevel,
    pub chapter: ChapterIndex,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct ContentsLevel(pub usize);

impl ContentsLevel {
    pub const TOP: ContentsLevel = ContentsLevel(0);
}

#[derive(Debug)]
pub struct ChapterError {
    reason: String,
}

impl Book {
    pub fn open(path: &Path) -> Result<Book, OpenError> {
        open_error::file_that_can_be_read(path)?;
        let epub = Epub::open(path)
            .map_err(|error| OpenError::of_file_that_rbook_refused(path, error.to_string()))?;
        let fingerprint = Fingerprint::of_file(path)
            .map_err(|error| OpenError::new(OpenFailure::FileCannotBeRead, error))?;
        let book = Book { epub, fingerprint };
        if let Some(href) = book.chapter_locked_by_drm() {
            return Err(OpenError::new(
                OpenFailure::LockedByDrm,
                format!("the chapter {href} is locked by DRM"),
            ));
        }
        let can_a_chapter_be_read = (0..book.chapter_count())
            .any(|index| book.source_of_chapter(ChapterIndex(index)).is_ok());
        if !can_a_chapter_be_read {
            return Err(OpenError::new(
                OpenFailure::Damaged,
                format!("none of the {} chapters can be read", book.chapter_count()),
            ));
        }
        Ok(book)
    }

    fn chapter_locked_by_drm(&self) -> Option<String> {
        let encryption_xml = self.epub.read_resource_str(ENCRYPTION_FILE).ok()?;
        let locked_hrefs = encryption::hrefs_locked_by_drm(&encryption_xml);
        (0..self.chapter_count())
            .filter_map(|index| self.epub.spine().get(index)?.manifest_entry())
            .map(|entry| encryption::href_from_the_archive_root(entry.href().as_str()))
            .find(|href| locked_hrefs.contains(href))
    }

    pub fn fingerprint(&self) -> &Fingerprint {
        &self.fingerprint
    }

    pub fn title(&self) -> Option<String> {
        self.epub
            .metadata()
            .title()
            .map(|title| title.value().to_string())
    }

    pub fn language(&self) -> Option<LanguageTag> {
        self.epub
            .metadata()
            .language()
            .map(|language| LanguageTag(language.value().to_string()))
    }

    pub fn chapter_count(&self) -> usize {
        self.epub.spine().len()
    }

    pub fn table_of_contents(&self) -> Vec<ContentsEntry> {
        let Some(root) = self.epub.toc().contents() else {
            return Vec::new();
        };
        let chapter_of_each_href: HashMap<String, ChapterIndex> = (0..self.chapter_count())
            .rev()
            .filter_map(|index| {
                let entry = self.epub.spine().get(index)?.manifest_entry()?;
                Some((entry.href().as_str().to_string(), ChapterIndex(index)))
            })
            .collect();
        let mut names_levels_and_chapters: Vec<(String, ContentsLevel, Option<ChapterIndex>)> =
            root.flatten()
                .map(|entry| {
                    let name = entry
                        .label()
                        .split_whitespace()
                        .collect::<Vec<_>>()
                        .join(" ");
                    let level = ContentsLevel(entry.depth().saturating_sub(DEPTH_OF_THE_TOP_LEVEL));
                    let chapter = entry
                        .manifest_entry()
                        .and_then(|file| chapter_of_each_href.get(file.href().as_str()).copied());
                    (name, level, chapter)
                })
                .collect();
        let mut chapter_of_the_next_entry = None;
        for (_, _, chapter) in names_levels_and_chapters.iter_mut().rev() {
            *chapter = chapter.or(chapter_of_the_next_entry);
            chapter_of_the_next_entry = *chapter;
        }
        let mut chapter_of_the_previous_entry = None;
        names_levels_and_chapters
            .into_iter()
            .filter_map(|(name, level, chapter)| {
                chapter_of_the_previous_entry = chapter.or(chapter_of_the_previous_entry);
                Some(ContentsEntry {
                    name,
                    level,
                    chapter: chapter_of_the_previous_entry?,
                })
            })
            .collect()
    }

    pub fn chapter(&self, index: ChapterIndex, column: Column) -> Result<Chapter, ChapterError> {
        let (files, source) = self.source_of_chapter(index)?;
        Ok(match source {
            ChapterSource::Picture(file) => Chapter {
                language: self.language(),
                blocks: vec![Block::Picture(Picture {
                    file: Some(file),
                    description: None,
                })],
            },
            ChapterSource::Markup(markup) => {
                chapter_content::read_chapter(&markup, self.language(), column, &files)
            }
        })
    }

    fn source_of_chapter(
        &self,
        index: ChapterIndex,
    ) -> Result<(FilesBesideChapter<'_>, ChapterSource), ChapterError> {
        let entry = self
            .epub
            .spine()
            .get(index.0)
            .and_then(|spine_entry| spine_entry.manifest_entry())
            .ok_or_else(|| ChapterError {
                reason: format!("the book has no chapter {}", index.0),
            })?;
        let files = FilesBesideChapter {
            epub: &self.epub,
            chapter_href: entry.href().as_str().to_string(),
        };
        let is_picture = entry
            .media_type()
            .starts_with(START_OF_THE_MEDIA_TYPE_OF_A_PICTURE);
        if is_picture && let Some(file) = files.picture(&files.chapter_href) {
            return Ok((files, ChapterSource::Picture(file)));
        }
        let markup = entry.read_str().map_err(|error| ChapterError {
            reason: error.to_string(),
        })?;
        if markup.contains(CHARACTER_THAT_NO_TEXT_HOLDS) {
            return Err(ChapterError {
                reason: format!("chapter {} is not text", index.0),
            });
        }
        Ok((files, ChapterSource::Markup(markup)))
    }

    pub fn picture(&self, href: &PictureHref) -> Option<Vec<u8>> {
        self.epub.manifest().by_href(&href.0)?.read_bytes().ok()
    }
}

impl FilesOfBook for FilesBesideChapter<'_> {
    fn href_of_chapter(&self) -> &str {
        &self.chapter_href
    }

    fn stylesheet(&self, href_of_referrer: &str, url: &str) -> Option<Stylesheet> {
        let href = resolve_href(href_of_referrer, url);
        let css_text = self.epub.manifest().by_href(&href)?.read_str().ok()?;
        Some(Stylesheet {
            href,
            css_text,
            media: String::new(),
        })
    }

    fn picture(&self, href: &str) -> Option<PictureFile> {
        let href = PictureHref(resolve_href(&self.chapter_href, href));
        let bytes = self.epub.manifest().by_href(&href.0)?.read_bytes().ok()?;
        let picture_type = imagesize::image_type(&bytes).ok()?;
        if !PICTURE_TYPES_THAT_CAN_BE_SHOWN.contains(&picture_type) {
            return None;
        }
        let size = imagesize::blob_size(&bytes).ok()?;
        let size = PictureSize {
            width: u32::try_from(size.width).ok()?,
            height: u32::try_from(size.height).ok()?,
        };
        (size.width > 0 && size.height > 0).then_some(PictureFile { href, size })
    }
}

fn resolve_href(base_href: &str, href: &str) -> String {
    if href.starts_with('/') {
        return href.to_string();
    }
    let mut segments: Vec<&str> = base_href.split('/').collect();
    segments.pop();
    for segment in href.split('/') {
        match segment {
            "." | "" => {}
            ".." => {
                segments.pop();
            }
            name => segments.push(name),
        }
    }
    segments.join("/")
}

impl fmt::Display for ChapterError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.reason)
    }
}

impl std::error::Error for ChapterError {}

#[cfg(test)]
mod tests;
