use std::ops::RangeInclusive;
use std::sync::Arc;

use crate::cascade::{Referrer, Url};
use crate::properties::{
    NORMAL_WEIGHT, Specified, Value, arguments_of, font_style, font_weight, string_in, url_of,
    values_in, words_of,
};
use crate::scanner::Scanner;

const PROPORTIONAL_GENERIC_NAMES: [&str; 11] = [
    "serif",
    "sans-serif",
    "cursive",
    "fantasy",
    "system-ui",
    "ui-serif",
    "ui-sans-serif",
    "ui-rounded",
    "math",
    "emoji",
    "fangsong",
];
const MONOSPACE_GENERIC_NAMES: [&str; 2] = ["monospace", "ui-monospace"];
const FAMILY_DESCRIPTOR: &str = "font-family";
const FILES_DESCRIPTOR: &str = "src";
const WEIGHT_DESCRIPTOR: &str = "font-weight";
const STYLE_DESCRIPTOR: &str = "font-style";
const CHARACTERS_DESCRIPTOR: &str = "unicode-range";
const CHARACTER_RANGE_START: &str = "u+";
const CHARACTER_RANGE_SIGN: char = '-';
const ANY_DIGIT: char = '?';
const HEXADECIMAL: u32 = 16;

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct FontFamilies {
    pub names: Arc<[String]>,
    pub generic: GenericFamily,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum GenericFamily {
    #[default]
    Proportional,
    Monospace,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FontFace {
    pub family: String,
    pub files: Vec<Url>,
    pub weight: u16,
    pub is_italic: bool,
    pub characters: Option<Vec<RangeInclusive<u32>>>,
}

enum WrittenFamily {
    Named(String),
    Generic(GenericFamily),
}

impl WrittenFamily {
    fn read(written: &str) -> Option<WrittenFamily> {
        if let Some(name) = string_in(written) {
            return Some(WrittenFamily::Named(name));
        }
        let mut scanner = Scanner::new(written);
        let mut words = Vec::new();
        while !scanner.is_at_end() {
            let starts_with_digit = scanner.peek().is_some_and(|first| first.is_ascii_digit());
            words.push(scanner.name().filter(|_| !starts_with_digit)?);
            scanner.skip_space();
        }
        let name = words.join(" ");
        let lowercase = name.to_ascii_lowercase();
        let family = if MONOSPACE_GENERIC_NAMES.contains(&lowercase.as_str()) {
            WrittenFamily::Generic(GenericFamily::Monospace)
        } else if PROPORTIONAL_GENERIC_NAMES.contains(&lowercase.as_str()) {
            WrittenFamily::Generic(GenericFamily::Proportional)
        } else {
            WrittenFamily::Named(name)
        };
        (!words.is_empty()).then_some(family)
    }
}

impl FontFamilies {
    pub(crate) fn read(written: &str) -> Option<FontFamilies> {
        let families: Option<Vec<WrittenFamily>> = arguments_of(written)
            .into_iter()
            .map(WrittenFamily::read)
            .collect();
        let mut names = Vec::new();
        for family in families? {
            match family {
                WrittenFamily::Named(name) => names.push(name),
                WrittenFamily::Generic(generic) => {
                    return Some(FontFamilies {
                        names: names.into(),
                        generic,
                    });
                }
            }
        }
        Some(FontFamilies {
            names: names.into(),
            generic: GenericFamily::Proportional,
        })
    }
}

impl FontFace {
    pub(crate) fn read(block: &str, referrer: &Referrer) -> Option<FontFace> {
        let mut family = None;
        let mut files = None;
        let mut weight = NORMAL_WEIGHT;
        let mut is_italic = false;
        let mut characters = None;
        for written in values_in(block) {
            let lowercase = written.value.to_ascii_lowercase();
            let value = Value {
                lowercase: &lowercase,
                written: &written.value,
                referrer,
            };
            match written.name.as_str() {
                FAMILY_DESCRIPTOR => {
                    if let Some(WrittenFamily::Named(name)) = WrittenFamily::read(value.written) {
                        family = Some(name);
                    }
                }
                FILES_DESCRIPTOR => files = Some(files_in(&value)),
                WEIGHT_DESCRIPTOR => {
                    let lightest = value.lowercase.split_whitespace().next();
                    if let Some(Specified::Weight(read)) = lightest.and_then(font_weight) {
                        weight = read;
                    }
                }
                STYLE_DESCRIPTOR => {
                    if let Some(Specified::Italic(read)) = font_style(value.lowercase) {
                        is_italic = read;
                    }
                }
                CHARACTERS_DESCRIPTOR => {
                    if let Some(read) = character_ranges(value.lowercase) {
                        characters = Some(read);
                    }
                }
                _ => {}
            }
        }
        Some(FontFace {
            family: family?,
            files: files?,
            weight,
            is_italic,
            characters,
        })
    }
}

fn files_in(value: &Value) -> Vec<Url> {
    arguments_of(value.lowercase)
        .into_iter()
        .zip(arguments_of(value.written))
        .filter_map(|(lowercase, written)| {
            let source = Value {
                lowercase,
                written,
                referrer: value.referrer,
            };
            url_of(words_of(&source).first()?)
        })
        .collect()
}

fn character_ranges(value: &str) -> Option<Vec<RangeInclusive<u32>>> {
    let number = |digits: &str| u32::from_str_radix(digits, HEXADECIMAL).ok();
    arguments_of(value)
        .into_iter()
        .map(|range| {
            let range = range.strip_prefix(CHARACTER_RANGE_START)?;
            let (first, last) = match range.split_once(CHARACTER_RANGE_SIGN) {
                Some((first, last)) => (number(first)?, number(last)?),
                None => (
                    number(&range.replace(ANY_DIGIT, "0"))?,
                    number(&range.replace(ANY_DIGIT, "f"))?,
                ),
            };
            Some(first..=last)
        })
        .collect()
}

#[cfg(test)]
mod tests;
