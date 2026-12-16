use crate::properties::is_on_the_short_list;

const PIXELS_IN_A_POINT: f32 = 96.0 / 72.0;
const PIXELS_IN_AN_INCH: f32 = 96.0;
const PIXELS_IN_A_CENTIMETRE: f32 = 96.0 / 2.54;
const PIXELS_IN_A_MILLIMETRE: f32 = 96.0 / 25.4;
const LARGEST_DIFFERENCE_OF_EQUAL_WIDTHS: f32 = 0.5;
const MEDIA_THAT_LEGE_IS: [&str; 2] = ["all", "screen"];

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Screen {
    pub width_in_pixels: f32,
    pub text_size_in_pixels: f32,
}

pub(crate) fn media_hold(media: &str, screen: Screen) -> bool {
    let media = media.trim().to_ascii_lowercase();
    media.is_empty()
        || media
            .split(',')
            .any(|query| media_query_holds(query, screen))
}

fn media_query_holds(query: &str, screen: Screen) -> bool {
    let query = query.trim();
    let (is_negated, query) = match query.strip_prefix("not ") {
        Some(rest) => (true, rest.trim()),
        None => (false, query.strip_prefix("only ").unwrap_or(query).trim()),
    };
    let mut holds = !query.is_empty();
    for (position, part) in query.split(" and ").enumerate() {
        let part = part.trim();
        holds &= match part.strip_prefix('(') {
            Some(feature) => media_feature_holds(feature.trim_end_matches(')'), screen),
            None => position == 0 && MEDIA_THAT_LEGE_IS.contains(&part),
        };
    }
    holds != is_negated
}

fn media_feature_holds(feature: &str, screen: Screen) -> bool {
    let Some((name, value)) = feature.split_once(':') else {
        return false;
    };
    let Some(width) = length_in_pixels(value, screen) else {
        return false;
    };
    match name.trim() {
        "min-width" | "min-device-width" => screen.width_in_pixels >= width,
        "max-width" | "max-device-width" => screen.width_in_pixels <= width,
        "width" | "device-width" => {
            (screen.width_in_pixels - width).abs() <= LARGEST_DIFFERENCE_OF_EQUAL_WIDTHS
        }
        _ => false,
    }
}

fn length_in_pixels(text: &str, screen: Screen) -> Option<f32> {
    let text = text.trim();
    let unit_start = text
        .find(|character: char| character.is_ascii_alphabetic())
        .unwrap_or(text.len());
    let number: f32 = text[..unit_start].trim().parse().ok()?;
    match &text[unit_start..] {
        "px" | "" => Some(number),
        "em" | "rem" => Some(number * screen.text_size_in_pixels),
        "pt" => Some(number * PIXELS_IN_A_POINT),
        "in" => Some(number * PIXELS_IN_AN_INCH),
        "cm" => Some(number * PIXELS_IN_A_CENTIMETRE),
        "mm" => Some(number * PIXELS_IN_A_MILLIMETRE),
        _ => None,
    }
}

pub(crate) fn supports_holds(condition: &str) -> bool {
    let condition = condition.trim();
    if let Some(negated) = strip_word(condition, "not") {
        return !supports_holds(negated);
    }
    let Some((first, mut rest)) = split_after_parentheses(condition) else {
        return false;
    };
    let mut holds = in_parentheses_holds(first);
    loop {
        rest = rest.trim();
        if rest.is_empty() {
            return holds;
        }
        let (joins_with_and, after_word) = match (strip_word(rest, "and"), strip_word(rest, "or")) {
            (Some(after_word), _) => (true, after_word),
            (None, Some(after_word)) => (false, after_word),
            (None, None) => return false,
        };
        let Some((next, after_next)) = split_after_parentheses(after_word.trim()) else {
            return false;
        };
        let next_holds = in_parentheses_holds(next);
        holds = if joins_with_and {
            holds && next_holds
        } else {
            holds || next_holds
        };
        rest = after_next;
    }
}

fn strip_word<'a>(text: &'a str, word: &str) -> Option<&'a str> {
    let head = text.get(..word.len())?;
    let rest = &text[word.len()..];
    (head.eq_ignore_ascii_case(word) && rest.starts_with([' ', '(', '\t', '\n'])).then_some(rest)
}

fn split_after_parentheses(text: &str) -> Option<(&str, &str)> {
    if !text.starts_with('(') {
        return None;
    }
    let mut depth = 0usize;
    for (index, character) in text.char_indices() {
        match character {
            '(' => depth += 1,
            ')' => {
                depth -= 1;
                if depth == 0 {
                    return Some((&text[1..index], &text[index + 1..]));
                }
            }
            _ => {}
        }
    }
    None
}

fn in_parentheses_holds(inside: &str) -> bool {
    let inside = inside.trim();
    if inside.starts_with('(') || strip_word(inside, "not").is_some() {
        return supports_holds(inside);
    }
    inside
        .split_once(':')
        .is_some_and(|(property_name, _)| is_on_the_short_list(property_name))
}
