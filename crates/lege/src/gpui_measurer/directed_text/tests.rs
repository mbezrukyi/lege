use layout::TextDirection;
use unicode_bidi::BidiInfo;

use super::DirectedText;

const EACH_DIRECTION: [TextDirection; 2] = [TextDirection::LeftToRight, TextDirection::RightToLeft];

fn directed(text: &str, text_direction: TextDirection) -> String {
    DirectedText::of(text, text_direction)
        .characters
        .to_string()
}

fn shows(character: char) -> bool {
    character.is_alphabetic() || matches!(character, '(' | ')')
}

#[test]
fn text_that_runs_asked_way_by_itself_stays_unchanged() {
    for text in ["harbour", "1633", ",", "", " "] {
        assert_eq!(directed(text, TextDirection::LeftToRight), text);
    }
    for text in ["נמל", "נמל,", ""] {
        assert_eq!(directed(text, TextDirection::RightToLeft), text);
    }
}

#[test]
fn text_that_runs_other_way_by_itself_stands_in_override() {
    for text in ["harbour", "1633", ","] {
        assert_eq!(
            directed(text, TextDirection::RightToLeft),
            format!("\u{202e}{text}\u{202c}")
        );
    }
    assert_eq!(
        directed("נמל", TextDirection::LeftToRight),
        "\u{202d}נמל\u{202c}"
    );
}

#[test]
fn every_shown_character_runs_asked_way_whatever_control_characters_text_holds() {
    let texts = [
        "(\u{202c}(",
        "\u{202e}harbour",
        "\u{202b}(\u{202c}\u{202c})",
        "נמל\u{202c}harbour",
        "\u{2067}נמל\u{2069}(",
        "\u{2068}harbour",
        "\u{200f}(\u{200e})",
    ];
    for text in texts {
        for text_direction in EACH_DIRECTION {
            let directed = DirectedText::of(text, text_direction);
            let levels = BidiInfo::new(&directed.characters, None).levels;
            for (byte, character) in text.char_indices().filter(|(_, shown)| shows(*shown)) {
                assert_eq!(
                    levels[directed.start + byte].is_rtl(),
                    text_direction == TextDirection::RightToLeft,
                    "{character} in {text:?} {text_direction:?}"
                );
            }
        }
    }
}
