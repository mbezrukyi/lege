use content::{CharacterCount, LineHeight};

use super::{LineAlignment, LineFrame, position_words};
use crate::embedding_levels::levels_in;
use crate::hebrew_letters::{from_capitals, to_capitals};
use crate::line_breaking::{BrokenLine, MeasuredPiece, UnbrokenWord};
use crate::{Pixels, TextDirection, TextStyle};

const SPACE_WIDTH: Pixels = Pixels(5.0);
const CHARACTER_WIDTH: f32 = 5.0;
const FRAME: LineFrame = LineFrame {
    left: Pixels(100.0),
    width: Pixels(200.0),
};
const STYLE: TextStyle = TextStyle::reading(Pixels(10.0));
const LEFT_TO_RIGHT: TextDirection = TextDirection::LeftToRight;
const RIGHT_TO_LEFT: TextDirection = TextDirection::RightToLeft;

struct TestLine<'a> {
    words: &'a [&'a [&'a str]],
    is_last_in_block: bool,
}

fn line<'a>(words: &'a [&'a [&'a str]], is_last_in_block: bool) -> TestLine<'a> {
    TestLine {
        words,
        is_last_in_block,
    }
}

impl TestLine<'_> {
    fn broken(&self, text_direction: TextDirection) -> BrokenLine {
        let words: Vec<String> = self.words.iter().map(|pieces| pieces.concat()).collect();
        let mut levels = levels_in(&from_capitals(&words.join(" ")), text_direction).into_iter();
        let mut words = Vec::new();
        for pieces in self.words {
            let space_before = match words.is_empty() {
                true => None,
                false => levels.next(),
            };
            let pieces = pieces
                .iter()
                .map(|piece| {
                    let text = from_capitals(piece);
                    let level = levels.by_ref().take(text.len()).last().unwrap();
                    MeasuredPiece {
                        line_height: LineHeight::Normal,
                        width: Pixels(text.chars().count() as f32 * CHARACTER_WIDTH),
                        text,
                        style: STYLE,
                        level,
                        characters_in_chapter: None,
                        picture: None,
                        decorated_run: None,
                        run_edge: None,
                    }
                })
                .collect();
            words.push(UnbrokenWord {
                pieces,
                start: CharacterCount(0),
                space_before,
            });
        }
        BrokenLine {
            words,
            is_last_in_block: self.is_last_in_block,
        }
    }
}

fn positioned(line: TestLine, alignment: LineAlignment) -> String {
    positioned_in_block(line, alignment, LEFT_TO_RIGHT)
}

fn positioned_in_block(
    line: TestLine,
    alignment: LineAlignment,
    text_direction: TextDirection,
) -> String {
    let line = line.broken(text_direction);
    let words: Vec<String> = position_words(
        line.as_words(),
        FRAME,
        alignment,
        SPACE_WIDTH,
        text_direction,
    )
    .words
    .iter()
    .map(|word| {
        format!(
            "{}@{}..{}",
            to_capitals(&word.text),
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
            line(&[&["ABCD"], &["EFGH"], &["abc"]], LAST_LINE),
            LineAlignment::Justified,
            RIGHT_TO_LEFT
        ),
        "abc@235..250 EFGH@255..275 ABCD@280..300"
    );
}

#[test]
fn justified_line_from_right_to_left_fills_frame() {
    assert_eq!(
        positioned_in_block(
            line(&[&["ABCD"], &["EFGH"]], INNER_LINE),
            LineAlignment::Justified,
            RIGHT_TO_LEFT
        ),
        "EFGH@100..120 ABCD@280..300"
    );
}

#[test]
fn line_from_right_to_left_that_is_wider_than_frame_runs_out_at_left() {
    let wide_word = "a".repeat(50);
    for alignment in [
        LineAlignment::Justified,
        LineAlignment::End,
        LineAlignment::Left,
        LineAlignment::Centred,
    ] {
        assert_eq!(
            positioned_in_block(
                line(&[&[wide_word.as_str()]], INNER_LINE),
                alignment,
                RIGHT_TO_LEFT
            ),
            format!("{wide_word}@50..300")
        );
    }
}

#[test]
fn word_pieces_from_right_to_left_run_from_right() {
    assert_eq!(
        positioned_in_block(
            line(&[&["ABCD", "EFGH"]], LAST_LINE),
            LineAlignment::Start,
            RIGHT_TO_LEFT
        ),
        "EFGH@260..280 ABCD@280..300"
    );
}

#[test]
fn word_part_with_other_direction_stands_on_its_own_side() {
    let words: &[&[&str]] = &[&["see"], &["ABCD", ","], &["there"]];
    assert_eq!(
        positioned(line(words, LAST_LINE), LineAlignment::Start),
        "see@100..115 ABCD@120..140 ,@140..145 there@150..175"
    );
    let words: &[&[&str]] = &[&["ABCD"], &["see", ","], &["EF"]];
    assert_eq!(
        positioned_in_block(line(words, LAST_LINE), LineAlignment::Start, RIGHT_TO_LEFT),
        "EF@240..250 ,@255..260 see@260..275 ABCD@280..300"
    );
}

#[test]
fn words_against_block_direction_stand_in_their_own_order() {
    let words: &[&[&str]] = &[&["one"], &["ABCD"], &["EF"], &["two"]];
    assert_eq!(
        positioned(line(words, LAST_LINE), LineAlignment::Start),
        "one@100..115 EF@120..130 ABCD@135..155 two@160..175"
    );
    let words: &[&[&str]] = &[&["ABCD"], &["new"], &["york"], &["EF"]];
    assert_eq!(
        positioned_in_block(line(words, LAST_LINE), LineAlignment::Start, RIGHT_TO_LEFT),
        "EF@220..230 new@235..250 york@255..275 ABCD@280..300"
    );
}

#[test]
fn left_and_right_alignment_keep_their_side_in_either_direction() {
    for text_direction in [LEFT_TO_RIGHT, RIGHT_TO_LEFT] {
        assert_eq!(
            positioned_in_block(
                line(&[&["aaaa"], &["bbbb"]], INNER_LINE),
                LineAlignment::Left,
                text_direction
            ),
            "aaaa@100..120 bbbb@125..145"
        );
        assert_eq!(
            positioned_in_block(
                line(&[&["aaaa"], &["bbbb"]], INNER_LINE),
                LineAlignment::Right,
                text_direction
            ),
            "aaaa@255..275 bbbb@280..300"
        );
    }
}

#[test]
fn line_from_right_to_left_aligned_to_end_stops_at_left_edge() {
    assert_eq!(
        positioned_in_block(
            line(&[&["ABCD"], &["EFGH"]], INNER_LINE),
            LineAlignment::End,
            RIGHT_TO_LEFT
        ),
        "EFGH@100..120 ABCD@125..145"
    );
}
