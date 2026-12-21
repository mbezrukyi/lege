use content::CharacterCount;

use super::{LineAlignment, LineFrame, position_words};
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

fn line(words: &[&[&str]], is_last_in_block: bool) -> BrokenLine {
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
                        characters_in_chapter: Some(CharacterCount(0)..CharacterCount(0)),
                        picture: None,
                    })
                    .collect(),
                start: CharacterCount(0),
                is_after_space: true,
            })
            .collect(),
        is_last_in_block,
    }
}

fn positioned(line: BrokenLine, alignment: LineAlignment) -> String {
    positioned_in_block(line, alignment, Direction::LeftToRight)
}

fn positioned_in_block(line: BrokenLine, alignment: LineAlignment, direction: Direction) -> String {
    let words: Vec<String> = position_words(line, FRAME, alignment, SPACE_WIDTH, direction)
        .words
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
fn justified_line_fills_frame_with_equal_gaps() {
    assert_eq!(
        positioned(
            line(&[&["aaaa"], &["bbbb"], &["cccc"]], INNER_LINE),
            LineAlignment::Justified
        ),
        "aaaa@100..120 bbbb@190..210 cccc@280..300"
    );
}

#[test]
fn word_pieces_stay_together_in_justified_line() {
    assert_eq!(
        positioned(
            line(&[&["aa", "bb"], &["cccc"]], INNER_LINE),
            LineAlignment::Justified
        ),
        "aa@100..110 bb@110..120 cccc@280..300"
    );
}

#[test]
fn last_line_in_justified_block_keeps_spaces() {
    assert_eq!(
        positioned(
            line(&[&["aaaa"], &["bbbb"]], LAST_LINE),
            LineAlignment::Justified
        ),
        "aaaa@100..120 bbbb@125..145"
    );
}

#[test]
fn justified_line_with_one_word_starts_at_left() {
    assert_eq!(
        positioned(line(&[&["aaaa"]], INNER_LINE), LineAlignment::Justified),
        "aaaa@100..120"
    );
}

#[test]
fn line_wider_than_frame_keeps_spaces() {
    let wide_word = "a".repeat(50);
    assert_eq!(
        positioned(
            line(&[&[wide_word.as_str()], &["b"]], INNER_LINE),
            LineAlignment::Justified
        ),
        format!("{wide_word}@100..350 b@355..360")
    );
}

#[test]
fn centred_line_has_same_space_on_both_sides() {
    assert_eq!(
        positioned(
            line(&[&["aaaa"], &["bbbb"]], INNER_LINE),
            LineAlignment::Centred
        ),
        "aaaa@177.5..197.5 bbbb@202.5..222.5"
    );
}

#[test]
fn line_aligned_to_end_stops_at_right_edge() {
    assert_eq!(
        positioned(
            line(&[&["aaaa"], &["bbbb"]], INNER_LINE),
            LineAlignment::End
        ),
        "aaaa@255..275 bbbb@280..300"
    );
}

#[test]
fn line_aligned_to_start_keeps_spaces() {
    assert_eq!(
        positioned(
            line(&[&["aaaa"], &["bbbb"]], INNER_LINE),
            LineAlignment::Start
        ),
        "aaaa@100..120 bbbb@125..145"
    );
}

#[test]
fn line_from_right_to_left_starts_at_right_edge() {
    assert_eq!(
        positioned_in_block(
            line(&[&[HEBREW_WORD], &[ARABIC_WORD], &["abc"]], LAST_LINE),
            LineAlignment::Justified,
            Direction::RightToLeft
        ),
        format!("abc@235..250 {ARABIC_WORD}@255..275 {HEBREW_WORD}@280..300")
    );
}

#[test]
fn justified_line_from_right_to_left_fills_frame() {
    assert_eq!(
        positioned_in_block(
            line(&[&[HEBREW_WORD], &[ARABIC_WORD]], INNER_LINE),
            LineAlignment::Justified,
            Direction::RightToLeft
        ),
        format!("{ARABIC_WORD}@100..120 {HEBREW_WORD}@280..300")
    );
}

#[test]
fn word_pieces_from_right_to_left_run_from_right() {
    assert_eq!(
        positioned_in_block(
            line(&[&[HEBREW_WORD, ARABIC_WORD]], LAST_LINE),
            LineAlignment::Start,
            Direction::RightToLeft
        ),
        format!("{ARABIC_WORD}@260..280 {HEBREW_WORD}@280..300")
    );
}

#[test]
fn left_and_right_alignment_keep_their_side_in_either_direction() {
    for direction in [Direction::LeftToRight, Direction::RightToLeft] {
        assert_eq!(
            positioned_in_block(
                line(&[&["aaaa"], &["bbbb"]], INNER_LINE),
                LineAlignment::Left,
                direction
            ),
            "aaaa@100..120 bbbb@125..145"
        );
        assert_eq!(
            positioned_in_block(
                line(&[&["aaaa"], &["bbbb"]], INNER_LINE),
                LineAlignment::Right,
                direction
            ),
            "aaaa@255..275 bbbb@280..300"
        );
    }
}

#[test]
fn line_from_right_to_left_aligned_to_end_stops_at_left_edge() {
    assert_eq!(
        positioned_in_block(
            line(&[&[HEBREW_WORD], &[ARABIC_WORD]], INNER_LINE),
            LineAlignment::End,
            Direction::RightToLeft
        ),
        format!("{ARABIC_WORD}@100..120 {HEBREW_WORD}@125..145")
    );
}
