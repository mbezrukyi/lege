use std::ops::RangeInclusive;

use crate::Size;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Font {
    pub size: Size,
    pub weight: FontWeight,
    pub is_italic: bool,
    pub typeface: Typeface,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct FontWeight(pub u16);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Typeface {
    FromSettings(FontSetting),
    Listed(FontListIndex),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum FontSetting {
    #[default]
    Reading,
    Code,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct FontListIndex(pub u16);

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FontList {
    pub families: Vec<FontFamily>,
    pub last: FontSetting,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FontFamily {
    Brought { name: String, faces: Vec<FontFace> },
    Named(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FontFace {
    pub files: Vec<FontHref>,
    pub weight: FontWeight,
    pub is_italic: bool,
    pub characters: Option<CharacterRanges>,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct CharacterRanges(pub Vec<RangeInclusive<u32>>);

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct FontHref(pub String);

impl FontWeight {
    pub const NORMAL: FontWeight = FontWeight(400);
    pub const BOLD: FontWeight = FontWeight(700);
}

impl Typeface {
    pub const READING: Typeface = Typeface::FromSettings(FontSetting::Reading);
    pub const CODE: Typeface = Typeface::FromSettings(FontSetting::Code);
}

impl Default for Font {
    fn default() -> Self {
        Font {
            size: Size::TEXT_SIZE,
            weight: FontWeight::NORMAL,
            is_italic: false,
            typeface: Typeface::READING,
        }
    }
}

impl CharacterRanges {
    pub fn hold(&self, character: char) -> bool {
        self.0
            .iter()
            .any(|range| range.contains(&u32::from(character)))
    }
}
