use crate::Pixels;
use crate::direction::{Direction, order_from_left, word_direction};
use crate::line_box::{PlacedPicture, Strut, VerticalPlace};
use crate::line_breaking::{BrokenLine, UnbrokenWord};
use crate::pages::{Picture, Word};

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

pub(crate) fn position_words(
    line: BrokenLine,
    frame: LineFrame,
    alignment: LineAlignment,
    space_width: Pixels,
    block_direction: Direction,
) -> PositionedLine {
    let gap_count = line
        .words
        .iter()
        .skip(1)
        .filter(|word| word.is_after_space)
        .count();
    let natural_width = line
        .words
        .iter()
        .fold(space_width * gap_count as f32, |width, word| {
            width + word.width()
        });
    let spare_width = (frame.width - natural_width).max(Pixels::ZERO);
    let is_stretched =
        alignment == LineAlignment::Justified && !line.is_last_in_block && gap_count > 0;
    let gap_width = if is_stretched {
        space_width + spare_width / gap_count as f32
    } else {
        space_width
    };
    let starts_at_right = block_direction == Direction::RightToLeft;
    let mut pen = match alignment {
        LineAlignment::Centred => frame.left + spare_width / 2.0,
        LineAlignment::Left => frame.left,
        LineAlignment::Right => frame.left + spare_width,
        LineAlignment::End if starts_at_right => frame.left,
        LineAlignment::End => frame.left + spare_width,
        LineAlignment::Justified | LineAlignment::Start if starts_at_right && !is_stretched => {
            frame.left + spare_width
        }
        LineAlignment::Justified | LineAlignment::Start => frame.left,
    };
    let directions: Vec<Option<Direction>> = line
        .words
        .iter()
        .map(|word| word_direction(&word.text()))
        .collect();
    let are_after_space: Vec<bool> = line.words.iter().map(|word| word.is_after_space).collect();
    let mut words: Vec<Option<UnbrokenWord>> = line.words.into_iter().map(Some).collect();
    let mut positioned = PositionedLine::default();
    let mut index_before: Option<usize> = None;
    for index in order_from_left(&directions, block_direction) {
        let Some(mut word) = words[index].take() else {
            continue;
        };
        if let Some(before) = index_before
            && are_after_space[before.max(index)]
        {
            pen += gap_width;
        }
        index_before = Some(index);
        if directions[index] == Some(Direction::RightToLeft) {
            word.pieces.reverse();
        }
        for piece in word.pieces {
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
                                        description.direction,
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
    }
    positioned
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
