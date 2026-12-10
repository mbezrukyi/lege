mod chapter_content;
mod fingerprint;
mod tree;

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

const PICTURE_TYPES_THAT_CAN_BE_SHOWN: [ImageType; 5] = [
    ImageType::Png,
    ImageType::Jpeg,
    ImageType::Gif,
    ImageType::Webp,
    ImageType::Bmp,
];

const CHARACTER_THAT_NO_TEXT_HOLDS: char = '\0';
const START_OF_THE_MEDIA_TYPE_OF_A_PICTURE: &str = "image/";

struct FilesBesideChapter<'a> {
    epub: &'a Epub,
    chapter_href: String,
}

pub struct Book {
    epub: Epub,
    fingerprint: Fingerprint,
}

#[derive(Debug)]
pub struct OpenError {
    reason: String,
}

#[derive(Debug)]
pub struct ChapterError {
    reason: String,
}

impl Book {
    pub fn open(path: &Path) -> Result<Book, OpenError> {
        let epub = Epub::open(path).map_err(|error| OpenError {
            reason: error.to_string(),
        })?;
        let fingerprint = Fingerprint::of_file(path).map_err(|error| OpenError {
            reason: error.to_string(),
        })?;
        Ok(Book { epub, fingerprint })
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

    pub fn chapter(&self, index: ChapterIndex, column: Column) -> Result<Chapter, ChapterError> {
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
            return Ok(Chapter {
                language: self.language(),
                blocks: vec![Block::Picture(Picture {
                    file: Some(file),
                    description: None,
                })],
            });
        }
        let markup = entry.read_str().map_err(|error| ChapterError {
            reason: error.to_string(),
        })?;
        if markup.contains(CHARACTER_THAT_NO_TEXT_HOLDS) {
            return Err(ChapterError {
                reason: format!("chapter {} is not text", index.0),
            });
        }
        Ok(chapter_content::read_chapter(
            &markup,
            self.language(),
            column,
            &files,
        ))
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

impl fmt::Display for OpenError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.reason)
    }
}

impl std::error::Error for OpenError {}

impl fmt::Display for ChapterError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.reason)
    }
}

impl std::error::Error for ChapterError {}

#[cfg(test)]
mod tests;
