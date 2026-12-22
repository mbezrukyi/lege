use unicode_bidi::{BidiClass, bidi_class};

use crate::cascade::Direction;
use crate::{Child, Element};

const ATTRIBUTE: &str = "dir";
const ISOLATED_ELEMENT: &str = "bdi";
const ELEMENTS_WHOSE_TEXT_COUNTS_NOTHING: [&str; 4] =
    [ISOLATED_ELEMENT, "script", "style", "textarea"];

enum AttributeState {
    Set(Direction),
    Auto,
}

impl AttributeState {
    fn on(element: &impl Element) -> Option<AttributeState> {
        match element.attribute(ATTRIBUTE)?.to_ascii_lowercase().as_str() {
            "ltr" => Some(AttributeState::Set(Direction::LeftToRight)),
            "rtl" => Some(AttributeState::Set(Direction::RightToLeft)),
            "auto" => Some(AttributeState::Auto),
            _ => None,
        }
    }
}

pub fn attribute_text_direction(
    element: &impl Element,
    text: &str,
    element_direction: Direction,
) -> Direction {
    match AttributeState::on(element) {
        Some(AttributeState::Auto) => first_letter_direction(text).unwrap_or_default(),
        _ => element_direction,
    }
}

pub(crate) fn directionality_of<E: Element>(element: &E) -> Direction {
    match AttributeState::on(element) {
        Some(AttributeState::Set(direction)) => direction,
        Some(AttributeState::Auto) => contained_directionality(element).unwrap_or_default(),
        None if element.name() == ISOLATED_ELEMENT => {
            contained_directionality(element).unwrap_or_default()
        }
        None => element
            .parent()
            .map_or(Direction::default(), |parent| directionality_of(&parent)),
    }
}

fn contained_directionality<E: Element>(element: &E) -> Option<Direction> {
    element.children().find_map(|child| match child {
        Child::Text(text) => first_letter_direction(text),
        Child::Element(inner)
            if AttributeState::on(&inner).is_some()
                || ELEMENTS_WHOSE_TEXT_COUNTS_NOTHING.contains(&inner.name()) =>
        {
            None
        }
        Child::Element(inner) => contained_directionality(&inner),
    })
}

fn first_letter_direction(text: &str) -> Option<Direction> {
    text.chars()
        .find_map(|character| match bidi_class(character) {
            BidiClass::L => Some(Direction::LeftToRight),
            BidiClass::R | BidiClass::AL => Some(Direction::RightToLeft),
            _ => None,
        })
}
