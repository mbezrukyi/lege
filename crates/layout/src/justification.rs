use crate::Pixels;
use crate::direction::{Direction, direction_of_word, order_from_the_left};
use crate::line_breaking::{BrokenLine, UnbrokenWord};
use crate::pages::Word;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum LineAlignment {
    Justified,
    Start,
    Centred,
    End,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct LineFrame {
    pub(crate) left: Pixels,
    pub(crate) width: Pixels,
}

pub(crate) fn place_words(
    line: BrokenLine,
    frame: LineFrame,
    alignment: LineAlignment,
    space_width: Pixels,
    direction_of_block: Direction,
) -> Vec<Word> {
    let gap_count = line.words.len().saturating_sub(1);
    let natural_width = line
        .words
        .iter()
        .fold(space_width * gap_count as f32, |width, word| {
            width + word.width()
        });
    let spare_width = (frame.width - natural_width).max(Pixels::ZERO);
    let is_stretched =
        alignment == LineAlignment::Justified && !line.is_last_of_block && gap_count > 0;
    let gap_width = if is_stretched {
        space_width + spare_width / gap_count as f32
    } else {
        space_width
    };
    let starts_at_the_right = direction_of_block == Direction::RightToLeft;
    let mut pen = match alignment {
        LineAlignment::Centred => frame.left + spare_width / 2.0,
        LineAlignment::End => frame.left + spare_width,
        LineAlignment::Justified | LineAlignment::Start if starts_at_the_right && !is_stretched => {
            frame.left + spare_width
        }
        LineAlignment::Justified | LineAlignment::Start => frame.left,
    };
    let directions: Vec<Option<Direction>> = line
        .words
        .iter()
        .map(|word| direction_of_word(&word.text()))
        .collect();
    let mut words: Vec<Option<UnbrokenWord>> = line.words.into_iter().map(Some).collect();
    let mut placed = Vec::new();
    for index in order_from_the_left(&directions, direction_of_block) {
        let Some(mut word) = words[index].take() else {
            continue;
        };
        if directions[index] == Some(Direction::RightToLeft) {
            word.pieces.reverse();
        }
        for piece in word.pieces {
            placed.push(Word {
                left: pen,
                width: piece.width,
                text: piece.text,
                style: piece.style,
                characters_of_the_chapter: Some(piece.characters_of_the_chapter),
            });
            pen += piece.width;
        }
        pen += gap_width;
    }
    placed
}

#[cfg(test)]
mod tests;
