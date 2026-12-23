use gpui::SharedString;
use layout::TextDirection;
use unicode_bidi::{BidiInfo, Level};

const FIRST_HEBREW_CHARACTER: char = '\u{590}';
const LEFT_TO_RIGHT_OVERRIDE: char = '\u{202d}';
const RIGHT_TO_LEFT_OVERRIDE: char = '\u{202e}';
const OVERRIDE_END: char = '\u{202c}';
const WORD_JOINER: &str = "\u{2060}";

pub(super) struct DirectedText {
    pub(super) characters: SharedString,
    pub(super) start: usize,
}

impl DirectedText {
    pub(super) fn of(text: &str, text_direction: TextDirection) -> DirectedText {
        if runs_by_itself(text, text_direction) {
            return DirectedText {
                characters: SharedString::new(text),
                start: 0,
            };
        }
        let override_start = match text_direction {
            TextDirection::LeftToRight => LEFT_TO_RIGHT_OVERRIDE,
            TextDirection::RightToLeft => RIGHT_TO_LEFT_OVERRIDE,
        };
        let text = text.replace(starts_or_ends_run, WORD_JOINER);
        DirectedText {
            characters: SharedString::from(format!("{override_start}{text}{OVERRIDE_END}")),
            start: override_start.len_utf8(),
        }
    }
}

fn runs_by_itself(text: &str, text_direction: TextDirection) -> bool {
    let runs_left_to_right = |character: char| character < FIRST_HEBREW_CHARACTER;
    if text_direction == TextDirection::LeftToRight && text.chars().all(runs_left_to_right) {
        return true;
    }
    let runs_so = |level: &Level| match text_direction {
        TextDirection::LeftToRight => level.is_ltr(),
        TextDirection::RightToLeft => level.is_rtl(),
    };
    BidiInfo::new(text, None).levels.iter().all(runs_so)
}

fn starts_or_ends_run(character: char) -> bool {
    matches!(character, '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}')
}

#[cfg(test)]
mod tests;
