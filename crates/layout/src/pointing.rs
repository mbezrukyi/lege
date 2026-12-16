use content::CharacterCount;

use crate::pages::{Line, Page, Word};
use crate::{Measurer, Pixels};

pub fn word_at(page: &Page, left: Pixels, top: Pixels) -> Option<&Word> {
    let line = page
        .lines
        .iter()
        .find(|line| line.top <= top && top < line.top + line.height)?;
    words_of_the_chapter(line).find(|word| word.left <= left && left < word.left + word.width)
}

pub fn word_nearest_to(page: &Page, left: Pixels, top: Pixels) -> Option<&Word> {
    let line = page
        .lines
        .iter()
        .filter(|line| words_of_the_chapter(line).next().is_some())
        .min_by(|one, other| {
            distance_to(top, one.top, one.height).total_cmp(&distance_to(
                top,
                other.top,
                other.height,
            ))
        })?;
    words_of_the_chapter(line).min_by(|one, other| {
        distance_to(left, one.left, one.width).total_cmp(&distance_to(
            left,
            other.left,
            other.width,
        ))
    })
}

pub fn character_at(word: &Word, left: Pixels, measurer: &dyn Measurer) -> Option<CharacterCount> {
    let of_word = word.characters_of_the_chapter.as_ref()?;
    let last = CharacterCount(of_word.end.0.checked_sub(1)?);
    let character_count = of_word.end.0.saturating_sub(of_word.start.0);
    for index in 0..character_count {
        let edges = measurer.edges_of_characters(&word.text, word.style, index..index + 1);
        if left < word.left + edges.end {
            return Some(CharacterCount(of_word.start.0 + index));
        }
    }
    Some(last.max(of_word.start))
}

fn words_of_the_chapter(line: &Line) -> impl Iterator<Item = &Word> {
    line.words.iter().filter(|word| {
        word.characters_of_the_chapter
            .as_ref()
            .is_some_and(|of_word| of_word.start < of_word.end)
    })
}

fn distance_to(position: Pixels, start: Pixels, length: Pixels) -> f32 {
    if position < start {
        (start - position).0
    } else if position > start + length {
        (position - start - length).0
    } else {
        0.0
    }
}

#[cfg(test)]
mod tests;
