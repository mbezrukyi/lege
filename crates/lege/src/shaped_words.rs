use std::collections::HashMap;
use std::mem::size_of;
use std::sync::Arc;

use gpui::{LineLayout, ShapedGlyph, ShapedRun};
use layout::TextStyle;

use crate::bytes::Bytes;
use crate::fonts::Fonts;
use crate::gpui_measurer::WordLook;

const LARGEST_SIZE: Bytes = Bytes(10 * 1024 * 1024);
const ENTRY_SIZE_BESIDE_WORD: Bytes = Bytes(64);

#[derive(Default)]
pub(crate) struct ShapedWords {
    looks: HashMap<WordLook, HashMap<Box<str>, Arc<LineLayout>>>,
    size: Bytes,
}

impl ShapedWords {
    pub(crate) fn shaped(
        &mut self,
        word: &str,
        style: TextStyle,
        fonts: &Fonts,
        shape: impl FnOnce() -> Arc<LineLayout>,
    ) -> Arc<LineLayout> {
        let look = WordLook::of(style, &fonts.page);
        if let Some(shaped) = self.looks.get(&look).and_then(|words| words.get(word)) {
            return shaped.clone();
        }
        let shaped = shape();
        let entry_size = entry_size_of(word, &shaped);
        if self.size + entry_size > LARGEST_SIZE {
            self.forget_every_word();
        }
        self.size += entry_size;
        self.looks
            .entry(look)
            .or_default()
            .insert(Box::from(word), shaped.clone());
        shaped
    }

    fn forget_every_word(&mut self) {
        self.looks.clear();
        self.size = Bytes::default();
    }
}

fn entry_size_of(word: &str, shaped: &LineLayout) -> Bytes {
    let glyph_count: usize = shaped.runs.iter().map(|run| run.glyphs.len()).sum();
    ENTRY_SIZE_BESIDE_WORD
        + Bytes(word.len())
        + Bytes(size_of::<LineLayout>())
        + Bytes(shaped.runs.len() * size_of::<ShapedRun>())
        + Bytes(glyph_count * size_of::<ShapedGlyph>())
}

#[cfg(test)]
mod tests;
