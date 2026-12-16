use std::collections::HashMap;
use std::mem::size_of;
use std::sync::Arc;

use gpui::{LineLayout, ShapedGlyph, ShapedRun, SharedString};
use layout::TextStyle;

use crate::fonts::Fonts;
use crate::gpui_measurer::font_family_of;

const LARGEST_SIZE_IN_BYTES: usize = 10 * 1024 * 1024;
const BYTES_OF_AN_ENTRY_BESIDE_ITS_WORD: usize = 64;

#[derive(Default)]
pub(crate) struct ShapedWords {
    words_of_each_look: HashMap<LookOfAWord, HashMap<Box<str>, Arc<LineLayout>>>,
    size_in_bytes: usize,
}

#[derive(Clone, PartialEq, Eq, Hash)]
struct LookOfAWord {
    font_family: SharedString,
    bits_of_the_size: u32,
    is_italic: bool,
    is_bold: bool,
}

impl LookOfAWord {
    fn of(style: TextStyle, fonts: &Fonts) -> LookOfAWord {
        LookOfAWord {
            font_family: font_family_of(style, &fonts.of_the_page).clone(),
            bits_of_the_size: style.size.0.to_bits(),
            is_italic: style.is_italic,
            is_bold: style.is_bold,
        }
    }
}

impl ShapedWords {
    pub(crate) fn shaped(
        &mut self,
        word: &str,
        style: TextStyle,
        fonts: &Fonts,
        shape: impl FnOnce() -> Arc<LineLayout>,
    ) -> Arc<LineLayout> {
        let look = LookOfAWord::of(style, fonts);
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
