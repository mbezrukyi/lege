use std::collections::BTreeSet;

use crate::config::{FontFamily, SystemFontFamilies};

pub trait SystemFonts {
    fn families(&self) -> SystemFontFamilies;

    fn families_with(&self, letters: &BTreeSet<char>) -> Vec<FontFamily>;
}
