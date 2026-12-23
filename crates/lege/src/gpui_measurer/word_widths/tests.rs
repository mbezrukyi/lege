use std::cell::Cell;

use gpui::SharedString;
use layout::{Pixels, TextStyle};

use super::{LARGEST_SIZE, WordWidths, size_of};
use crate::bytes::Bytes;
use crate::fonts::FontFamilies;
use crate::gpui_measurer::{WordLook, worker_text_system};
use crate::page_fonts::PageFonts;

const TEXT_SIZE: Pixels = Pixels(18.0);
const LARGER_TEXT_SIZE: Pixels = Pixels(19.0);
const MEASURED_WIDTH: Pixels = Pixels(40.0);

struct CountedMeasuring {
    count: Cell<usize>,
}

impl CountedMeasuring {
    fn new() -> CountedMeasuring {
        CountedMeasuring {
            count: Cell::new(0),
        }
    }

    fn measure(&self, widths: &WordWidths, word: &str, look: &WordLook) {
        widths.width_of(word, look, || {
            self.count.set(self.count.get() + 1);
            MEASURED_WIDTH
        });
    }
}

fn look_in(text_size: Pixels) -> WordLook {
    let font_families = FontFamilies {
        reading: SharedString::new("Literata"),
        code: SharedString::new("JetBrains Mono"),
    };
    let page_fonts = PageFonts::new(worker_text_system(), font_families, None);
    WordLook::of(TextStyle::reading(text_size), &page_fonts)
}

fn numbered_word(number: usize) -> String {
    format!("word {number:07}")
}

fn words_filling(size: Bytes) -> usize {
    size.0 / size_of(&numbered_word(0)).0
}

#[test]
fn widths_never_grow_past_largest_size() {
    let widths = WordWidths::default();
    let measuring = CountedMeasuring::new();
    let look = look_in(TEXT_SIZE);
    for number in 0..words_filling(Bytes(2 * LARGEST_SIZE.0)) {
        measuring.measure(&widths, &numbered_word(number), &look);
        assert!(widths.read().size <= LARGEST_SIZE);
    }
    assert!(widths.read().size > Bytes(0));
}

#[test]
fn oldest_look_is_forgotten_first() {
    let widths = WordWidths::default();
    let measuring = CountedMeasuring::new();
    let old_look = look_in(TEXT_SIZE);
    let new_look = look_in(LARGER_TEXT_SIZE);
    for number in 0..words_filling(Bytes(LARGEST_SIZE.0 / 2)) {
        measuring.measure(&widths, &numbered_word(number), &old_look);
    }
    for number in 0..words_filling(Bytes(LARGEST_SIZE.0 * 3 / 4)) {
        measuring.measure(&widths, &numbered_word(number), &new_look);
    }
    let count_before = measuring.count.get();
    measuring.measure(&widths, &numbered_word(0), &new_look);
    assert_eq!(measuring.count.get(), count_before);
    measuring.measure(&widths, &numbered_word(0), &old_look);
    assert_eq!(measuring.count.get(), count_before + 1);
}
