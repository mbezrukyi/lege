use crate::TextAlign;
use crate::scanner::{COMMENT_END, COMMENT_START, Scanner};

pub(crate) const NORMAL_WEIGHT: u16 = 400;
pub(crate) const BOLD_WEIGHT: u16 = 700;
const LIGHTEST_WEIGHT: f32 = 1.0;
const HEAVIEST_WEIGHT: f32 = 1000.0;
const MARK_OF_IMPORTANT: char = '!';
const WORD_OF_IMPORTANT: &str = "important";
const UNIT_OF_A_PERCENT: &str = "%";

pub(crate) const PROPERTY_COUNT: usize = 8;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Property {
    FontStyle,
    FontWeight,
    TextAlign,
    Display,
    Visibility,
    BreakBefore,
    BreakAfter,
    Height,
}

const EVERY_PROPERTY: [Property; PROPERTY_COUNT] = [
    Property::FontStyle,
    Property::FontWeight,
    Property::TextAlign,
    Property::Display,
    Property::Visibility,
    Property::BreakBefore,
    Property::BreakAfter,
    Property::Height,
];

const NAMES_ON_THE_SHORT_LIST: [&str; 12] = [
    "font-style",
    "font-weight",
    "font",
    "text-align",
    "display",
    "visibility",
    "page-break-before",
    "break-before",
    "page-break-after",
    "break-after",
    "height",
    "all",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Specified {
    Inherit,
    Initial,
    Italic(bool),
    Weight(u16),
    Bolder,
    Lighter,
    TextAlign(TextAlign),
    Displayed(bool),
    Visible(bool),
    BreaksPage(bool),
    HasHeight(bool),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Declaration {
    pub(crate) property: Property,
    pub(crate) specified: Specified,
    pub(crate) is_important: bool,
}

const DISPLAY_VALUES_THAT_SHOW: [&str; 31] = [
    "inline",
    "block",
    "inline-block",
    "list-item",
    "table",
    "inline-table",
    "table-row-group",
    "table-header-group",
    "table-footer-group",
    "table-row",
    "table-column-group",
    "table-column",
    "table-cell",
    "table-caption",
    "flex",
    "inline-flex",
    "grid",
    "inline-grid",
    "contents",
    "flow-root",
    "ruby",
    "ruby-text",
    "-webkit-box",
    "-webkit-inline-box",
    "flow",
    "math",
    "block ruby",
    "inline list-item",
    "block flow",
    "inline flow",
    "-webkit-flex",
];
const FONT_SIZE_KEYWORDS: [&str; 9] = [
    "xx-small", "x-small", "small", "medium", "large", "x-large", "xx-large", "larger", "smaller",
];
const SYSTEM_FONTS: [&str; 6] = [
    "caption",
    "icon",
    "menu",
    "message-box",
    "small-caption",
    "status-bar",
];

impl Property {
    pub(crate) fn index(self) -> usize {
        self as usize
    }

    pub(crate) fn is_inherited(self) -> bool {
        matches!(
            self,
            Property::FontStyle | Property::FontWeight | Property::TextAlign | Property::Visibility
        )
    }
}

pub(crate) fn is_on_the_short_list(property_name: &str) -> bool {
    NAMES_ON_THE_SHORT_LIST.contains(&property_name.trim().to_ascii_lowercase().as_str())
}

pub(crate) fn declarations_of(block: &str) -> Vec<Declaration> {
    let mut scanner = Scanner::new(block);
    let mut declarations = Vec::new();
    loop {
        scanner.skip_space();
        if scanner.is_at_end() {
            return declarations;
        }
        let name = scanner.name();
        scanner.skip_space();
        let has_colon = scanner.eat(":");
        let value = scanner.until(&[';']);
        scanner.eat(";");
        let (Some(name), true) = (name, has_colon) else {
            continue;
        };
        let value = without_comments(value).trim().to_ascii_lowercase();
        let (value, is_important) = match value.rsplit_once(MARK_OF_IMPORTANT) {
            Some((before, after)) if after.trim() == WORD_OF_IMPORTANT => (before.trim(), true),
            _ => (value.as_str(), false),
        };
        let name = name.to_ascii_lowercase();
        declarations.extend(
            specified_by(&name, value)
                .into_iter()
                .map(|(property, specified)| Declaration {
                    property,
                    specified,
                    is_important,
                }),
        );
    }
}

fn without_comments(value: &str) -> String {
    let mut text = String::with_capacity(value.len());
    let mut rest = value;
    while let Some(start) = rest.find(COMMENT_START) {
        text.push_str(&rest[..start]);
        text.push(' ');
        rest = rest[start..]
            .find(COMMENT_END)
            .map_or("", |end| &rest[start + end + COMMENT_END.len()..]);
    }
    text.push_str(rest);
    text
}

fn specified_by(name: &str, value: &str) -> Vec<(Property, Specified)> {
    let one = |property: Property, read: fn(&str) -> Option<Specified>| {
        global_keyword(property, value)
            .or_else(|| read(value))
            .map(|specified| (property, specified))
            .into_iter()
            .collect()
    };
    match name {
        "font-style" => one(Property::FontStyle, font_style),
        "font-weight" => one(Property::FontWeight, font_weight),
        "text-align" => one(Property::TextAlign, text_align),
        "display" => one(Property::Display, display),
        "visibility" => one(Property::Visibility, visibility),
        "page-break-before" => one(Property::BreakBefore, page_break),
        "break-before" => one(Property::BreakBefore, fragment_break),
        "page-break-after" => one(Property::BreakAfter, page_break),
        "break-after" => one(Property::BreakAfter, fragment_break),
        "height" => one(Property::Height, height),
        "all" => EVERY_PROPERTY
            .into_iter()
            .filter_map(|property| {
                global_keyword(property, value).map(|specified| (property, specified))
            })
            .collect(),
        "font" => {
            if let Some(keyword) = global_keyword(Property::FontStyle, value) {
                return vec![
                    (Property::FontStyle, keyword),
                    (Property::FontWeight, keyword),
                ];
            }
            match font_shorthand(value) {
                Some((style, weight)) => {
                    vec![(Property::FontStyle, style), (Property::FontWeight, weight)]
                }
                None => Vec::new(),
            }
        }
        _ => Vec::new(),
    }
}

fn global_keyword(property: Property, value: &str) -> Option<Specified> {
    match value {
        "inherit" => Some(Specified::Inherit),
        "unset" if property.is_inherited() => Some(Specified::Inherit),
        "initial" | "revert" | "unset" => Some(Specified::Initial),
        _ => None,
    }
}

fn font_style(value: &str) -> Option<Specified> {
    match value.split_whitespace().next()? {
        "normal" if value == "normal" => Some(Specified::Italic(false)),
        "italic" if value == "italic" => Some(Specified::Italic(true)),
        "oblique" => Some(Specified::Italic(true)),
        _ => None,
    }
}

fn font_weight(value: &str) -> Option<Specified> {
    match value {
        "normal" => Some(Specified::Weight(NORMAL_WEIGHT)),
        "bold" => Some(Specified::Weight(BOLD_WEIGHT)),
        "bolder" => Some(Specified::Bolder),
        "lighter" => Some(Specified::Lighter),
        number => {
            let weight: f32 = number.parse().ok()?;
            (LIGHTEST_WEIGHT..=HEAVIEST_WEIGHT)
                .contains(&weight)
                .then_some(Specified::Weight(weight as u16))
        }
    }
}

fn text_align(value: &str) -> Option<Specified> {
    let text_align = match value {
        "center" | "-webkit-center" => TextAlign::Centre,
        "right" | "-webkit-right" | "end" => TextAlign::End,
        "left" | "-webkit-left" | "justify" | "start" => TextAlign::Start,
        "match-parent" | "-webkit-match-parent" => return Some(Specified::Inherit),
        _ => return None,
    };
    Some(Specified::TextAlign(text_align))
}

fn display(value: &str) -> Option<Specified> {
    if value == "none" {
        Some(Specified::Displayed(false))
    } else if DISPLAY_VALUES_THAT_SHOW.contains(&value) {
        Some(Specified::Displayed(true))
    } else {
        None
    }
}

fn visibility(value: &str) -> Option<Specified> {
    match value {
        "hidden" | "collapse" => Some(Specified::Visible(false)),
        "visible" => Some(Specified::Visible(true)),
        _ => None,
    }
}

fn page_break(value: &str) -> Option<Specified> {
    match value {
        "always" | "left" | "right" => Some(Specified::BreaksPage(true)),
        "auto" | "avoid" => Some(Specified::BreaksPage(false)),
        _ => None,
    }
}

fn fragment_break(value: &str) -> Option<Specified> {
    match value {
        "page" | "left" | "right" | "recto" | "verso" => Some(Specified::BreaksPage(true)),
        "auto" | "avoid" | "avoid-page" | "avoid-column" | "column" => {
            Some(Specified::BreaksPage(false))
        }
        _ => None,
    }
}

fn height(value: &str) -> Option<Specified> {
    if value == "auto" {
        return Some(Specified::HasHeight(false));
    }
    let length_of_number = value
        .find(|character: char| !(character.is_ascii_digit() || character == '.'))
        .unwrap_or(value.len());
    let (number, unit) = value.split_at(length_of_number);
    let number: f32 = number.parse().ok()?;
    let is_unit_of_length = !unit.is_empty()
        && unit
            .chars()
            .all(|character| character.is_ascii_alphabetic());
    let is_zero = number == 0.0 && unit.is_empty();
    if is_unit_of_length {
        Some(Specified::HasHeight(number > 0.0))
    } else if is_zero || unit == UNIT_OF_A_PERCENT {
        Some(Specified::HasHeight(false))
    } else {
        None
    }
}

fn font_shorthand(value: &str) -> Option<(Specified, Specified)> {
    let mut style = Specified::Italic(false);
    let mut weight = Specified::Weight(NORMAL_WEIGHT);
    if SYSTEM_FONTS.contains(&value) {
        return Some((style, weight));
    }
    let mut words = value.split_whitespace();
    while let Some(word) = words.next() {
        let is_length = word.starts_with(|first: char| first.is_ascii_digit() || first == '.')
            && !word.chars().all(|character| character.is_ascii_digit());
        let size = word.split('/').next().unwrap_or("");
        if is_length || FONT_SIZE_KEYWORDS.contains(&size) {
            return words.next().map(|_family| (style, weight));
        }
        match word {
            "italic" | "oblique" => style = Specified::Italic(true),
            "normal" | "small-caps" => {}
            word => weight = font_weight(word)?,
        }
    }
    None
}
