use content::CharacterCount;

use super::{LineAlignment, LineFrame, place_words};
use crate::direction::Direction;
use crate::line_breaking::{BrokenLine, MeasuredPiece, UnbrokenWord};
use crate::{Pixels, TextStyle};

const SPACE_WIDTH: Pixels = Pixels(5.0);
const CHARACTER_WIDTH: f32 = 5.0;
const FRAME: LineFrame = LineFrame {
    left: Pixels(100.0),
    width: Pixels(200.0),
};
const STYLE: TextStyle = TextStyle::reading(Pixels(10.0));
const HEBREW_WORD: &str = "\u{5e9}\u{5dc}\u{5d5}\u{5dd}";
const ARABIC_WORD: &str = "\u{633}\u{644}\u{627}\u{645}";

fn line(words: &[&[&str]], is_last_of_block: bool) -> BrokenLine {
    BrokenLine {
        words: words
            .iter()
            .map(|pieces| UnbrokenWord {
                pieces: pieces
                    .iter()
                    .map(|text| MeasuredPiece {
                        text: text.to_string(),
                        style: STYLE,
                        width: Pixels(text.chars().count() as f32 * CHARACTER_WIDTH),
                        characters_of_the_chapter: CharacterCount(0)..CharacterCount(0),
                    })
                    .collect(),
                start: CharacterCount(0),
            })
            .collect(),
        is_last_of_block,
    }
}

fn placed(line: BrokenLine, alignment: LineAlignment) -> String {
    placed_in_a_block(line, alignment, Direction::LeftToRight)
}

fn placed_in_a_block(line: BrokenLine, alignment: LineAlignment, direction: Direction) -> String {
    let words: Vec<String> = place_words(line, FRAME, alignment, SPACE_WIDTH, direction)
        .iter()
        .map(|word| {
            format!(
                "{}@{}..{}",
                word.text,
                word.left.0,
                (word.left + word.width).0
            )
        })
        .collect();
    words.join(" ")
}

const INNER_LINE: bool = false;
const LAST_LINE: bool = true;

#[test]
fn a_justified_line_fills_the_frame_with_equal_gaps() {
    assert_eq!(
        placed(
            line(&[&["aaaa"], &["bbbb"], &["cccc"]], INNER_LINE),
            LineAlignment::Justified
        ),
        "aaaa@100..120 bbbb@190..210 cccc@280..300"
    );
}

#[test]
fn the_pieces_of_one_word_stay_together_in_a_justified_line() {
    assert_eq!(
        placed(
            line(&[&["aa", "bb"], &["cccc"]], INNER_LINE),
            LineAlignment::Justified
        ),
        "aa@100..110 bb@110..120 cccc@280..300"
    );
}

#[test]
fn the_last_line_of_a_justified_block_keeps_its_spaces() {
    assert_eq!(
        placed(
            line(&[&["aaaa"], &["bbbb"]], LAST_LINE),
            LineAlignment::Justified
        ),
        "aaaa@100..120 bbbb@125..145"
    );
}

#[test]
fn a_justified_line_of_one_word_starts_at_the_left() {
    assert_eq!(
        placed(line(&[&["aaaa"]], INNER_LINE), LineAlignment::Justified),
        "aaaa@100..120"
    );
}

#[test]
fn a_line_wider_than_the_frame_keeps_its_spaces() {
    let wide_word = "a".repeat(50);
    assert_eq!(
        placed(
            line(&[&[wide_word.as_str()], &["b"]], INNER_LINE),
            LineAlignment::Justified
        ),
        format!("{wide_word}@100..350 b@355..360")
    );
}

#[test]
fn a_centred_line_has_the_same_space_on_both_sides() {
    assert_eq!(
        placed(
            line(&[&["aaaa"], &["bbbb"]], INNER_LINE),
            LineAlignment::Centred
        ),
        "aaaa@177.5..197.5 bbbb@202.5..222.5"
    );
}

#[test]
fn a_line_aligned_to_the_end_stops_at_the_right_edge() {
    assert_eq!(
        placed(
            line(&[&["aaaa"], &["bbbb"]], INNER_LINE),
            LineAlignment::End
        ),
        "aaaa@255..275 bbbb@280..300"
    );
}

#[test]
fn a_line_aligned_to_the_start_keeps_its_spaces() {
    assert_eq!(
        placed(
            line(&[&["aaaa"], &["bbbb"]], INNER_LINE),
            LineAlignment::Start
        ),
        "aaaa@100..120 bbbb@125..145"
    );
}

#[test]
fn a_line_from_right_to_left_starts_at_the_right_of_the_frame() {
    assert_eq!(
        placed_in_a_block(
            line(&[&[HEBREW_WORD], &[ARABIC_WORD], &["abc"]], LAST_LINE),
            LineAlignment::Justified,
            Direction::RightToLeft
        ),
        format!("abc@235..250 {ARABIC_WORD}@255..275 {HEBREW_WORD}@280..300")
    );
}

#[test]
fn a_justified_line_from_right_to_left_fills_the_frame() {
    assert_eq!(
        placed_in_a_block(
            line(&[&[HEBREW_WORD], &[ARABIC_WORD]], INNER_LINE),
            LineAlignment::Justified,
            Direction::RightToLeft
        ),
        format!("{ARABIC_WORD}@100..120 {HEBREW_WORD}@280..300")
    );
}

#[test]
fn the_pieces_of_a_word_from_right_to_left_run_from_the_right() {
    assert_eq!(
        placed_in_a_block(
            line(&[&[HEBREW_WORD, ARABIC_WORD]], LAST_LINE),
            LineAlignment::Start,
            Direction::RightToLeft
        ),
        format!("{ARABIC_WORD}@260..280 {HEBREW_WORD}@280..300")
    );
}
