use std::borrow::Cow;
use std::collections::HashMap;
use std::sync::{Arc, LazyLock, Mutex, PoisonError};

use book::Book;
use content::{CharacterRanges, FontFace, FontFamily, FontList, FontSetting};
use gpui::{FontStyle, Hsla, SharedString, TextRun, TextSystem, px};
use laid_out_book::FontFamilies;
use layout::{FontWeight, TextStyle, Typeface};
use unicode_normalization::char::compose;
use unicode_properties::{GeneralCategory, UnicodeGeneralCategory};

use crate::font_file;

const SIZE_THAT_ASKS_FOR_LETTER: gpui::Pixels = px(1.0);

type FileByFamily = HashMap<String, Option<&'static [u8]>>;

static READ_FONT_FILES: LazyLock<Mutex<FileByFamily>> = LazyLock::new(Mutex::default);

pub(crate) struct PageFonts {
    pub(crate) text_system: Arc<TextSystem>,
    families: FontFamilies,
    book: Option<Arc<Book>>,
    known: Mutex<HashMap<Wanted, Arc<[ListedFont]>>>,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
struct Wanted {
    typeface: Typeface,
    weight: FontWeight,
    is_italic: bool,
}

#[derive(Clone, PartialEq, Eq, Hash)]
pub(crate) struct ListedFont {
    pub(crate) font: gpui::Font,
    name: SharedString,
    characters: Option<CharacterRanges>,
}

impl PageFonts {
    pub(crate) fn new(
        text_system: Arc<TextSystem>,
        families: FontFamilies,
        book: Option<Arc<Book>>,
    ) -> PageFonts {
        PageFonts {
            text_system,
            families,
            book,
            known: Mutex::default(),
        }
    }

    pub(crate) fn are_for(&self, families: &FontFamilies, book: Option<&Arc<Book>>) -> bool {
        self.families == *families && self.book.as_ref().map(Arc::as_ptr) == book.map(Arc::as_ptr)
    }

    pub(crate) fn fonts_for(&self, style: TextStyle) -> Arc<[ListedFont]> {
        let wanted = Wanted {
            typeface: style.typeface,
            weight: style.weight,
            is_italic: style.is_italic,
        };
        let mut known = self.known.lock().unwrap_or_else(PoisonError::into_inner);
        known
            .entry(wanted)
            .or_insert_with(|| self.found(wanted).into())
            .clone()
    }

    fn found(&self, wanted: Wanted) -> Vec<ListedFont> {
        let font_list = self.font_list_of(wanted.typeface);
        let families = font_list.iter().flat_map(|list| &list.families);
        let in_book = families.flat_map(|family| match family {
            FontFamily::Brought { name, faces } => self.brought_fonts(name, faces, wanted),
            FontFamily::Named(name) => self.system_font(name, wanted).into_iter().collect(),
        });
        let last_setting = self.last_setting_of(wanted.typeface);
        let (picked, last) = match last_setting {
            FontSetting::Reading => (
                self.families.picked_reading.as_ref(),
                &self.families.reading_where_book_sets_none,
            ),
            FontSetting::Code => (None, &self.families.code),
        };
        let mut fonts: Vec<ListedFont> = picked
            .map(|name| ListedFont::of(SharedString::new(name.as_str()), wanted))
            .filter(|font| self.can_show(font))
            .into_iter()
            .chain(in_book)
            .collect();
        let last = ListedFont::of(SharedString::new(last.as_str()), wanted);
        if fonts.last() != Some(&last) {
            fonts.push(last);
        }
        fonts
    }

    fn font_list_of(&self, typeface: Typeface) -> Option<Arc<FontList>> {
        match typeface {
            Typeface::FromSettings(_) => None,
            Typeface::Listed(index) => self.book.as_ref()?.font_list(index),
        }
    }

    fn last_setting_of(&self, typeface: Typeface) -> FontSetting {
        match typeface {
            Typeface::FromSettings(setting) => setting,
            Typeface::Listed(_) => self
                .font_list_of(typeface)
                .map(|list| list.last)
                .unwrap_or_default(),
        }
    }

    fn system_font(&self, name: &str, wanted: Wanted) -> Option<ListedFont> {
        let lowercase = name.to_lowercase();
        let family = self
            .text_system
            .all_font_names()
            .into_iter()
            .find(|family| family.to_lowercase() == lowercase)?;
        let font = ListedFont::of(family.into(), wanted);
        self.can_show(&font).then_some(font)
    }

    fn brought_fonts(&self, name: &str, faces: &[FontFace], wanted: Wanted) -> Vec<ListedFont> {
        let mut nearest: Vec<&FontFace> = faces.iter().rev().collect();
        nearest.sort_by_key(|face| distance_between(wanted, face));
        nearest
            .chunk_by(|one, other| distance_between(wanted, one) == distance_between(wanted, other))
            .map(|equally_near| {
                equally_near
                    .iter()
                    .filter_map(|face| self.brought_font(name, face, wanted))
                    .collect::<Vec<ListedFont>>()
            })
            .find(|fonts| !fonts.is_empty())
            .unwrap_or_default()
    }

    fn brought_font(&self, name: &str, face: &FontFace, wanted: Wanted) -> Option<ListedFont> {
        let book = self.book.as_ref()?;
        face.files.iter().find_map(|href| {
            let family = format!("{}/{}", book.fingerprint().0, href.0);
            let font = ListedFont {
                name: SharedString::new(name),
                characters: face.characters.clone(),
                ..ListedFont::of(SharedString::new(family.as_str()), wanted)
            };
            if !self.text_system.all_font_names().contains(&family) {
                let file = read_font_file(&family, || book.font(href))?;
                self.text_system.add_fonts(vec![Cow::Borrowed(file)]).ok()?;
            }
            self.can_show(&font).then_some(font)
        })
    }

    fn can_show(&self, font: &ListedFont) -> bool {
        let id = self.text_system.resolve_font(&font.font);
        self.text_system
            .get_font_for_id(id)
            .is_some_and(|shown| shown.family == font.font.family)
    }

    fn has_letter(&self, font: &ListedFont, letter: char) -> bool {
        font.is_meant_for(letter) && {
            let id = self.text_system.resolve_font(&font.font);
            self.text_system
                .advance(id, SIZE_THAT_ASKS_FOR_LETTER, letter)
                .is_ok()
        }
    }

    fn has_cluster(&self, font: &ListedFont, cluster: &str) -> bool {
        let mut letters = cluster.chars().filter(|letter| !is_invisible(*letter));
        letters.clone().all(|letter| self.has_letter(font, letter))
            || letters
                .next()
                .and_then(|first| letters.try_fold(first, compose))
                .is_some_and(|composed| self.has_letter(font, composed))
    }

    fn font_with<'a>(&self, cluster: &str, fonts: &'a [ListedFont]) -> Option<&'a ListedFont> {
        fonts.iter().find(|font| self.has_cluster(font, cluster))
    }

    pub(crate) fn reading_font_of(&self, text: &str, style: TextStyle) -> Option<String> {
        if self.last_setting_of(style.typeface) == FontSetting::Code {
            return None;
        }
        let letters = clusters_in(text).find(|cluster| cluster.contains(char::is_alphabetic))?;
        let fonts = self.fonts_for(style);
        let font = self.font_with(letters, &fonts)?;
        Some(font.name.to_string())
    }

    pub(crate) fn runs_in(&self, text: &str, style: TextStyle) -> Vec<TextRun> {
        let fonts = self.fonts_for(style);
        let Some((last, others)) = fonts.split_last() else {
            return Vec::new();
        };
        if others.is_empty() {
            return vec![run_of(text.len(), &last.font)];
        }
        let mut runs: Vec<TextRun> = Vec::new();
        for cluster in clusters_in(text) {
            let font = self.font_with(cluster, others).unwrap_or(last);
            match runs.last_mut() {
                Some(run) if run.font == font.font => run.len += cluster.len(),
                _ => runs.push(run_of(cluster.len(), &font.font)),
            }
        }
        runs
    }
}

fn clusters_in(text: &str) -> impl Iterator<Item = &str> {
    let mut rest = text;
    std::iter::from_fn(move || {
        let end = rest
            .char_indices()
            .skip(1)
            .find(|(_, letter)| !joins_letter_before(*letter))
            .map_or(rest.len(), |(index, _)| index);
        let (cluster, after) = rest.split_at(end);
        rest = after;
        (!cluster.is_empty()).then_some(cluster)
    })
}

impl ListedFont {
    fn of(family: SharedString, wanted: Wanted) -> ListedFont {
        ListedFont {
            name: family.clone(),
            font: gpui::Font {
                weight: gpui::FontWeight(f32::from(wanted.weight.0)),
                style: match wanted.is_italic {
                    true => FontStyle::Italic,
                    false => FontStyle::Normal,
                },
                ..gpui::font(family)
            },
            characters: None,
        }
    }

    pub(crate) fn is_meant_for(&self, letter: char) -> bool {
        self.characters
            .as_ref()
            .is_none_or(|characters| characters.hold(letter))
    }
}

fn run_of(length: usize, font: &gpui::Font) -> TextRun {
    TextRun {
        len: length,
        font: font.clone(),
        color: Hsla::default(),
        background_color: None,
        underline: None,
        strikethrough: None,
    }
}

fn joins_letter_before(letter: char) -> bool {
    let is_mark = matches!(
        letter.general_category(),
        GeneralCategory::NonspacingMark
            | GeneralCategory::SpacingMark
            | GeneralCategory::EnclosingMark
    );
    is_mark || is_invisible(letter)
}

fn is_invisible(letter: char) -> bool {
    matches!(
        letter.general_category(),
        GeneralCategory::Format | GeneralCategory::Control
    )
}

fn distance_between(wanted: Wanted, face: &FontFace) -> (bool, u8, u16) {
    let FontWeight(weight) = wanted.weight;
    let FontWeight(face_weight) = face.weight;
    let turn = match weight {
        400..=500 if (weight..=500).contains(&face_weight) => 0,
        400..=500 if face_weight < weight => 1,
        400..=500 => 2,
        0..400 => u8::from(face_weight > weight),
        _ => u8::from(face_weight < weight),
    };
    (
        wanted.is_italic != face.is_italic,
        turn,
        face_weight.abs_diff(weight),
    )
}

fn read_font_file(family: &str, read: impl FnOnce() -> Option<Vec<u8>>) -> Option<&'static [u8]> {
    let mut files = READ_FONT_FILES
        .lock()
        .unwrap_or_else(PoisonError::into_inner);
    *files
        .entry(family.to_string())
        .or_insert_with(|| Some(font_file::renamed(read()?, family)?.leak()))
}

#[cfg(test)]
mod tests;
