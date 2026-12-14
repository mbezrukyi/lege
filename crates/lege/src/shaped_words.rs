use std::collections::HashMap;
use std::mem::size_of;
use std::sync::Arc;

use gpui::{LineLayout, ShapedGlyph, ShapedRun, SharedString};
use layout::{Page, TextStyle, Typeface};

use crate::fonts::Fonts;

const LARGEST_SIZE_IN_BYTES: usize = 10 * 1024 * 1024;
const BYTES_OF_AN_ENTRY_BESIDE_ITS_WORD: usize = 64;

#[derive(Default)]
pub(crate) struct ShapedWords {
    fonts_of_the_words: Option<FontsOfTheBook>,
    words_of_each_look: HashMap<LookOfAWord, HashMap<Box<str>, Arc<LineLayout>>>,
    size_in_bytes: usize,
}

#[derive(Clone, PartialEq, Eq)]
struct FontsOfTheBook {
    reading: SharedString,
    code: SharedString,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
struct LookOfAWord {
    bits_of_the_size: u32,
    is_italic: bool,
    is_bold: bool,
    is_code: bool,
}

impl LookOfAWord {
    fn of(style: TextStyle) -> LookOfAWord {
        LookOfAWord {
            bits_of_the_size: bits_of(style),
            is_italic: style.is_italic,
            is_bold: style.is_bold,
            is_code: style.typeface == Typeface::Code,
        }
    }
}

fn bits_of(style: TextStyle) -> u32 {
    style.size.0.to_bits()
}

impl ShapedWords {
    pub(crate) fn forget_words_of_other_fonts_or_another_text_size(
        &mut self,
        fonts: &Fonts,
        page: &Page,
    ) {
        let fonts = FontsOfTheBook {
            reading: fonts.reading.clone(),
            code: fonts.code.clone(),
        };
        let are_the_fonts_new = self.fonts_of_the_words.as_ref() != Some(&fonts);
        let mut words_of_the_page = page.lines.iter().flat_map(|line| &line.words).peekable();
        let is_the_text_size_new = !self.words_of_each_look.is_empty()
            && words_of_the_page.peek().is_some()
            && !words_of_the_page.any(|word| self.holds_a_word_of_the_size_of(word.style));
        if are_the_fonts_new || is_the_text_size_new {
            self.forget_every_word();
        }
        self.fonts_of_the_words = Some(fonts);
    }

    pub(crate) fn shaped(
        &mut self,
        word: &str,
        style: TextStyle,
        shape: impl FnOnce() -> Arc<LineLayout>,
    ) -> Arc<LineLayout> {
        let look = LookOfAWord::of(style);
        if let Some(shaped) = self
            .words_of_each_look
            .get(&look)
            .and_then(|words| words.get(word))
        {
            return shaped.clone();
        }
        let shaped = shape();
        let size_of_the_entry = size_in_bytes_of(word, &shaped);
        if self.size_in_bytes + size_of_the_entry > LARGEST_SIZE_IN_BYTES {
            self.forget_every_word();
        }
        self.size_in_bytes += size_of_the_entry;
        self.words_of_each_look
            .entry(look)
            .or_default()
            .insert(Box::from(word), shaped.clone());
        shaped
    }

    fn holds_a_word_of_the_size_of(&self, style: TextStyle) -> bool {
        self.words_of_each_look
            .keys()
            .any(|look| look.bits_of_the_size == bits_of(style))
    }

    fn forget_every_word(&mut self) {
        self.words_of_each_look.clear();
        self.size_in_bytes = 0;
    }
}

fn size_in_bytes_of(word: &str, shaped: &LineLayout) -> usize {
    let glyph_count: usize = shaped.runs.iter().map(|run| run.glyphs.len()).sum();
    BYTES_OF_AN_ENTRY_BESIDE_ITS_WORD
        + word.len()
        + size_of::<LineLayout>()
        + shaped.runs.len() * size_of::<ShapedRun>()
        + glyph_count * size_of::<ShapedGlyph>()
}

#[cfg(test)]
mod tests;
