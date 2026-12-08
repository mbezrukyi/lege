use content::{CharacterCount, Span};

use super::{break_into_lines, words_of};
use crate::{FixedWidthMeasurer, Pixels};

const SIZE: Pixels = Pixels(10.0);
const SPACE_WIDTH: Pixels = Pixels(5.0);

fn plain(text: &str) -> Span {
    Span {
        text: text.to_string(),
        is_italic: false,
        is_bold: false,
    }
}

fn italic(text: &str) -> Span {
    Span {
        is_italic: true,
        ..plain(text)
    }
}

fn lines_of(spans: &[Span], column_width: Pixels, indent: Pixels) -> Vec<String> {
    let words = words_of(spans, SIZE, CharacterCount(0), &FixedWidthMeasurer);
    break_into_lines(words, column_width, indent, SPACE_WIDTH)
        .into_iter()
        .map(|line| {
            let pieces: Vec<String> = line
                .pieces
                .iter()
                .map(|(left, piece)| format!("{}@{}", piece.text, left.0))
                .collect();
            format!("{}: {}", line.start.0, pieces.join(" "))
        })
        .collect()
}

#[test]
fn a_word_that_does_not_fit_starts_the_next_line() {
    insta::assert_debug_snapshot!(lines_of(
        &[plain("one two three four five")],
        Pixels(60.0),
        Pixels::ZERO
    ));
}

#[test]
fn the_first_line_starts_after_the_indent() {
    insta::assert_debug_snapshot!(lines_of(
        &[plain("one two three")],
        Pixels(60.0),
        Pixels(10.0)
    ));
}

#[test]
fn spans_with_no_space_between_them_stay_one_word() {
    insta::assert_debug_snapshot!(lines_of(
        &[plain("an un"), italic("break"), plain("able word")],
        Pixels(70.0),
        Pixels::ZERO
    ));
}

#[test]
fn a_word_wider_than_the_column_gets_a_line_of_its_own() {
    insta::assert_debug_snapshot!(lines_of(
        &[plain("a extraordinarily b")],
        Pixels(40.0),
        Pixels::ZERO
    ));
}
