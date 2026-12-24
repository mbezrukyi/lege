use std::sync::Arc;

use unicode_bidi::Level;

use crate::decorated_runs::{MeasuredRun, OpenPart, RunEdge, RunPart, RunsOnLine, common_run};
use crate::decoration::Surround;
use crate::embedding_levels::{level_of, order_from_left};
use crate::line_box::{PlacedPicture, Strut, VerticalPlace};
use crate::line_breaking::{LineWords, MeasuredPiece, UnbrokenWord};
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
    pub(crate) run_parts: Vec<RunPart>,
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct LinePicture {
    pub(crate) picture: Option<Picture>,
    pub(crate) surround: Surround,
    pub(crate) left: Pixels,
    pub(crate) width: Pixels,
    pub(crate) height: Pixels,
    pub(crate) place: VerticalPlace,
    pub(crate) description: Option<PositionedDescription>,
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct PositionedDescription {
    pub(crate) rows: Vec<Vec<Word>>,
    pub(crate) strut: Strut,
    pub(crate) text_size: Pixels,
}

enum LinePart<'a> {
    Gap {
        level: Level,
        decorated_run: Option<Arc<MeasuredRun>>,
    },
    Piece(&'a MeasuredPiece),
}

struct LineParts<'a> {
    parts: Vec<LinePart<'a>>,
    run_edges: Vec<(Arc<MeasuredRun>, RunEdge)>,
}

pub(crate) fn position_words(
    line: LineWords,
    frame: LineFrame,
    alignment: LineAlignment,
    space_width: Pixels,
    text_direction: TextDirection,
) -> PositionedLine {
    let words_width = line
        .words
        .iter()
        .fold(Pixels::ZERO, |width, word| width + word.width());
    let LineParts { parts, run_edges } = LineParts::of(line.words);
    let gap_count = parts
        .iter()
        .filter(|part| matches!(part, LinePart::Gap { .. }))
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
    let line_end = parts.len();
    let runs_by_place = order.iter().map(|index| parts[*index].decorated_run());
    let runs_on_line = RunsOnLine::of(runs_by_place, &run_edges);
    let mut open_parts: Vec<OpenPart> = Vec::new();
    let word_count = parts.iter().filter(|part| part.is_word()).count();
    let mut positioned = PositionedLine {
        words: Vec::with_capacity(word_count),
        ..PositionedLine::default()
    };
    for (place, index) in order.into_iter().enumerate() {
        let part = &parts[index];
        if !runs_on_line.is_empty() {
            let run = part.decorated_run();
            let closed_parts = runs_on_line.go_to(place, run, &mut open_parts, &mut pen);
            positioned.run_parts.extend(closed_parts);
        }
        let piece = match part {
            LinePart::Piece(piece) => piece,
            LinePart::Gap { .. } => {
                pen += gap_width;
                continue;
            }
        };
        match piece.picture.as_deref() {
            Some(picture) => positioned.pictures.push(LinePicture {
                surround: picture.surround,
                left: pen,
                width: piece.width,
                picture: picture.drawn.as_ref().map(|drawn| Picture {
                    left: pen + picture.surround.insets().left,
                    top: Pixels::ZERO,
                    width: drawn.width,
                    height: drawn.height,
                    drawing: drawn.drawing.clone(),
                    character_in_chapter: drawn.character_in_chapter,
                }),
                height: picture.height,
                place: picture.place,
                description: picture.description.as_ref().map(|description| {
                    let insets = picture.surround.insets();
                    let frame = LineFrame {
                        left: pen + insets.left,
                        width: piece.width - insets.left - insets.right,
                    };
                    PositionedDescription {
                        rows: description
                            .lines
                            .iter()
                            .map(|line| {
                                position_words(
                                    line.as_words(),
                                    frame,
                                    LineAlignment::Start,
                                    description.space_width,
                                    description.text_direction,
                                )
                                .words
                            })
                            .collect(),
                        strut: description.strut,
                        text_size: description.text_size,
                    }
                }),
            }),
            None => positioned.words.push(Word {
                left: pen,
                width: piece.width,
                text: piece.text.clone(),
                style: piece.style,
                characters_in_chapter: piece.characters_in_chapter.clone(),
            }),
        }
        pen += piece.width;
    }
    let closed_parts = runs_on_line.go_to(line_end, None, &mut open_parts, &mut pen);
    positioned.run_parts.extend(closed_parts);
    positioned
}

impl<'a> LineParts<'a> {
    fn of(words: Vec<&'a UnbrokenWord>) -> LineParts<'a> {
        let piece_count: usize = words.iter().map(|word| word.pieces.len()).sum();
        let mut line = LineParts {
            parts: Vec::with_capacity(words.len() + piece_count),
            run_edges: Vec::new(),
        };
        for (index, word) in words.into_iter().enumerate() {
            let mut gap = word.space_before.filter(|_| index > 0);
            for piece in &word.pieces {
                match (piece.run_edge, &piece.decorated_run) {
                    (Some(edge), Some(run)) => line.run_edges.push((run.clone(), edge)),
                    _ => {
                        if let Some(level) = gap.take() {
                            line.add_gap(level, piece.decorated_run.as_ref());
                        }
                        line.parts.push(LinePart::Piece(piece));
                    }
                }
            }
        }
        line
    }

    fn add_gap(&mut self, level: Level, next_run: Option<&Arc<MeasuredRun>>) {
        let last_run = self.parts.last().and_then(|part| part.decorated_run());
        let decorated_run = common_run(last_run, next_run);
        self.parts.push(LinePart::Gap {
            level,
            decorated_run,
        });
    }
}

impl LinePart<'_> {
    fn is_word(&self) -> bool {
        matches!(self, LinePart::Piece(piece) if piece.picture.is_none())
    }

    fn decorated_run(&self) -> Option<&Arc<MeasuredRun>> {
        match self {
            LinePart::Gap { decorated_run, .. } => decorated_run.as_ref(),
            LinePart::Piece(piece) => piece.decorated_run.as_ref(),
        }
    }
}

fn levels_on_line(parts: &[LinePart], text_direction: TextDirection) -> Vec<Level> {
    let holds_letters = |part: &LinePart| match part {
        LinePart::Gap { .. } => false,
        LinePart::Piece(piece) => !piece.holds_spaces_alone(),
    };
    let last_letters = parts.iter().rposition(holds_letters);
    parts
        .iter()
        .enumerate()
        .map(|(index, part)| match part {
            _ if last_letters.is_none_or(|last| index > last) => level_of(text_direction),
            LinePart::Gap { level, .. } => *level,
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
