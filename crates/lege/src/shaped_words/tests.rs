use std::cell::Cell;
use std::sync::Arc;

use gpui::{LineLayout, SharedString};
use layout::{Pixels, TextStyle};

use super::{LARGEST_SIZE_IN_BYTES, ShapedWords, size_in_bytes_of};
use crate::fonts::{Fonts, FontsOfThePage};

const TEXT_SIZE: Pixels = Pixels(18.0);
const LARGER_TEXT_SIZE: Pixels = Pixels(19.0);

struct CountedShaping {
    count: Cell<usize>,
}

impl CountedShaping {
    fn new() -> CountedShaping {
        CountedShaping {
            count: Cell::new(0),
        }
    }

    fn shape(&self, shaped_words: &mut ShapedWords, word: &str, style: TextStyle, fonts: &Fonts) {
        shaped_words.shaped(word, style, fonts, || {
            self.count.set(self.count.get() + 1);
            Arc::new(LineLayout::default())
        });
    }
}

fn fonts_with_reading(reading: &'static str) -> Fonts {
    Fonts {
        of_the_page: FontsOfThePage {
            reading: SharedString::new(reading),
            code: SharedString::new("JetBrains Mono"),
        },
        interface: SharedString::new("Inter"),
    }
}

#[test]
fn a_word_is_shaped_once() {
    let mut shaped_words = ShapedWords::default();
    let shaping = CountedShaping::new();
    let fonts = fonts_with_reading("Literata");
    let style = TextStyle::reading(TEXT_SIZE);
    shaping.shape(&mut shaped_words, "word", style, &fonts);
    shaping.shape(&mut shaped_words, "word", style, &fonts);
    assert_eq!(shaping.count.get(), 1);
    shaping.shape(&mut shaped_words, "other", style, &fonts);
    assert_eq!(shaping.count.get(), 2);
}

#[test]
fn a_word_is_shaped_again_for_another_text_size() {
    let mut shaped_words = ShapedWords::default();
    let shaping = CountedShaping::new();
    let fonts = fonts_with_reading("Literata");
    shaping.shape(
        &mut shaped_words,
        "word",
        TextStyle::reading(TEXT_SIZE),
        &fonts,
    );
    shaping.shape(
        &mut shaped_words,
        "word",
        TextStyle::reading(LARGER_TEXT_SIZE),
        &fonts,
    );
    assert_eq!(shaping.count.get(), 2);
}

#[test]
fn a_word_is_shaped_again_for_bold_and_for_italic() {
    let mut shaped_words = ShapedWords::default();
    let shaping = CountedShaping::new();
    let fonts = fonts_with_reading("Literata");
    let plain = TextStyle::reading(TEXT_SIZE);
    let bold = TextStyle {
        is_bold: true,
        ..plain
    };
    let italic = TextStyle {
        is_italic: true,
        ..plain
    };
    for style in [plain, bold, italic] {
        shaping.shape(&mut shaped_words, "word", style, &fonts);
    }
    assert_eq!(shaping.count.get(), 3);
}

#[test]
fn a_word_is_shaped_again_for_another_font() {
    let mut shaped_words = ShapedWords::default();
    let shaping = CountedShaping::new();
    let style = TextStyle::reading(TEXT_SIZE);
    shaping.shape(
        &mut shaped_words,
        "word",
        style,
        &fonts_with_reading("Literata"),
    );
    shaping.shape(
        &mut shaped_words,
        "word",
        style,
        &fonts_with_reading("Inter"),
    );
    assert_eq!(shaping.count.get(), 2);
    shaping.shape(
        &mut shaped_words,
        "word",
        style,
        &fonts_with_reading("Literata"),
    );
    assert_eq!(shaping.count.get(), 2);
}

#[test]
fn the_table_never_grows_past_its_largest_size() {
    let mut shaped_words = ShapedWords::default();
    let shaping = CountedShaping::new();
    let fonts = fonts_with_reading("Literata");
    let style = TextStyle::reading(TEXT_SIZE);
    let size_of_one_word = size_in_bytes_of("word 0000000", &LineLayout::default());
    let words_that_fill_the_table_twice = 2 * LARGEST_SIZE_IN_BYTES / size_of_one_word;
    for number in 0..words_that_fill_the_table_twice {
        shaping.shape(
            &mut shaped_words,
            &format!("word {number:07}"),
            style,
            &fonts,
        );
        assert!(shaped_words.size_in_bytes <= LARGEST_SIZE_IN_BYTES);
    }
    assert!(shaped_words.size_in_bytes > 0);
}
