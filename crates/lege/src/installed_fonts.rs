use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::sync::{Arc, LazyLock, Mutex, PoisonError};

use fontdb::{Database, FaceInfo, Source, Style, Weight};
use gpui::App;
use session::config::{FontFamily, SystemFontFamilies};
use session::system_fonts::{CHARACTERS_OF_CODE_AND_INTERFACE, LetterWidths, SystemFonts};
use ttf_parser::{Face, GlyphId};

use crate::fonts::FONT_FILES;

const LETTER_THAT_GPUI_NEEDS: char = 'm';

type FoundFamilies = HashMap<(BTreeSet<char>, LetterWidths), Vec<FontFamily>>;

#[derive(Clone)]
pub struct InstalledFonts {
    families: SystemFontFamilies,
    database: Arc<LazyLock<Database>>,
    found: Arc<Mutex<FoundFamilies>>,
}

fn system_and_shipped_fonts() -> Database {
    let mut database = Database::new();
    database.load_system_fonts();
    for file in FONT_FILES {
        database.load_font_source(Source::Binary(Arc::new(file)));
    }
    database
}

fn distance_from_regular(face: &FaceInfo) -> (bool, u16) {
    (
        face.style != Style::Normal,
        face.weight.0.abs_diff(Weight::NORMAL.0),
    )
}

fn glyph_with_shape(character: char, face: &Face<'_>) -> Option<GlyphId> {
    let glyph = face.glyph_index(character)?;
    face.glyph_bounding_box(glyph).map(|_| glyph)
}

fn have_same_width(glyphs: &[GlyphId], face: &Face<'_>) -> bool {
    let mut widths = glyphs.iter().map(|glyph| face.glyph_hor_advance(*glyph));
    let first = widths.next();
    widths.all(|width| Some(width) == first)
}

impl InstalledFonts {
    pub fn of(cx: &App) -> InstalledFonts {
        InstalledFonts {
            families: SystemFontFamilies(cx.text_system().all_font_names()),
            database: Arc::new(LazyLock::new(system_and_shipped_fonts)),
            found: Arc::default(),
        }
    }

    pub(crate) fn warm(&self) {
        let characters = CHARACTERS_OF_CODE_AND_INTERFACE.collect();
        for letter_widths in [LetterWidths::Same, LetterWidths::Any] {
            self.families_with(&characters, letter_widths);
        }
    }

    fn regular_faces(&self) -> BTreeMap<&str, &FaceInfo> {
        let mut regular_faces: BTreeMap<&str, &FaceInfo> = BTreeMap::new();
        for face in self.database.faces() {
            let Some((name, _)) = face.families.first() else {
                continue;
            };
            let regular = regular_faces.entry(name).or_insert(face);
            if distance_from_regular(face) < distance_from_regular(regular) {
                *regular = face;
            }
        }
        regular_faces
    }

    fn has_characters(
        &self,
        face: &FaceInfo,
        characters: &BTreeSet<char>,
        letter_widths: LetterWidths,
    ) -> bool {
        self.database
            .with_face_data(face.id, |file, index| {
                Face::parse(file, index).is_ok_and(|face| {
                    let glyphs: Option<Vec<GlyphId>> = characters
                        .iter()
                        .chain([&LETTER_THAT_GPUI_NEEDS])
                        .map(|character| glyph_with_shape(*character, &face))
                        .collect();
                    glyphs.is_some_and(|glyphs| match letter_widths {
                        LetterWidths::Any => true,
                        LetterWidths::Same => have_same_width(&glyphs, &face),
                    })
                })
            })
            .unwrap_or_default()
    }
}

impl SystemFonts for InstalledFonts {
    fn families(&self) -> SystemFontFamilies {
        self.families.clone()
    }

    fn families_with(
        &self,
        characters: &BTreeSet<char>,
        letter_widths: LetterWidths,
    ) -> Vec<FontFamily> {
        let asked = (characters.clone(), letter_widths);
        let found = || self.found.lock().unwrap_or_else(PoisonError::into_inner);
        let known = found().get(&asked).cloned();
        if let Some(families) = known {
            return families;
        }
        let families: Vec<FontFamily> = self
            .regular_faces()
            .into_iter()
            .filter(|(_, face)| self.has_characters(face, characters, letter_widths))
            .map(|(name, _)| FontFamily(name.to_string()))
            .collect();
        found().insert(asked, families.clone());
        families
    }
}

#[cfg(test)]
mod tests;
