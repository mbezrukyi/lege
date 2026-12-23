use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, LazyLock};

use fontdb::{Database, FaceInfo, Source, Style, Weight};
use gpui::App;
use session::config::{FontFamily, SystemFontFamilies};
use session::system_fonts::SystemFonts;
use ttf_parser::Face;

use crate::fonts::FONT_FILES;

const LETTER_THAT_GPUI_NEEDS: char = 'm';
const USUAL_LETTERS: [std::ops::RangeInclusive<char>; 2] = ['A'..='Z', 'a'..='z'];

#[derive(Clone)]
pub struct InstalledFonts {
    families: SystemFontFamilies,
    database: Arc<LazyLock<Database>>,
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

impl InstalledFonts {
    pub fn of(cx: &App) -> InstalledFonts {
        InstalledFonts {
            families: SystemFontFamilies(cx.text_system().all_font_names()),
            database: Arc::new(LazyLock::new(system_and_shipped_fonts)),
        }
    }

    pub(crate) fn warm(&self) {
        self.families_with(&USUAL_LETTERS.into_iter().flatten().collect());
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

    fn has_letters(&self, face: &FaceInfo, letters: &BTreeSet<char>) -> bool {
        self.database
            .with_face_data(face.id, |file, index| {
                Face::parse(file, index).is_ok_and(|face| {
                    letters
                        .iter()
                        .chain([&LETTER_THAT_GPUI_NEEDS])
                        .all(|letter| face.glyph_index(*letter).is_some())
                })
            })
            .unwrap_or_default()
    }
}

impl SystemFonts for InstalledFonts {
    fn families(&self) -> SystemFontFamilies {
        self.families.clone()
    }

    fn families_with(&self, letters: &BTreeSet<char>) -> Vec<FontFamily> {
        self.regular_faces()
            .into_iter()
            .filter(|(_, face)| self.has_letters(face, letters))
            .map(|(name, _)| FontFamily(name.to_string()))
            .collect()
    }
}

#[cfg(test)]
mod tests;
