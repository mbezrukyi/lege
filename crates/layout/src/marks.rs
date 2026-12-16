use std::ops::Range;

use content::CharacterCount;

use crate::pages::{Page, Word};
use crate::{Measurer, Pixels};

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Mark {
    pub left: Pixels,
    pub top: Pixels,
    pub width: Pixels,
    pub height: Pixels,
}

pub fn marks_of(
    page: &Page,
    characters: &Range<CharacterCount>,
    measurer: &dyn Measurer,
) -> Vec<Mark> {
    page.lines
        .iter()
        .filter_map(|line| {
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
            edges.map(|(left, right)| Mark {
                left,
                top: line.top + (line.height - line.height_of_a_mark) / 2.0,
                width: right - left,
                height: line.height_of_a_mark,
            })
        })
        .collect()
}

fn edges_in_word(
    word: &Word,
    characters: &Range<CharacterCount>,
    measurer: &dyn Measurer,
) -> Option<(Pixels, Pixels)> {
    let of_word = word.characters_of_the_chapter.as_ref()?;
    if of_word.end <= characters.start || characters.end <= of_word.start {
        return None;
    }
    let starts_before_the_word = characters.start <= of_word.start;
    let ends_after_the_word = characters.end >= of_word.end;
    if starts_before_the_word && ends_after_the_word {
        return Some((word.left, word.left + word.width));
    }
    let marked_of_the_word = characters.start.0.saturating_sub(of_word.start.0)
        ..characters.end.0.min(of_word.end.0) - of_word.start.0;
    let edges = measurer.edges_of_characters(&word.text, word.style, marked_of_the_word);
    let left = if starts_before_the_word {
        word.left
    } else {
        word.left + edges.start
    };
    let right = if ends_after_the_word {
        word.left + word.width
    } else {
        word.left + edges.end
    };
    Some((left, right))
}

#[cfg(test)]
mod tests;
