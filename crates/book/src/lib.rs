mod chapter_content;
mod contents_file;
mod encryption;
mod file_lookup;
mod fingerprint;
mod first_letter;
mod font_obfuscation;
pub mod open_error;
mod package_file;
mod svg_size;
mod tree;
mod tree_element;

use std::collections::HashMap;
use std::fmt;
use std::path::Path;
use std::sync::{Arc, Mutex, PoisonError};

use content::{
    AnchorName, Block, BlockStyle, Chapter, ChapterIndex, Description, FontHref, FontList,
    FontListIndex, Inside, LanguageTag, Length, LinkTarget, Name, Picture, PictureDisplay,
    PictureFile, PictureHref, PictureSize, PictureStyle, Sides, TextDirection, WebAddress,
};
use css::Stylesheet;
use css::cascade::DefaultStyle;
use css::stylesheet::Imports;
use imagesize::ImageType;
use percent_encoding::percent_decode_str;
use rbook::Epub;
use rbook::epub::manifest::EpubManifestEntry;

use chapter_content::BookFiles;
use encryption::{EncryptedFile, Method};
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
    font_lists: &'a Mutex<Vec<Arc<FontList>>>,
}

pub struct Book {
    epub: Epub,
    fingerprint: Fingerprint,
    obfuscated_fonts: Vec<FontHref>,
    font_lists: Mutex<Vec<Arc<FontList>>>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TableOfContents {
    Entries(Vec<ContentsEntry>),
    Damaged { reason: String },
    Absent,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ContentsEntry {
    pub name: Name,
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
        let epub = Epub::options()
            .skip_toc(true)
            .open(path)
            .map_err(|error| OpenError::for_refused_file(path, error.to_string()))?;
        let fingerprint = Fingerprint::of(path)
            .map_err(|error| OpenError::new(open_error::Failure::FileCannotBeRead, error))?;
        let encrypted_files = encrypted_files_in(&epub);
        let obfuscated_fonts = hrefs_encrypted_by(Method::FontObfuscation, &encrypted_files)
            .map(|href| FontHref(href.to_string()))
            .collect();
        let book = Book {
            epub,
            fingerprint,
            obfuscated_fonts,
            font_lists: Mutex::default(),
        };
        if let Some(href) = book.chapter_locked_by_drm(&encrypted_files) {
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

    fn chapter_locked_by_drm(&self, encrypted_files: &[EncryptedFile]) -> Option<String> {
        self.chapters()
            .files()
            .map(|(_, file)| file)
            .find(|file| {
                hrefs_encrypted_by(Method::Drm, encrypted_files)
                    .any(|href| href == file.href().as_str())
            })
            .map(|file| file.href().decode().into_owned())
    }

    pub fn fingerprint(&self) -> &Fingerprint {
        &self.fingerprint
    }

    pub fn title(&self) -> Option<Name> {
        let text = self.epub.metadata().title()?.value().to_string();
        let text_direction = self.title_text_direction(&text);
        Some(Name::new(text, text_direction))
    }

    fn title_text_direction(&self, title: &str) -> Option<TextDirection> {
        let package = self.epub.package();
        if package.version().is_epub2() {
            return None;
        }
        let package_file = self.epub.read_resource_str(package.location()).ok()?;
        package_file::title_text_direction(&Tree::parse(&package_file).ok()?, title)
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
        let Some((file, format)) = self.contents_file() else {
            return TableOfContents::Absent;
        };
        let tree = match tree_in(&file) {
            Ok(tree) => tree,
            Err(reason) => return TableOfContents::Damaged { reason },
        };
        let entries = self.contents_entries(&file, &tree, format);
        match entries.is_empty() {
            true => TableOfContents::Damaged {
                reason: format!("{} gives no entry", file.href().decode()),
            },
            false => TableOfContents::Entries(entries),
        }
    }

    fn contents_file(&self) -> Option<(EpubManifestEntry<'_>, contents_file::Format)> {
        let manifest = self.epub.manifest();
        let navigation_document = manifest.by_property(NAVIGATION_DOCUMENT_PROPERTY).next();
        match navigation_document {
            Some(file) => Some((file, contents_file::Format::NavigationDocument)),
            None => manifest
                .iter()
                .find(|file| file.media_type().eq_ignore_ascii_case(NCX_MEDIA_TYPE))
                .map(|file| (file, contents_file::Format::Ncx)),
        }
    }

    fn contents_entries(
        &self,
        file: &EpubManifestEntry<'_>,
        tree: &Tree,
        format: contents_file::Format,
    ) -> Vec<ContentsEntry> {
        let mut chapters_by_href: HashMap<String, ChapterIndex> = HashMap::new();
        for (chapter, file) in self.chapters().files() {
            chapters_by_href
                .entry(file.href().as_str().to_string())
                .or_insert(chapter);
        }
        let target_of = |href: &str| {
            let href = href.trim();
            let target_file =
                file_lookup::find_link_target(&self.epub, file.href().as_str(), href)?;
            Some(ContentsTarget {
                chapter: *chapters_by_href.get(target_file.href().as_str())?,
                anchor: anchor_in(href),
            })
        };
        let mut entries: Vec<ContentsEntry> = contents_file::entries_in(tree, format)
            .into_iter()
            .map(|listed| ContentsEntry {
                name: listed.name,
                level: listed.level,
                target: listed.href.and_then(target_of),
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
                        decorated_run: None,
                    }),
                }],
                anchors: Vec::new(),
                links: Vec::new(),
                decorated_runs: Vec::new(),
                painted_pictures: Vec::new(),
                usual_code_typeface: None,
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
            font_lists: &self.font_lists,
        };
        let is_picture = entry.media_type().starts_with(PICTURE_MEDIA_TYPE_START);
        if is_picture && let Some(file) = files.picture(&files.chapter_href, &files.chapter_href) {
            return Ok((files, ChapterSource::Picture(file)));
        }
        let tree = tree_in(&entry).map_err(|reason| ChapterError { reason })?;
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

    pub fn font(&self, href: &FontHref) -> Option<Vec<u8>> {
        let mut bytes = self.epub.manifest().by_href(&href.0)?.read_bytes().ok()?;
        if self.obfuscated_fonts.contains(href) {
            let unique_identifier = self.epub.metadata().identifier()?;
            font_obfuscation::read_back(&mut bytes, unique_identifier.value());
        }
        Some(bytes)
    }

    pub fn font_list(&self, FontListIndex(index): FontListIndex) -> Option<Arc<FontList>> {
        let font_lists = self
            .font_lists
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        font_lists.get(usize::from(index)).cloned()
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

impl Imports for FilesBesideChapter<'_> {
    fn stylesheet(&self, importer_href: &str, url: &str) -> Option<Stylesheet> {
        let file = file_lookup::find(self.epub(), importer_href, url)?;
        Some(Stylesheet {
            href: file.href().as_str().to_string(),
            css_text: file.read_str().ok()?,
            media: String::new(),
        })
    }
}

impl BookFiles for FilesBesideChapter<'_> {
    fn chapter_href(&self) -> &str {
        &self.chapter_href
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

    fn font(&self, referrer_href: &str, href: &str) -> Option<FontHref> {
        let file = file_lookup::find(self.epub(), referrer_href, href)?;
        Some(FontHref(file.href().as_str().to_string()))
    }

    fn index_of_font_list(&self, font_list: FontList) -> Option<FontListIndex> {
        let mut font_lists = self
            .font_lists
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        let known = font_lists.iter().position(|known| **known == font_list);
        let index = u16::try_from(known.unwrap_or(font_lists.len())).ok()?;
        if known.is_none() {
            font_lists.push(Arc::new(font_list));
        }
        Some(FontListIndex(index))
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
        let chapter = file_lookup::find_link_target(self.epub(), &self.chapter_href, href)
            .and_then(|file| self.chapters.index_of(file.href().as_str()));
        match chapter {
            Some(chapter) => LinkTarget::InBook {
                chapter,
                anchor: anchor_in(href),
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

fn encrypted_files_in(epub: &Epub) -> Vec<EncryptedFile> {
    let Ok(encryption_xml) = epub.read_resource_str(ENCRYPTION_FILE) else {
        return Vec::new();
    };
    encryption::encrypted_files(&encryption_xml)
        .into_iter()
        .filter_map(|file| {
            Some(EncryptedFile {
                href: file_lookup::find(epub, ARCHIVE_ROOT, &file.href)?
                    .href()
                    .as_str()
                    .to_string(),
                ..file
            })
        })
        .collect()
}

fn hrefs_encrypted_by(method: Method, files: &[EncryptedFile]) -> impl Iterator<Item = &str> {
    files
        .iter()
        .filter(move |file| file.method == method)
        .map(|file| file.href.as_str())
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

fn tree_in(file: &EpubManifestEntry<'_>) -> Result<Tree, String> {
    let file_name = file.href().decode().into_owned();
    let markup = file
        .read_str()
        .map_err(|error| format!("{file_name}: {error}"))?;
    if markup.contains(CHARACTER_THAT_NO_TEXT_HOLDS) {
        return Err(format!("{file_name} is not text"));
    }
    Tree::parse(&markup).map_err(|mistake| format!("{file_name}, {mistake}"))
}

fn anchor_in(href: &str) -> Option<AnchorName> {
    let (_, encoded_anchor) = href.split_once(SIGN_BEFORE_ANCHOR)?;
    let name = percent_decode_str(encoded_anchor)
        .decode_utf8_lossy()
        .into_owned();
    (!name.is_empty()).then_some(AnchorName(name))
}

fn with_single_spaces(text: &str) -> String {
    text.split_whitespace().collect::<Vec<&str>>().join(" ")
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
