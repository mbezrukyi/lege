use unicode_bidi::Level;

use crate::embedding_levels::{level_of, order_from_left};
use crate::line_box::{PlacedPicture, Strut, VerticalPlace};
use crate::line_breaking::{BrokenLine, MeasuredPiece, UnbrokenWord};
use crate::pages::{Picture, Word};
use crate::{Pixels, TextDirection};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum LineAlignment {
    Justified,
    Start,
    End,
    Left,
    Right,
    Centred,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct LineFrame {
    pub(crate) left: Pixels,
    pub(crate) width: Pixels,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub(crate) struct PositionedLine {
    pub(crate) words: Vec<Word>,
    pub(crate) pictures: Vec<LinePicture>,
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct LinePicture {
    pub(crate) picture: Option<Picture>,
    pub(crate) height: Pixels,
    pub(crate) place: VerticalPlace,
    pub(crate) description: Option<PositionedDescription>,
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct PositionedDescription {
    pub(crate) rows: Vec<Vec<Word>>,
    pub(crate) strut: Strut,
}

enum LinePart {
    Gap(Level),
    Piece(MeasuredPiece),
}

pub(crate) fn position_words(
    line: BrokenLine,
    frame: LineFrame,
    alignment: LineAlignment,
    space_width: Pixels,
    text_direction: TextDirection,
) -> PositionedLine {
    let words_width = line
        .words
        .iter()
        .fold(Pixels::ZERO, |width, word| width + word.width());
    let parts = parts_of(line.words);
    let gap_count = parts
        .iter()
        .filter(|part| matches!(part, LinePart::Gap(_)))
        .count();
    let spare_width = frame.width - words_width - space_width * gap_count as f32;
    let has_room = spare_width >= Pixels::ZERO;
    let is_stretched = alignment == LineAlignment::Justified
        && !line.is_last_in_block
        && gap_count > 0
        && has_room;
    let gap_width = if is_stretched {
        space_width + spare_width / gap_count as f32
    } else {
        space_width
    };
    let (space_before_start, space_before_end) = match text_direction {
        TextDirection::LeftToRight => (Pixels::ZERO, spare_width),
        TextDirection::RightToLeft => (spare_width, Pixels::ZERO),
    };
    let space_at_left = match alignment {
        _ if !has_room => space_before_start,
        _ if is_stretched => Pixels::ZERO,
        LineAlignment::Justified | LineAlignment::Start => space_before_start,
        LineAlignment::End => space_before_end,
        LineAlignment::Left => Pixels::ZERO,
        LineAlignment::Right => spare_width,
        LineAlignment::Centred => spare_width / 2.0,
    };
    let mut pen = frame.left + space_at_left;
    let order = order_from_left(&levels_on_line(&parts, text_direction));
    let mut parts: Vec<Option<LinePart>> = parts.into_iter().map(Some).collect();
    let mut positioned = PositionedLine::default();
    for index in order {
        let piece = match parts[index].take() {
            Some(LinePart::Piece(piece)) => piece,
            Some(LinePart::Gap(_)) => {
                pen += gap_width;
                continue;
            }
            None => continue,
        };
        match piece.picture {
            Some(picture) => positioned.pictures.push(LinePicture {
                picture: picture.drawn.map(|drawn| Picture {
                    left: pen,
                    top: Pixels::ZERO,
                    width: drawn.width,
                    height: drawn.height,
                    drawing: drawn.drawing,
                    character_in_chapter: drawn.character_in_chapter,
                }),
                height: picture.height,
                place: picture.place,
                description: picture.description.map(|description| {
                    let frame = LineFrame {
                        left: pen,
                        width: piece.width,
                    };
                    PositionedDescription {
                        rows: description
                            .lines
                            .into_iter()
                            .map(|line| {
                                position_words(
                                    line,
                                    frame,
                                    LineAlignment::Start,
                                    description.space_width,
                                    description.text_direction,
                                )
                                .words
                            })
                            .collect(),
                        strut: description.strut,
                    }
                }),
            }),
            None => positioned.words.push(Word {
                left: pen,
                width: piece.width,
                text: piece.text,
                style: piece.style,
                characters_in_chapter: piece.characters_in_chapter,
            }),
        }
        pen += piece.width;
    }
    positioned
}

fn parts_of(words: Vec<UnbrokenWord>) -> Vec<LinePart> {
    let mut parts = Vec::new();
    for (index, word) in words.into_iter().enumerate() {
        if index > 0 {
            parts.extend(word.space_before.map(LinePart::Gap));
        }
        parts.extend(word.pieces.into_iter().map(LinePart::Piece));
    }
    parts
}

fn levels_on_line(parts: &[LinePart], text_direction: TextDirection) -> Vec<Level> {
    let holds_letters = |part: &LinePart| match part {
        LinePart::Gap(_) => false,
        LinePart::Piece(piece) => !piece.holds_spaces_alone(),
    };
    let last_letters = parts.iter().rposition(holds_letters);
    parts
        .iter()
        .enumerate()
        .map(|(index, part)| match part {
            _ if last_letters.is_none_or(|last| index > last) => level_of(text_direction),
            LinePart::Gap(level) => *level,
            LinePart::Piece(piece) => piece.level,
        })
        .collect()
}

impl LinePicture {
    pub(crate) fn placed(&self) -> PlacedPicture {
        PlacedPicture {
            height: self.height,
            place: self.place,
        }
    }
}

#[cfg(test)]
mod tests;
