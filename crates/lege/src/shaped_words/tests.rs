use std::cell::Cell;
use std::sync::Arc;

use gpui::{LineLayout, SharedString};
use laid_out_book::FontFamilies;
use layout::{FontWeight, Pixels, TextStyle};
use session::config::Settings;

use super::{LARGEST_SIZE, ShapedWords, entry_size_of};
use crate::bytes::Bytes;
use crate::fonts::Fonts;
use crate::gpui_measurer::worker_text_system;
use crate::page_fonts::PageFonts;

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
    let families = FontFamilies {
        picked_reading: Some(reading.to_string()),
        ..Settings::default().font_families()
    };
    Fonts {
        page: Arc::new(PageFonts::new(worker_text_system(), families, None)),
        interface: SharedString::new("Inter"),
    }
}

#[test]
fn word_is_shaped_once() {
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
fn word_is_shaped_again_for_another_text_size() {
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
fn word_is_shaped_again_for_bold_and_for_italic() {
    let mut shaped_words = ShapedWords::default();
    let shaping = CountedShaping::new();
    let fonts = fonts_with_reading("Literata");
    let plain = TextStyle::reading(TEXT_SIZE);
    let bold = TextStyle {
        weight: FontWeight::BOLD,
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
fn word_is_shaped_again_for_another_font() {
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
fn shaped_words_never_grow_past_largest_size() {
    let mut shaped_words = ShapedWords::default();
    let shaping = CountedShaping::new();
    let fonts = fonts_with_reading("Literata");
    let style = TextStyle::reading(TEXT_SIZE);
    let word_size = entry_size_of("word 0000000", &LineLayout::default());
    let words_filling_twice = 2 * LARGEST_SIZE.0 / word_size.0;
    for number in 0..words_filling_twice {
        shaping.shape(
            &mut shaped_words,
            &format!("word {number:07}"),
            style,
            &fonts,
        );
        assert!(shaped_words.size <= LARGEST_SIZE);
    }
    assert!(shaped_words.size > Bytes(0));
}
