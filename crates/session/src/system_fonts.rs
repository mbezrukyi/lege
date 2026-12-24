use std::collections::BTreeSet;
use std::ops::RangeInclusive;

use crate::config::{FontFamily, SystemFontFamilies};

pub const CODE_AND_INTERFACE_CHARACTERS: RangeInclusive<char> = '!'..='~';

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum LetterWidths {
    Any,
    Same,
}

pub trait SystemFonts {
    fn families(&self) -> SystemFontFamilies;

    fn families_with(
        &self,
        characters: &BTreeSet<char>,
        letter_widths: LetterWidths,
    ) -> Vec<FontFamily>;
}
