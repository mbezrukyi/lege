use std::ops::RangeInclusive;

use crate::cascade::Direction;

const SYMBOL_SUFFIX: &str = " ";
const NUMBER_SUFFIX: &str = ". ";
const NEGATIVE_SIGN: char = '-';
const LEADING_ZERO_WIDTH: usize = 2;
const LEADING_ZERO: char = '0';
const ROMAN_RANGE: RangeInclusive<i64> = 1..=3999;
const ARMENIAN_RANGE: RangeInclusive<i64> = 1..=9999;
const GEORGIAN_RANGE: RangeInclusive<i64> = 1..=19999;
const LOWER_LATIN: [char; 26] = [
    'a', 'b', 'c', 'd', 'e', 'f', 'g', 'h', 'i', 'j', 'k', 'l', 'm', 'n', 'o', 'p', 'q', 'r', 's',
    't', 'u', 'v', 'w', 'x', 'y', 'z',
];
const UPPER_LATIN: [char; 26] = [
    'A', 'B', 'C', 'D', 'E', 'F', 'G', 'H', 'I', 'J', 'K', 'L', 'M', 'N', 'O', 'P', 'Q', 'R', 'S',
    'T', 'U', 'V', 'W', 'X', 'Y', 'Z',
];
const LOWER_GREEK: [char; 24] = [
    'α', 'β', 'γ', 'δ', 'ε', 'ζ', 'η', 'θ', 'ι', 'κ', 'λ', 'μ', 'ν', 'ξ', 'ο', 'π', 'ρ', 'σ', 'τ',
    'υ', 'φ', 'χ', 'ψ', 'ω',
];
const LOWER_ROMAN: [(i64, &str); 13] = [
    (1000, "m"),
    (900, "cm"),
    (500, "d"),
    (400, "cd"),
    (100, "c"),
    (90, "xc"),
    (50, "l"),
    (40, "xl"),
    (10, "x"),
    (9, "ix"),
    (5, "v"),
    (4, "iv"),
    (1, "i"),
];
const UPPER_ROMAN: [(i64, &str); 13] = [
    (1000, "M"),
    (900, "CM"),
    (500, "D"),
    (400, "CD"),
    (100, "C"),
    (90, "XC"),
    (50, "L"),
    (40, "XL"),
    (10, "X"),
    (9, "IX"),
    (5, "V"),
    (4, "IV"),
    (1, "I"),
];
const ARMENIAN: [(i64, &str); 36] = [
    (9000, "\u{554}"),
    (8000, "\u{553}"),
    (7000, "\u{552}"),
    (6000, "\u{551}"),
    (5000, "\u{550}"),
    (4000, "\u{54F}"),
    (3000, "\u{54E}"),
    (2000, "\u{54D}"),
    (1000, "\u{54C}"),
    (900, "\u{54B}"),
    (800, "\u{54A}"),
    (700, "\u{549}"),
    (600, "\u{548}"),
    (500, "\u{547}"),
    (400, "\u{546}"),
    (300, "\u{545}"),
    (200, "\u{544}"),
    (100, "\u{543}"),
    (90, "\u{542}"),
    (80, "\u{541}"),
    (70, "\u{540}"),
    (60, "\u{53F}"),
    (50, "\u{53E}"),
    (40, "\u{53D}"),
    (30, "\u{53C}"),
    (20, "\u{53B}"),
    (10, "\u{53A}"),
    (9, "\u{539}"),
    (8, "\u{538}"),
    (7, "\u{537}"),
    (6, "\u{536}"),
    (5, "\u{535}"),
    (4, "\u{534}"),
    (3, "\u{533}"),
    (2, "\u{532}"),
    (1, "\u{531}"),
];
const LOWER_ARMENIAN: [(i64, &str); 36] = [
    (9000, "\u{584}"),
    (8000, "\u{583}"),
    (7000, "\u{582}"),
    (6000, "\u{581}"),
    (5000, "\u{580}"),
    (4000, "\u{57F}"),
    (3000, "\u{57E}"),
    (2000, "\u{57D}"),
    (1000, "\u{57C}"),
    (900, "\u{57B}"),
    (800, "\u{57A}"),
    (700, "\u{579}"),
    (600, "\u{578}"),
    (500, "\u{577}"),
    (400, "\u{576}"),
    (300, "\u{575}"),
    (200, "\u{574}"),
    (100, "\u{573}"),
    (90, "\u{572}"),
    (80, "\u{571}"),
    (70, "\u{570}"),
    (60, "\u{56F}"),
    (50, "\u{56E}"),
    (40, "\u{56D}"),
    (30, "\u{56C}"),
    (20, "\u{56B}"),
    (10, "\u{56A}"),
    (9, "\u{569}"),
    (8, "\u{568}"),
    (7, "\u{567}"),
    (6, "\u{566}"),
    (5, "\u{565}"),
    (4, "\u{564}"),
    (3, "\u{563}"),
    (2, "\u{562}"),
    (1, "\u{561}"),
];
const GEORGIAN: [(i64, &str); 37] = [
    (10000, "\u{10F5}"),
    (9000, "\u{10F0}"),
    (8000, "\u{10EF}"),
    (7000, "\u{10F4}"),
    (6000, "\u{10EE}"),
    (5000, "\u{10ED}"),
    (4000, "\u{10EC}"),
    (3000, "\u{10EB}"),
    (2000, "\u{10EA}"),
    (1000, "\u{10E9}"),
    (900, "\u{10E8}"),
    (800, "\u{10E7}"),
    (700, "\u{10E6}"),
    (600, "\u{10E5}"),
    (500, "\u{10E4}"),
    (400, "\u{10F3}"),
    (300, "\u{10E2}"),
    (200, "\u{10E1}"),
    (100, "\u{10E0}"),
    (90, "\u{10DF}"),
    (80, "\u{10DE}"),
    (70, "\u{10DD}"),
    (60, "\u{10F2}"),
    (50, "\u{10DC}"),
    (40, "\u{10DB}"),
    (30, "\u{10DA}"),
    (20, "\u{10D9}"),
    (10, "\u{10D8}"),
    (9, "\u{10D7}"),
    (8, "\u{10F1}"),
    (7, "\u{10D6}"),
    (6, "\u{10D5}"),
    (5, "\u{10D4}"),
    (4, "\u{10D3}"),
    (3, "\u{10D2}"),
    (2, "\u{10D1}"),
    (1, "\u{10D0}"),
];
const NAMES: [(&str, CounterStyle); 18] = [
    ("disc", CounterStyle::Disc),
    ("circle", CounterStyle::Circle),
    ("square", CounterStyle::Square),
    ("disclosure-open", CounterStyle::DisclosureOpen),
    ("disclosure-closed", CounterStyle::DisclosureClosed),
    ("decimal", CounterStyle::Decimal),
    ("decimal-leading-zero", CounterStyle::DecimalLeadingZero),
    ("lower-roman", CounterStyle::LowerRoman),
    ("upper-roman", CounterStyle::UpperRoman),
    ("lower-alpha", CounterStyle::LowerLatin),
    ("lower-latin", CounterStyle::LowerLatin),
    ("upper-alpha", CounterStyle::UpperLatin),
    ("upper-latin", CounterStyle::UpperLatin),
    ("lower-greek", CounterStyle::LowerGreek),
    ("armenian", CounterStyle::Armenian),
    ("upper-armenian", CounterStyle::Armenian),
    ("lower-armenian", CounterStyle::LowerArmenian),
    ("georgian", CounterStyle::Georgian),
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CounterStyle {
    Disc,
    Circle,
    Square,
    DisclosureOpen,
    DisclosureClosed,
    Decimal,
    DecimalLeadingZero,
    LowerRoman,
    UpperRoman,
    LowerLatin,
    UpperLatin,
    LowerGreek,
    Armenian,
    LowerArmenian,
    Georgian,
}

impl CounterStyle {
    pub(crate) fn named(name: &str) -> CounterStyle {
        NAMES
            .iter()
            .find(|(known, _)| *known == name)
            .map_or(CounterStyle::Decimal, |(_, counter_style)| *counter_style)
    }

    pub fn marker_text(self, number: i64, direction: Direction) -> String {
        let suffix = match self.symbol(direction) {
            Some(_) => SYMBOL_SUFFIX,
            None => NUMBER_SUFFIX,
        };
        format!("{}{suffix}", self.representation(number, direction))
    }

    fn symbol(self, direction: Direction) -> Option<char> {
        match self {
            CounterStyle::Disc => Some('\u{2022}'),
            CounterStyle::Circle => Some('\u{25E6}'),
            CounterStyle::Square => Some('\u{25AA}'),
            CounterStyle::DisclosureOpen => Some('\u{25BE}'),
            CounterStyle::DisclosureClosed => Some(match direction {
                Direction::LeftToRight => '\u{25B8}',
                Direction::RightToLeft => '\u{25C2}',
            }),
            _ => None,
        }
    }

    pub fn representation(self, number: i64, direction: Direction) -> String {
        if let Some(symbol) = self.symbol(direction) {
            return symbol.to_string();
        }
        let shown = match self {
            CounterStyle::LowerRoman => additive(number, &LOWER_ROMAN, ROMAN_RANGE),
            CounterStyle::UpperRoman => additive(number, &UPPER_ROMAN, ROMAN_RANGE),
            CounterStyle::Armenian => additive(number, &ARMENIAN, ARMENIAN_RANGE),
            CounterStyle::LowerArmenian => additive(number, &LOWER_ARMENIAN, ARMENIAN_RANGE),
            CounterStyle::Georgian => additive(number, &GEORGIAN, GEORGIAN_RANGE),
            CounterStyle::LowerLatin => alphabetic(number, &LOWER_LATIN),
            CounterStyle::UpperLatin => alphabetic(number, &UPPER_LATIN),
            CounterStyle::LowerGreek => alphabetic(number, &LOWER_GREEK),
            CounterStyle::DecimalLeadingZero => Some(decimal(number, LEADING_ZERO_WIDTH)),
            _ => None,
        };
        shown.unwrap_or_else(|| decimal(number, 0))
    }
}

fn decimal(number: i64, width: usize) -> String {
    let mut digits = number.unsigned_abs().to_string();
    while digits.len() < width {
        digits.insert(0, LEADING_ZERO);
    }
    match number < 0 {
        true => format!("{NEGATIVE_SIGN}{digits}"),
        false => digits,
    }
}

fn alphabetic(number: i64, symbols: &[char]) -> Option<String> {
    if number < 1 {
        return None;
    }
    let base = symbols.len() as i64;
    let mut rest = number;
    let mut reversed = Vec::new();
    while rest > 0 {
        rest -= 1;
        reversed.push(symbols[(rest % base) as usize]);
        rest /= base;
    }
    Some(reversed.into_iter().rev().collect())
}

fn additive(number: i64, symbols: &[(i64, &str)], range: RangeInclusive<i64>) -> Option<String> {
    if !range.contains(&number) {
        return None;
    }
    let mut rest = number;
    let mut shown = String::new();
    for (weight, symbol) in symbols {
        while rest >= *weight {
            shown.push_str(symbol);
            rest -= weight;
        }
    }
    Some(shown)
}

#[cfg(test)]
mod tests;
