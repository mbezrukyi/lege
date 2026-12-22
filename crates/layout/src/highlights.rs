use std::ops::Range;

use content::CharacterCount;

use crate::pages::{Line, Page, Picture, Word};
use crate::wide_tables::Cut;
use crate::{Measurer, Pixels};

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Highlight {
    pub left: Pixels,
    pub top: Pixels,
    pub width: Pixels,
    pub height: Pixels,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Height {
    Letters,
    Line,
}

pub fn highlights_of(
    page: &Page,
    characters: &Range<CharacterCount>,
    height: Height,
    measurer: &dyn Measurer,
) -> Vec<Highlight> {
    page.lines
        .iter()
        .flat_map(|line| highlights_in(line, characters, height, measurer))
        .collect()
}

pub fn highlights_in(
    line: &Line,
    characters: &Range<CharacterCount>,
    height: Height,
    measurer: &dyn Measurer,
) -> Vec<Highlight> {
    let pictures = line
        .pictures
        .iter()
        .filter(|picture| picture.is_among(characters));
    let whole_highlights: Vec<Highlight> = match height {
        Height::Letters => whole_letters_highlight_in(line, characters, measurer)
            .into_iter()
            .chain(pictures.map(Highlight::over))
            .collect(),
        Height::Line => pictures
            .map(Picture::edges)
            .chain(letter_edges_in(line, characters, measurer))
            .reduce(|(leftmost, rightmost), (left, right)| {
                (leftmost.min(left), rightmost.max(right))
            })
            .map(|(left, right)| Highlight {
                left,
                top: line.top,
                width: right - left,
                height: line.height,
            })
            .into_iter()
            .collect(),
    };
    whole_highlights
        .into_iter()
        .filter_map(|highlight| highlight.cut_at(line.cut()))
        .collect()
}

pub(crate) fn letters_highlight_in(
    line: &Line,
    characters: &Range<CharacterCount>,
    measurer: &dyn Measurer,
) -> Option<Highlight> {
    whole_letters_highlight_in(line, characters, measurer)?.cut_at(line.cut())
}

pub(crate) fn whole_letters_highlight_in(
    line: &Line,
    characters: &Range<CharacterCount>,
    measurer: &dyn Measurer,
) -> Option<Highlight> {
    letter_edges_in(line, characters, measurer).map(|(left, right)| Highlight {
        left,
        top: line.text_top,
        width: right - left,
        height: line.text_height,
    })
}

impl Highlight {
    pub(crate) fn right(&self) -> Pixels {
        self.left + self.width
    }

    pub(crate) fn cut_at(self, cut: Cut) -> Option<Highlight> {
        let (left, right) = cut.shown_part_of((self.left, self.right()))?;
        Some(Highlight {
            left,
            width: right - left,
            ..self
        })
    }

    pub(crate) fn over(picture: &Picture) -> Highlight {
        Highlight {
            left: picture.left,
            top: picture.top,
            width: picture.width,
            height: picture.height,
        }
    }
}

fn letter_edges_in(
    line: &Line,
    characters: &Range<CharacterCount>,
    measurer: &dyn Measurer,
) -> Option<(Pixels, Pixels)> {
    line.words
        .iter()
        .filter_map(|word| edges_in_word(word, characters, measurer))
        .reduce(|(leftmost, rightmost), (left, right)| (leftmost.min(left), rightmost.max(right)))
}

fn edges_in_word(
    word: &Word,
    characters: &Range<CharacterCount>,
    measurer: &dyn Measurer,
) -> Option<(Pixels, Pixels)> {
    let word_characters = word.characters_in_chapter.as_ref()?;
    if word_characters.end <= characters.start || characters.end <= word_characters.start {
        return None;
    }
    let starts_before_word = characters.start <= word_characters.start;
    let ends_after_word = characters.end >= word_characters.end;
    if starts_before_word && ends_after_word {
        return Some((word.left, word.left + word.width));
    }
    let characters_in_word = characters.start.0.saturating_sub(word_characters.start.0)
        ..characters.end.0.min(word_characters.end.0) - word_characters.start.0;
    let edges = measurer.character_edges(&word.text, word.style, characters_in_word);
    let start = if starts_before_word {
        Pixels::ZERO
    } else {
        edges.start
    };
    let end = if ends_after_word {
        word.width
    } else {
        edges.end
    };
    let edges_on_page = word.edges_of(start..end);
    Some((edges_on_page.start, edges_on_page.end))
}

#[cfg(test)]
mod tests;
