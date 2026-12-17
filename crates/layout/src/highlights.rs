use std::ops::Range;

use content::CharacterCount;

use crate::pages::{Line, Page, Word};
use crate::{Measurer, Pixels};

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Highlight {
    pub left: Pixels,
    pub top: Pixels,
    pub width: Pixels,
    pub height: Pixels,
}

pub fn highlights_of(
    page: &Page,
    characters: &Range<CharacterCount>,
    measurer: &dyn Measurer,
) -> Vec<Highlight> {
    page.lines
        .iter()
        .filter_map(|line| highlight_in(line, characters, measurer))
        .collect()
}

pub(crate) fn highlight_in(
    line: &Line,
    characters: &Range<CharacterCount>,
    measurer: &dyn Measurer,
) -> Option<Highlight> {
    let mut edges: Option<(Pixels, Pixels)> = None;
    for word in &line.words {
        let Some((left, right)) = edges_in_word(word, characters, measurer) else {
            continue;
        };
        edges = Some(match edges {
            None => (left, right),
            Some((leftmost, rightmost)) => (leftmost.min(left), rightmost.max(right)),
        });
    }
    edges.map(|(left, right)| Highlight {
        left,
        top: line.top + (line.height - line.highlight_height) / 2.0,
        width: right - left,
        height: line.highlight_height,
    })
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
