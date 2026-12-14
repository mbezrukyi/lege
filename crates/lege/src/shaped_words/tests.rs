use std::cell::Cell;
use std::sync::Arc;

use content::CharacterCount;
use gpui::{LineLayout, SharedString};
use layout::{Line, Page, Pixels, TextStyle, Word};

use super::{LARGEST_SIZE_IN_BYTES, ShapedWords, size_in_bytes_of};
use crate::fonts::Fonts;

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

    fn shape(&self, shaped_words: &mut ShapedWords, word: &str, size: Pixels) {
        shaped_words.shaped(word, TextStyle::reading(size), || {
            self.count.set(self.count.get() + 1);
            Arc::new(LineLayout::default())
        });
    }
}

fn fonts_with_reading(reading: &'static str) -> Fonts {
    Fonts {
        reading: SharedString::new(reading),
        code: SharedString::new("JetBrains Mono"),
        interface: SharedString::new("Inter"),
    }
}

fn page_of_one_word(size: Pixels) -> Page {
    Page {
        lines: vec![Line {
            words: vec![Word {
                left: Pixels::ZERO,
                width: Pixels::ZERO,
                text: "word".to_string(),
                style: TextStyle::reading(size),
                characters_of_the_chapter: None,
            }],
            top: Pixels::ZERO,
            height: Pixels::ZERO,
            start: CharacterCount::default(),
            starts_a_block: false,
            height_of_a_mark: Pixels::ZERO,
        }],
        ..Page::default()
    }
}

#[test]
fn a_word_is_shaped_once_for_each_look() {
    let mut shaped_words = ShapedWords::default();
    let shaping = CountedShaping::new();
    shaping.shape(&mut shaped_words, "word", TEXT_SIZE);
    shaping.shape(&mut shaped_words, "word", TEXT_SIZE);
    assert_eq!(shaping.count.get(), 1);
    shaping.shape(&mut shaped_words, "word", LARGER_TEXT_SIZE);
    shaping.shape(&mut shaped_words, "other", TEXT_SIZE);
    assert_eq!(shaping.count.get(), 3);
}

#[test]
fn a_page_of_the_same_fonts_and_text_size_keeps_the_words() {
    let mut shaped_words = ShapedWords::default();
    let shaping = CountedShaping::new();
    let fonts = fonts_with_reading("Literata");
    let page = page_of_one_word(TEXT_SIZE);
    shaped_words.forget_words_of_other_fonts_or_another_text_size(&fonts, &page);
    shaping.shape(&mut shaped_words, "word", TEXT_SIZE);
    shaped_words.forget_words_of_other_fonts_or_another_text_size(&fonts, &page);
    shaping.shape(&mut shaped_words, "word", TEXT_SIZE);
    assert_eq!(shaping.count.get(), 1);
}

#[test]
fn other_fonts_empty_the_table() {
    let mut shaped_words = ShapedWords::default();
    let shaping = CountedShaping::new();
    let page = page_of_one_word(TEXT_SIZE);
    shaped_words
        .forget_words_of_other_fonts_or_another_text_size(&fonts_with_reading("Literata"), &page);
    shaping.shape(&mut shaped_words, "word", TEXT_SIZE);
    shaped_words
        .forget_words_of_other_fonts_or_another_text_size(&fonts_with_reading("Inter"), &page);
    assert_eq!(shaped_words.size_in_bytes, 0);
    shaping.shape(&mut shaped_words, "word", TEXT_SIZE);
    assert_eq!(shaping.count.get(), 2);
}

#[test]
fn another_text_size_empties_the_table() {
    let mut shaped_words = ShapedWords::default();
    let shaping = CountedShaping::new();
    let fonts = fonts_with_reading("Literata");
    shaped_words
        .forget_words_of_other_fonts_or_another_text_size(&fonts, &page_of_one_word(TEXT_SIZE));
    shaping.shape(&mut shaped_words, "word", TEXT_SIZE);
    shaped_words.forget_words_of_other_fonts_or_another_text_size(
        &fonts,
        &page_of_one_word(LARGER_TEXT_SIZE),
    );
    assert_eq!(shaped_words.size_in_bytes, 0);
    assert!(shaped_words.words_of_each_look.is_empty());
}

#[test]
fn a_page_with_no_words_keeps_the_table() {
    let mut shaped_words = ShapedWords::default();
    let shaping = CountedShaping::new();
    let fonts = fonts_with_reading("Literata");
    shaped_words
        .forget_words_of_other_fonts_or_another_text_size(&fonts, &page_of_one_word(TEXT_SIZE));
    shaping.shape(&mut shaped_words, "word", TEXT_SIZE);
    shaped_words.forget_words_of_other_fonts_or_another_text_size(&fonts, &Page::default());
    shaping.shape(&mut shaped_words, "word", TEXT_SIZE);
    assert_eq!(shaping.count.get(), 1);
}

#[test]
fn the_table_never_grows_past_its_largest_size() {
    let mut shaped_words = ShapedWords::default();
    let shaping = CountedShaping::new();
    let size_of_one_word = size_in_bytes_of("word 0000000", &LineLayout::default());
    let words_that_fill_the_table_twice = 2 * LARGEST_SIZE_IN_BYTES / size_of_one_word;
    for number in 0..words_that_fill_the_table_twice {
        shaping.shape(&mut shaped_words, &format!("word {number:07}"), TEXT_SIZE);
        assert!(shaped_words.size_in_bytes <= LARGEST_SIZE_IN_BYTES);
    }
    assert!(shaped_words.size_in_bytes > 0);
}
