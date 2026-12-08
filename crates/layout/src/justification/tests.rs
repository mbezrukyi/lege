use content::CharacterCount;

use super::{LineAlignment, LineFrame, place_words};
use crate::line_breaking::{BrokenLine, MeasuredPiece, UnbrokenWord};
use crate::{Pixels, TextStyle};

const SPACE_WIDTH: Pixels = Pixels(5.0);
const CHARACTER_WIDTH: f32 = 5.0;
const FRAME: LineFrame = LineFrame {
    left: Pixels(100.0),
    width: Pixels(200.0),
};
const STYLE: TextStyle = TextStyle {
    size: Pixels(10.0),
    is_italic: false,
    is_bold: false,
};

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
                        width: Pixels(text.len() as f32 * CHARACTER_WIDTH),
                    })
                    .collect(),
                start: CharacterCount(0),
            })
            .collect(),
        is_last_of_block,
    }
}

fn placed(line: BrokenLine, alignment: LineAlignment) -> String {
    let words: Vec<String> = place_words(line, FRAME, alignment, SPACE_WIDTH)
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
