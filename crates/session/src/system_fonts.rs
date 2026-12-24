use std::collections::BTreeSet;
use std::ops::RangeInclusive;

use crate::config::{FontFamily, SystemFontFamilies};

pub const CHARACTERS_OF_CODE_AND_INTERFACE: RangeInclusive<char> = '!'..='~';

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
