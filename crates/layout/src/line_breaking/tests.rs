use content::{CharacterCount, LanguageTag, Span};

use super::{LineBreaker, LineWidths};
use crate::hyphenation::Hyphenator;
use crate::{FixedWidthMeasurer, Pixels, TextStyle};

const SIZE: Pixels = Pixels(10.0);
const SPACE_WIDTH: Pixels = Pixels(5.0);

fn plain(text: &str) -> Span {
    Span {
        text: text.to_string(),
        is_italic: false,
        is_bold: false,
        link: None,
    }
}

fn italic(text: &str) -> Span {
    Span {
        is_italic: true,
        ..plain(text)
    }
}

fn english() -> Hyphenator {
    Hyphenator::for_language(Some(&LanguageTag("en".to_string())))
}

fn no_language() -> Hyphenator {
    Hyphenator::for_language(None)
}

fn lines_of(spans: &[Span], widths: LineWidths, hyphenator: Hyphenator) -> Vec<String> {
    let line_breaker = LineBreaker {
        measurer: &FixedWidthMeasurer,
        hyphenator,
    };
    let words = line_breaker.words_of(spans, TextStyle::reading(SIZE), CharacterCount(0));
    line_breaker
        .break_into_lines(words, widths, SPACE_WIDTH)
        .into_iter()
        .map(|line| {
            let words: Vec<String> = line
                .words
                .iter()
                .map(|word| {
                    let pieces: Vec<String> = word
                        .pieces
                        .iter()
                        .map(|piece| match piece.style.is_italic {
                            true => format!("_{}_", piece.text),
                            false => piece.text.clone(),
                        })
                        .collect();
                    format!("{}@{}", pieces.join(""), word.start.0)
                })
                .collect();
            let end = if line.is_last_of_block { " <end>" } else { "" };
            format!("{}{end}", words.join(" "))
        })
        .collect()
}

fn every_line(width: f32) -> LineWidths {
    LineWidths {
        first: Pixels(width),
        rest: Pixels(width),
    }
}

#[test]
fn a_word_that_does_not_fit_starts_the_next_line() {
    insta::assert_debug_snapshot!(lines_of(
        &[plain("one two three four five")],
        every_line(60.0),
        no_language()
    ));
}

#[test]
fn the_first_line_has_its_own_width() {
    insta::assert_debug_snapshot!(lines_of(
        &[plain("one two three four five")],
        LineWidths {
            first: Pixels(30.0),
            rest: Pixels(60.0),
        },
        no_language()
    ));
}

#[test]
fn spans_with_no_space_between_them_stay_one_word() {
    insta::assert_debug_snapshot!(lines_of(
        &[plain("an un"), italic("break"), plain("able word")],
        every_line(70.0),
        no_language()
    ));
}

#[test]
fn a_word_wider_than_the_column_gets_a_line_of_its_own() {
    insta::assert_debug_snapshot!(lines_of(
        &[plain("a extraordinarily b")],
        every_line(40.0),
        no_language()
    ));
}

#[test]
fn a_word_at_the_end_of_a_line_is_hyphenated_as_far_as_it_fits() {
    insta::assert_debug_snapshot!(lines_of(
        &[plain("the captain sailed extraordinarily far")],
        every_line(80.0),
        english()
    ));
}

#[test]
fn a_word_wider_than_the_column_is_hyphenated_over_several_lines() {
    insta::assert_debug_snapshot!(lines_of(
        &[plain("a extraordinarily b")],
        every_line(40.0),
        english()
    ));
}

#[test]
fn a_hyphenated_word_keeps_the_styles_of_its_pieces() {
    insta::assert_debug_snapshot!(lines_of(
        &[plain("so extra"), italic("ordinarily"), plain(" far")],
        every_line(50.0),
        english()
    ));
}

#[test]
fn a_compound_breaks_after_its_own_hyphen_and_gets_no_second_one() {
    insta::assert_debug_snapshot!(lines_of(
        &[plain("the old sea-dog")],
        every_line(60.0),
        no_language()
    ));
}
