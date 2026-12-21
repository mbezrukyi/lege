mod chapter_content;
mod encryption;
mod file_lookup;
mod fingerprint;
pub mod open_error;
mod svg_size;
mod tree;

use std::collections::HashMap;
use std::fmt;
use std::path::Path;

use content::{
    AnchorName, Block, BlockStyle, Chapter, ChapterIndex, Description, Inside, LanguageTag, Length,
    LinkTarget, Picture, PictureDisplay, PictureFile, PictureHref, PictureSize, PictureStyle,
    Sides, WebAddress,
};
use css::Stylesheet;
use css::cascade::DefaultStyle;
use imagesize::ImageType;
use percent_encoding::percent_decode_str;
use rbook::Epub;
use rbook::epub::manifest::EpubManifestEntry;

use chapter_content::BookFiles;
pub use fingerprint::Fingerprint;
pub use open_error::OpenError;
use tree::Tree;

const PICTURE_TYPES_THAT_CAN_BE_SHOWN: [ImageType; 5] = [
    ImageType::Png,
    ImageType::Jpeg,
    ImageType::Gif,
    ImageType::Webp,
    ImageType::Bmp,
];

const CHARACTER_THAT_NO_TEXT_HOLDS: char = '\0';
const PICTURE_MEDIA_TYPE_START: &str = "image/";
const NAVIGATION_DOCUMENT_PROPERTY: &str = "nav";
const NCX_MEDIA_TYPE: &str = "application/x-dtbncx+xml";
const ARCHIVE_ROOT: &str = "/";
const ENCRYPTION_FILE: &str = "/META-INF/encryption.xml";
const TOP_LEVEL_DEPTH: usize = 1;
const WEB_ADDRESS_SCHEMES: [&str; 2] = ["http", "https"];
const SIGN_BEFORE_ANCHOR: char = '#';
const SIGN_BEFORE_QUERY: char = '?';
const SIGN_AFTER_SCHEME: char = ':';

enum ChapterSource {
    Picture(PictureFile),
    Markup {
        tree: Tree,
        default_style: DefaultStyle,
    },
}

struct Chapters<'a> {
    epub: &'a Epub,
}

struct FilesBesideChapter<'a> {
    chapters: Chapters<'a>,
    chapter_href: String,
}

pub struct Book {
    epub: Epub,
    fingerprint: Fingerprint,
    table_of_contents_refusal: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TableOfContents {
    Entries(Vec<ContentsEntry>),
    Damaged { reason: String },
    Absent,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ContentsEntry {
    pub name: String,
    pub level: ContentsLevel,
    pub target: Option<ContentsTarget>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ContentsTarget {
    pub chapter: ChapterIndex,
    pub anchor: Option<AnchorName>,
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
        open_error::check_readable(path)?;
        let (epub, table_of_contents_refusal) = match Epub::open(path) {
            Ok(epub) => (epub, None),
            Err(refusal) => {
                let epub = Epub::options()
                    .skip_toc(true)
                    .open(path)
                    .map_err(|error| OpenError::for_refused_file(path, error.to_string()))?;
                (epub, Some(refusal.to_string()))
            }
        };
        let fingerprint = Fingerprint::of(path)
            .map_err(|error| OpenError::new(open_error::Failure::FileCannotBeRead, error))?;
        let book = Book {
            epub,
            fingerprint,
            table_of_contents_refusal,
        };
        if let Some(href) = book.chapter_locked_by_drm() {
            return Err(OpenError::new(
                open_error::Failure::LockedByDrm,
                format!("the chapter {href} is locked by DRM"),
            ));
        }
        let is_any_chapter_readable =
            (0..book.chapter_count()).any(|index| book.chapter_source(ChapterIndex(index)).is_ok());
        if !is_any_chapter_readable {
            return Err(OpenError::new(
                open_error::Failure::Damaged,
                format!("none of the {} chapters can be read", book.chapter_count()),
            ));
        }
        Ok(book)
    }

    fn chapter_locked_by_drm(&self) -> Option<String> {
        let encryption_xml = self.epub.read_resource_str(ENCRYPTION_FILE).ok()?;
        let locked_files: Vec<EpubManifestEntry<'_>> =
            encryption::hrefs_locked_by_drm(&encryption_xml)
                .iter()
                .filter_map(|href| file_lookup::find(&self.epub, ARCHIVE_ROOT, href))
                .collect();
        self.chapters()
            .files()
            .map(|(_, file)| file)
            .find(|file| {
                locked_files
                    .iter()
                    .any(|locked| locked.href() == file.href())
            })
            .map(|file| file.href().decode().into_owned())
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

    fn chapters(&self) -> Chapters<'_> {
        Chapters { epub: &self.epub }
    }

    pub fn table_of_contents(&self) -> TableOfContents {
        let file = self
            .table_of_contents_file()
            .map(|file| file.href().decode().into_owned());
        if let Some(refusal) = &self.table_of_contents_refusal {
            let reason = match file {
                Some(file) => format!("{file}: {refusal}"),
                None => refusal.clone(),
            };
            return TableOfContents::Damaged { reason };
        }
        let entries = self.contents_entries();
        match file {
            _ if !entries.is_empty() => TableOfContents::Entries(entries),
            Some(file) => TableOfContents::Damaged {
                reason: format!("{file} gives no entry"),
            },
            None => TableOfContents::Absent,
        }
    }

    fn table_of_contents_file(&self) -> Option<EpubManifestEntry<'_>> {
        let manifest = self.epub.manifest();
        manifest
            .by_property(NAVIGATION_DOCUMENT_PROPERTY)
            .next()
            .or_else(|| {
                manifest
                    .iter()
                    .find(|file| file.media_type().eq_ignore_ascii_case(NCX_MEDIA_TYPE))
            })
    }

    fn contents_entries(&self) -> Vec<ContentsEntry> {
        let Some(root) = self.epub.toc().contents() else {
            return Vec::new();
        };
        let mut chapters_by_href: HashMap<String, ChapterIndex> = HashMap::new();
        for (chapter, file) in self.chapters().files() {
            chapters_by_href
                .entry(file.href().as_str().to_string())
                .or_insert(chapter);
        }
        let mut entries: Vec<ContentsEntry> = root
            .flatten()
            .map(|entry| {
                let name = entry
                    .label()
                    .split_whitespace()
                    .collect::<Vec<_>>()
                    .join(" ");
                let level = ContentsLevel(entry.depth().saturating_sub(TOP_LEVEL_DEPTH));
                let chapter = entry
                    .manifest_entry()
                    .and_then(|file| chapters_by_href.get(file.href().as_str()).copied());
                let target = chapter.map(|chapter| ContentsTarget {
                    chapter,
                    anchor: entry.href().and_then(|href| anchor_name(href.fragment()?)),
                });
                ContentsEntry {
                    name,
                    level,
                    target,
                }
            })
            .collect();
        for heading in 0..entries.len() {
            if entries[heading].target.is_some() {
                continue;
            }
            let heading_level = entries[heading].level;
            entries[heading].target = entries[heading + 1..]
                .iter()
                .take_while(|entry| entry.level > heading_level)
                .find_map(|entry| entry.target.clone());
        }
        entries
    }

    pub fn chapter(&self, index: ChapterIndex) -> Result<Chapter, ChapterError> {
        let (files, source) = self.chapter_source(index)?;
        Ok(match source {
            ChapterSource::Picture(file) => Chapter {
                language: self.language(),
                blocks: vec![Block {
                    style: BlockStyle {
                        margin: Sides {
                            left: Length::Auto,
                            right: Length::Auto,
                            ..Sides::all(Length::ZERO)
                        },
                        ..BlockStyle::default()
                    },
                    inside: Inside::Picture(Picture {
                        file: Some(file),
                        description: Description::Absent,
                        style: PictureStyle {
                            display: PictureDisplay::Block,
                            ..PictureStyle::default()
                        },
                        link: None,
                    }),
                }],
                anchors: Vec::new(),
                links: Vec::new(),
            },
            ChapterSource::Markup {
                tree,
                default_style,
            } => chapter_content::read_chapter(&tree, self.language(), &files, default_style),
        })
    }

    fn chapter_source(
        &self,
        index: ChapterIndex,
    ) -> Result<(FilesBesideChapter<'_>, ChapterSource), ChapterError> {
        let reading_order_entry = self.epub.spine().get(index.0).ok_or_else(|| ChapterError {
            reason: format!("the book has no chapter {}", index.0),
        })?;
        let entry = reading_order_entry
            .manifest_entry()
            .ok_or_else(|| ChapterError {
                reason: format!(
                    "the reading order names {}, which is no file of the book",
                    reading_order_entry.idref()
                ),
            })?;
        let files = FilesBesideChapter {
            chapters: self.chapters(),
            chapter_href: entry.href().as_str().to_string(),
        };
        let is_picture = entry.media_type().starts_with(PICTURE_MEDIA_TYPE_START);
        if is_picture && let Some(file) = files.picture(&files.chapter_href, &files.chapter_href) {
            return Ok((files, ChapterSource::Picture(file)));
        }
        let file_name = entry.href().decode().into_owned();
        let markup = entry.read_str().map_err(|error| ChapterError {
            reason: format!("{file_name}: {error}"),
        })?;
        if markup.contains(CHARACTER_THAT_NO_TEXT_HOLDS) {
            return Err(ChapterError {
                reason: format!("{file_name} is not text"),
            });
        }
        let tree = Tree::parse(&markup).map_err(|mistake| ChapterError {
            reason: format!("{file_name}, {mistake}"),
        })?;
        let default_style = match entry
            .properties()
            .has_property(NAVIGATION_DOCUMENT_PROPERTY)
        {
            true => DefaultStyle::NavigationDocument,
            false => DefaultStyle::Html,
        };
        Ok((
            files,
            ChapterSource::Markup {
                tree,
                default_style,
            },
        ))
    }

    pub fn picture(&self, href: &PictureHref) -> Option<Vec<u8>> {
        self.epub.manifest().by_href(&href.0)?.read_bytes().ok()
    }
}

impl TableOfContents {
    pub fn entries(&self) -> &[ContentsEntry] {
        match self {
            TableOfContents::Entries(entries) => entries,
            TableOfContents::Damaged { .. } | TableOfContents::Absent => &[],
        }
    }
}

impl BookFiles for FilesBesideChapter<'_> {
    fn chapter_href(&self) -> &str {
        &self.chapter_href
    }

    fn stylesheet(&self, referrer_href: &str, url: &str) -> Option<Stylesheet> {
        let file = file_lookup::find(self.epub(), referrer_href, url)?;
        Some(Stylesheet {
            href: file.href().as_str().to_string(),
            css_text: file.read_str().ok()?,
            media: String::new(),
        })
    }

    fn picture(&self, referrer_href: &str, href: &str) -> Option<PictureFile> {
        let file = file_lookup::find(self.epub(), referrer_href, href)?;
        let bytes = file.read_bytes().ok()?;
        let size = match imagesize::image_type(&bytes) {
            Ok(picture_type) => pixel_picture_size(picture_type, &bytes),
            Err(_) => svg_size::size_of(&bytes),
        }?;
        Some(PictureFile {
            href: PictureHref(file.href().as_str().to_string()),
            size,
        })
    }

    fn link_target(&self, href: &str) -> LinkTarget {
        let href = href.trim();
        if let Some(scheme) = scheme_of(href) {
            let is_web_address = WEB_ADDRESS_SCHEMES
                .iter()
                .any(|web_scheme| scheme.eq_ignore_ascii_case(web_scheme));
            return if is_web_address {
                LinkTarget::Web(WebAddress(href.to_string()))
            } else {
                LinkTarget::Missing
            };
        }
        let (file_and_query, anchor) = href.split_once(SIGN_BEFORE_ANCHOR).unwrap_or((href, ""));
        let file = file_and_query
            .split_once(SIGN_BEFORE_QUERY)
            .map_or(file_and_query, |(file, _)| file);
        let chapter = if file.is_empty() {
            self.chapters.index_of(&self.chapter_href)
        } else {
            file_lookup::find(self.epub(), &self.chapter_href, file)
                .and_then(|file| self.chapters.index_of(file.href().as_str()))
        };
        match chapter {
            Some(chapter) => LinkTarget::InBook {
                chapter,
                anchor: anchor_name(anchor),
            },
            None => LinkTarget::Missing,
        }
    }
}

impl FilesBesideChapter<'_> {
    fn epub(&self) -> &Epub {
        self.chapters.epub
    }
}

impl<'a> Chapters<'a> {
    fn files(&self) -> impl Iterator<Item = (ChapterIndex, EpubManifestEntry<'a>)> {
        self.epub
            .spine()
            .iter()
            .enumerate()
            .filter_map(|(index, entry)| Some((ChapterIndex(index), entry.manifest_entry()?)))
    }

    fn index_of(&self, href: &str) -> Option<ChapterIndex> {
        self.files()
            .find(|(_, file)| file.href().as_str() == href)
            .map(|(chapter, _)| chapter)
    }
}

fn pixel_picture_size(picture_type: ImageType, bytes: &[u8]) -> Option<PictureSize> {
    if !PICTURE_TYPES_THAT_CAN_BE_SHOWN.contains(&picture_type) {
        return None;
    }
    let size = imagesize::blob_size(bytes).ok()?;
    let size = PictureSize {
        width: u32::try_from(size.width).ok()?,
        height: u32::try_from(size.height).ok()?,
    };
    (size.width > 0 && size.height > 0).then_some(size)
}

fn anchor_name(encoded_anchor: &str) -> Option<AnchorName> {
    let name = percent_decode_str(encoded_anchor)
        .decode_utf8_lossy()
        .into_owned();
    (!name.is_empty()).then_some(AnchorName(name))
}

fn scheme_of(href: &str) -> Option<&str> {
    let (scheme, _) = href.split_once(SIGN_AFTER_SCHEME)?;
    let starts_with_letter = scheme.starts_with(|first: char| first.is_ascii_alphabetic());
    let holds_only_scheme_characters = scheme
        .chars()
        .all(|character| character.is_ascii_alphanumeric() || "+.-".contains(character));
    (starts_with_letter && holds_only_scheme_characters).then_some(scheme)
}

impl fmt::Display for ChapterError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.reason)
    }
}

impl std::error::Error for ChapterError {}

#[cfg(test)]
mod tests;
