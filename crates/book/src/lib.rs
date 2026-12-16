mod chapter_content;
mod encryption;
mod fingerprint;
mod open_error;
mod svg_size;
mod tree;

use std::collections::HashMap;
use std::fmt;
use std::path::Path;

use content::{
    AnchorName, Block, Chapter, ChapterIndex, Column, LanguageTag, LinkTarget, Picture,
    PictureFile, PictureHref, PictureSize, WebAddress,
};
use css::Stylesheet;
use imagesize::ImageType;
use rbook::Epub;
use rbook::epub::manifest::EpubManifestEntry;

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
const SCHEMES_OF_A_WEB_ADDRESS: [&str; 2] = ["http", "https"];
const SIGN_BEFORE_AN_ANCHOR: char = '#';
const SIGN_BEFORE_A_QUERY: char = '?';
const SIGN_AFTER_A_SCHEME: char = ':';
const SIGN_OF_AN_ENCODED_BYTE: u8 = b'%';
const DIGITS_OF_AN_ENCODED_BYTE: usize = 2;
const BASE_OF_AN_ENCODED_BYTE: u32 = 16;

enum ChapterSource {
    Picture(PictureFile),
    Markup(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct PlaceInReadingOrder(usize);

struct Chapters<'a> {
    epub: &'a Epub,
    places_in_reading_order: &'a [PlaceInReadingOrder],
}

struct FilesBesideChapter<'a> {
    chapters: Chapters<'a>,
    chapter_href: String,
}

pub struct Book {
    epub: Epub,
    fingerprint: Fingerprint,
    places_of_chapters_in_reading_order: Vec<PlaceInReadingOrder>,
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
        let places_of_chapters_in_reading_order = (0..epub.spine().len())
            .map(PlaceInReadingOrder)
            .filter(|place| file_named_at(&epub, *place).is_some())
            .collect();
        let book = Book {
            epub,
            fingerprint,
            places_of_chapters_in_reading_order,
        };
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
        self.chapters()
            .files()
            .map(|file| encryption::href_from_the_archive_root(file.href().as_str()))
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
        self.places_of_chapters_in_reading_order.len()
    }

    fn chapters(&self) -> Chapters<'_> {
        Chapters {
            epub: &self.epub,
            places_in_reading_order: &self.places_of_chapters_in_reading_order,
        }
    }

    pub fn table_of_contents(&self) -> Vec<ContentsEntry> {
        let Some(root) = self.epub.toc().contents() else {
            return Vec::new();
        };
        let chapter_of_each_href: HashMap<String, ChapterIndex> = self
            .chapters()
            .files()
            .map(|file| file.href().as_str().to_string())
            .collect::<Vec<String>>()
            .into_iter()
            .enumerate()
            .rev()
            .map(|(index, href)| (href, ChapterIndex(index)))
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
                anchors: Vec::new(),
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
        let entry = self.chapters().file_of(index).ok_or_else(|| ChapterError {
            reason: format!("the book has no chapter {}", index.0),
        })?;
        let files = FilesBesideChapter {
            chapters: self.chapters(),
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
        let css_text = self.epub().manifest().by_href(&href)?.read_str().ok()?;
        Some(Stylesheet {
            href,
            css_text,
            media: String::new(),
        })
    }

    fn picture(&self, href: &str) -> Option<PictureFile> {
        let href = PictureHref(resolve_href(&self.chapter_href, href));
        let bytes = self.epub().manifest().by_href(&href.0)?.read_bytes().ok()?;
        let size = match imagesize::image_type(&bytes) {
            Ok(picture_type) => size_of_pixel_picture(picture_type, &bytes),
            Err(_) => svg_size::size_of_svg(&bytes),
        }?;
        Some(PictureFile { href, size })
    }

    fn link_target(&self, href: &str) -> LinkTarget {
        let href = href.trim();
        if let Some(scheme) = scheme_of(href) {
            let is_web_address = SCHEMES_OF_A_WEB_ADDRESS
                .iter()
                .any(|scheme_of_the_web| scheme.eq_ignore_ascii_case(scheme_of_the_web));
            return if is_web_address {
                LinkTarget::Web(WebAddress(href.to_string()))
            } else {
                LinkTarget::Missing
            };
        }
        let (file_and_query, anchor) = href.split_once(SIGN_BEFORE_AN_ANCHOR).unwrap_or((href, ""));
        let file = file_and_query
            .split_once(SIGN_BEFORE_A_QUERY)
            .map_or(file_and_query, |(file, _)| file);
        let chapter = if file.is_empty() {
            self.chapter_with_href(&self.chapter_href)
        } else {
            self.chapter_with_href(&resolve_href(&self.chapter_href, file))
                .or_else(|| {
                    self.chapter_with_href(&resolve_href(
                        &self.chapter_href,
                        &percent_decoded(file),
                    ))
                })
        };
        match chapter {
            Some(chapter) => LinkTarget::InBook {
                chapter,
                anchor: Some(percent_decoded(anchor))
                    .filter(|anchor| !anchor.is_empty())
                    .map(AnchorName),
            },
            None => LinkTarget::Missing,
        }
    }
}

impl FilesBesideChapter<'_> {
    fn epub(&self) -> &Epub {
        self.chapters.epub
    }

    fn chapter_with_href(&self, href: &str) -> Option<ChapterIndex> {
        self.chapters
            .files()
            .position(|file| {
                let href_of_file = file.href();
                href_of_file.as_str() == href || percent_decoded(href_of_file.as_str()) == href
            })
            .map(ChapterIndex)
    }
}

impl<'a> Chapters<'a> {
    fn files(&self) -> impl Iterator<Item = EpubManifestEntry<'a>> {
        let epub = self.epub;
        self.places_in_reading_order
            .iter()
            .filter_map(move |place| file_named_at(epub, *place))
    }

    fn file_of(&self, index: ChapterIndex) -> Option<EpubManifestEntry<'a>> {
        file_named_at(self.epub, *self.places_in_reading_order.get(index.0)?)
    }
}

fn size_of_pixel_picture(picture_type: ImageType, bytes: &[u8]) -> Option<PictureSize> {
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

fn file_named_at(epub: &Epub, place: PlaceInReadingOrder) -> Option<EpubManifestEntry<'_>> {
    epub.spine().get(place.0)?.manifest_entry()
}

fn scheme_of(href: &str) -> Option<&str> {
    let (scheme, _) = href.split_once(SIGN_AFTER_A_SCHEME)?;
    let starts_with_a_letter = scheme.starts_with(|first: char| first.is_ascii_alphabetic());
    let holds_only_characters_of_a_scheme = scheme
        .chars()
        .all(|character| character.is_ascii_alphanumeric() || "+.-".contains(character));
    (starts_with_a_letter && holds_only_characters_of_a_scheme).then_some(scheme)
}

fn percent_decoded(encoded: &str) -> String {
    let bytes = encoded.as_bytes();
    let mut decoded = Vec::with_capacity(bytes.len());
    let mut index = 0;
    while index < bytes.len() {
        let encoded_byte = (bytes[index] == SIGN_OF_AN_ENCODED_BYTE)
            .then(|| encoded.get(index + 1..index + 1 + DIGITS_OF_AN_ENCODED_BYTE))
            .flatten()
            .and_then(|digits| u8::from_str_radix(digits, BASE_OF_AN_ENCODED_BYTE).ok());
        match encoded_byte {
            Some(byte) => {
                decoded.push(byte);
                index += 1 + DIGITS_OF_AN_ENCODED_BYTE;
            }
            None => {
                decoded.push(bytes[index]);
                index += 1;
            }
        }
    }
    String::from_utf8_lossy(&decoded).into_owned()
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
