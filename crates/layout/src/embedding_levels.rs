use content::{DirectedRun, Inline, Marker, TextDirection};
use unicode_bidi::{BidiClass, BidiInfo, Direction, Level, bidi_class, get_base_direction};

const FIRST_HEBREW_CHARACTER: char = '\u{590}';
const PICTURE: &str = "\u{fffc}";
const LEFT_TO_RIGHT_EMBEDDING: &str = "\u{202a}";
const RIGHT_TO_LEFT_EMBEDDING: &str = "\u{202b}";
const LEFT_TO_RIGHT_OVERRIDE: &str = "\u{202d}";
const RIGHT_TO_LEFT_OVERRIDE: &str = "\u{202e}";
const EMBEDDING_END: &str = "\u{202c}";
const LEFT_TO_RIGHT_ISOLATE: &str = "\u{2066}";
const RIGHT_TO_LEFT_ISOLATE: &str = "\u{2067}";
const FIRST_LETTER_ISOLATE: &str = "\u{2068}";
const ISOLATE_END: &str = "\u{2069}";

pub(crate) fn level_of(text_direction: TextDirection) -> Level {
    match text_direction {
        TextDirection::LeftToRight => Level::ltr(),
        TextDirection::RightToLeft => Level::rtl(),
    }
}

pub(crate) fn text_direction_at(level: Level) -> TextDirection {
    match level.is_rtl() {
        true => TextDirection::RightToLeft,
        false => TextDirection::LeftToRight,
    }
}

pub(crate) fn levels_in(text: &str, text_direction: TextDirection) -> Vec<Level> {
    let base_level = level_of(text_direction);
    match base_level.is_ltr() && !text.chars().any(can_turn_order) {
        true => vec![base_level; text.len()],
        false => BidiInfo::new(text, Some(base_level)).levels,
    }
}

fn can_turn_order(character: char) -> bool {
    character >= FIRST_HEBREW_CHARACTER
        && matches!(
            bidi_class(character),
            BidiClass::R
                | BidiClass::AL
                | BidiClass::AN
                | BidiClass::RLE
                | BidiClass::RLO
                | BidiClass::RLI
        )
}

pub(crate) fn levels_by_inline(
    inlines: &[Inline],
    text_direction: TextDirection,
) -> Vec<Vec<Level>> {
    let text: String = inlines.iter().map(ordered_text_of).collect();
    let mut levels = levels_in(&text, text_direction).into_iter();
    inlines
        .iter()
        .map(|inline| {
            let length = ordered_text_of(inline).len();
            levels.by_ref().take(length).collect()
        })
        .collect()
}

pub(crate) fn first_letter_direction(inlines: &[Inline]) -> Option<TextDirection> {
    let text: String = inlines.iter().map(ordered_text_of).collect();
    match get_base_direction(text.as_str()) {
        Direction::Ltr => Some(TextDirection::LeftToRight),
        Direction::Rtl => Some(TextDirection::RightToLeft),
        Direction::Mixed => None,
    }
}

pub(crate) fn order_from_left(levels: &[Level]) -> Vec<usize> {
    BidiInfo::reorder_visual(levels)
}

fn ordered_text_of(inline: &Inline) -> &str {
    match inline {
        Inline::Text(span) | Inline::AddedText(span) | Inline::Marker(Marker::Text(span)) => {
            &span.text
        }
        Inline::Picture(picture) => picture.words_in_line().unwrap_or(PICTURE),
        Inline::Marker(Marker::Picture(_)) => PICTURE,
        Inline::LineBreak => "",
        Inline::RunStart(run) => match run {
            DirectedRun::Embedded(TextDirection::LeftToRight) => LEFT_TO_RIGHT_EMBEDDING,
            DirectedRun::Embedded(TextDirection::RightToLeft) => RIGHT_TO_LEFT_EMBEDDING,
            DirectedRun::Isolated(TextDirection::LeftToRight) => LEFT_TO_RIGHT_ISOLATE,
            DirectedRun::Isolated(TextDirection::RightToLeft) => RIGHT_TO_LEFT_ISOLATE,
            DirectedRun::IsolatedByFirstLetter => FIRST_LETTER_ISOLATE,
            DirectedRun::Overridden(TextDirection::LeftToRight) => LEFT_TO_RIGHT_OVERRIDE,
            DirectedRun::Overridden(TextDirection::RightToLeft) => RIGHT_TO_LEFT_OVERRIDE,
        },
        Inline::RunEnd(run) => match run {
            DirectedRun::Embedded(_) | DirectedRun::Overridden(_) => EMBEDDING_END,
            DirectedRun::Isolated(_) | DirectedRun::IsolatedByFirstLetter => ISOLATE_END,
        },
    }
}

#[cfg(test)]
mod tests;
