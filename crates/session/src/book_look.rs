use std::collections::BTreeMap;

use layout::pages::{Line, Page};
use layout::{LINE_SPACING_WHERE_BOOK_SETS_NONE, ParagraphAlignment};

const HUNDREDTHS_IN_ONE: f32 = 100.0;

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct BookLook {
    pub(crate) reading_font: Option<String>,
    pub(crate) code_font: Option<String>,
    pub(crate) line_spacing: f32,
    pub(crate) alignment: ParagraphAlignment,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct Hundredths(u32);

impl Default for BookLook {
    fn default() -> BookLook {
        BookLook {
            reading_font: None,
            code_font: None,
            line_spacing: LINE_SPACING_WHERE_BOOK_SETS_NONE,
            alignment: ParagraphAlignment::Uneven,
        }
    }
}

impl Hundredths {
    fn as_number(self) -> f32 {
        self.0 as f32 / HUNDREDTHS_IN_ONE
    }
}

pub(crate) fn usual_spacing_on(page: &Page) -> f32 {
    let mut character_counts: BTreeMap<Hundredths, usize> = BTreeMap::new();
    for line in &page.lines {
        if let Some(spacing) = spacing_in_hundredths(line) {
            let words = line.words.iter();
            *character_counts.entry(spacing).or_default() +=
                words.map(|word| word.text.chars().count()).sum::<usize>();
        }
    }
    character_counts
        .into_iter()
        .max_by_key(|(_, character_count)| *character_count)
        .map_or(LINE_SPACING_WHERE_BOOK_SETS_NONE, |(spacing, _)| {
            spacing.as_number()
        })
}

pub(crate) fn spacing_of(line: &Line) -> Option<f32> {
    spacing_in_hundredths(line).map(Hundredths::as_number)
}

fn spacing_in_hundredths(line: &Line) -> Option<Hundredths> {
    let is_text = !line.words.is_empty() && line.text_size.0 > 0.0;
    is_text.then(|| {
        let spacing = line.text_height / line.text_size;
        Hundredths((spacing * HUNDREDTHS_IN_ONE).round() as u32)
    })
}

#[cfg(test)]
mod tests;
