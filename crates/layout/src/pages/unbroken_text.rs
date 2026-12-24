use std::collections::VecDeque;

use content::{CharacterCount, LeastLines, LineHeight, WhiteSpace};

use super::filling::fits;
use super::floated_blocks::{FloatedAreas, FloatedBlock, RoomBeside, Spot};
use super::{Frame, Lane, Line, LineKind, Picture, Word, lines_of};
use crate::decoration::DecoratedPart;
use crate::justification::{LineAlignment, LineFrame, LinePicture, PositionedLine, position_words};
use crate::line_box::{LineBox, PlacedPicture, Strut};
use crate::line_breaking::{LineBreaker, LineEnd, PointAmongWords, UnbrokenWord, WaitingWords};
use crate::painting::Area;
use crate::{Pixels, TextDirection, TextStyle, Tone, wide_tables};

#[derive(Clone)]
pub(super) struct UnbrokenText {
    pub(super) words: WaitingWords,
    pub(super) floated: VecDeque<FloatedInText>,
    pub(super) first_line: Option<FirstLine>,
    pub(super) look: TextLook,
    pub(super) containing: Frame,
    pub(super) lane: Lane,
    pub(super) wide_table_cell: Option<wide_tables::Cell>,
    pub(super) kept_below_last_line: Option<Pixels>,
    pub(super) block_lines: BlockLines,
}

#[derive(Clone, Copy)]
pub(super) struct BlockLines {
    pub(super) starts_block: bool,
    pub(super) least: LeastLines,
    pub(super) after_text: usize,
}

#[derive(Clone)]
pub(super) struct FloatedInText {
    pub(super) point: PointAmongWords,
    pub(super) block: FloatedBlock,
}

#[derive(Clone)]
pub(super) struct FirstLine {
    pub(super) start: CharacterCount,
    pub(super) indent: Pixels,
    pub(super) kind: LineKind,
    pub(super) markers: Vec<MarkerBeside>,
}

#[derive(Clone)]
pub(super) struct MarkerBeside {
    pub(super) words: Vec<Word>,
    pub(super) pictures: Vec<Picture>,
    pub(super) text_direction: TextDirection,
}

#[derive(Clone, Copy)]
pub(super) struct TextLook {
    pub(super) strut: Strut,
    pub(super) text_size: Pixels,
    pub(super) alignment: LineAlignment,
    pub(super) white_space: WhiteSpace,
    pub(super) space_width: Pixels,
    pub(super) text_direction: TextDirection,
}

pub(super) struct LinePlan {
    pub(super) areas: FloatedAreas,
    pub(super) spots: Vec<Option<Spot>>,
    pub(super) line: PlannedLine,
}

pub(super) struct PlannedLine {
    pub(super) top: Pixels,
    room: RoomBeside,
    end: LineEnd,
    line_box: LineBox,
}

impl PlannedLine {
    pub(super) fn height(&self) -> Pixels {
        self.line_box.height()
    }
}

impl UnbrokenText {
    pub(super) fn hold_marker(&mut self, marker: MarkerBeside) {
        if let Some(first_line) = &mut self.first_line {
            first_line.markers.push(marker);
        }
    }

    pub(super) fn show_as_notice(&mut self) {
        self.words.change_each(|word| {
            for piece in &mut word.pieces {
                piece.characters_in_chapter = None;
                piece.style.tone = Tone::Grey;
            }
        });
    }

    pub(super) fn kept_below(&self, line: &PlannedLine) -> Pixels {
        match line.end.is_after_all(&self.words) {
            true => self.kept_below_last_line.unwrap_or(Pixels::ZERO),
            false => Pixels::ZERO,
        }
    }

    pub(super) fn is_finished(&self) -> bool {
        self.first_line.is_none() && self.words.is_empty()
    }

    pub(super) fn leaves_enough_lines(
        &self,
        lines_before: usize,
        line_breaker: &LineBreaker,
    ) -> bool {
        let LeastLines {
            before_page_end,
            after_page_end,
        } = self.block_lines.least;
        lines_before >= before_page_end
            && self.lines_to_block_end(after_page_end, line_breaker) >= after_page_end
    }

    pub(super) fn lines_to_block_end(&self, most: usize, line_breaker: &LineBreaker) -> usize {
        let after_text = self.block_lines.after_text;
        let most_in_text = most.saturating_sub(after_text);
        (after_text + self.count_lines(most_in_text, line_breaker)).min(most)
    }

    fn count_lines(&self, most: usize, line_breaker: &LineBreaker) -> usize {
        if most <= 1 {
            return most;
        }
        let TextLook {
            white_space,
            space_width,
            ..
        } = self.look;
        let width = self.containing.width;
        if white_space == WhiteSpace::Collapsed && self.are_words_wider_than(width * most as f32) {
            return most;
        }
        let mut words = self.words.clone();
        let mut count = 0;
        while count < most && !words.is_empty() {
            words.pass_line(line_breaker.line_end(&words, width, space_width, white_space));
            count += 1;
        }
        count.max(1)
    }

    fn are_words_wider_than(&self, width: Pixels) -> bool {
        self.words
            .iter()
            .scan(Pixels::ZERO, |words_width, word| {
                *words_width += word.width().min(self.containing.width);
                Some(*words_width)
            })
            .any(|words_width| words_width > width)
    }

    pub(super) fn least_line_height(&self) -> Pixels {
        self.look.strut.line_height()
    }

    pub(super) fn take_floated(&mut self) -> Option<FloatedBlock> {
        self.floated.pop_front().map(|floated| floated.block)
    }

    pub(super) fn floated_before_line(&self) -> impl Iterator<Item = &FloatedBlock> {
        self.floated
            .iter()
            .take_while(|floated| floated.point == PointAmongWords::TEXT_START)
            .map(|floated| &floated.block)
    }

    pub(super) fn take_floated_before_line(&mut self) -> Option<FloatedBlock> {
        self.floated_before_line().next()?;
        self.take_floated()
    }

    pub(super) fn has_first_letter_waiting(&self, plan: &LinePlan) -> bool {
        self.floated_before_line()
            .zip(&plan.spots)
            .any(|(block, spot)| spot.is_none() && block.only_line().is_some())
    }

    pub(super) fn plan_line(
        &self,
        top: Pixels,
        areas: &FloatedAreas,
        line_breaker: &LineBreaker,
    ) -> LinePlan {
        let mut areas = areas.clone();
        let spots_before_line: Vec<Option<Spot>> = self
            .floated_before_line()
            .map(|block| areas.place(block, top))
            .collect();
        let mut height = self.least_line_height();
        loop {
            let plan =
                self.plan_line_as_high_as(height, top, &areas, &spots_before_line, line_breaker);
            let line = &plan.line;
            let line_height = line.height();
            let heights = line.top..line.top + line_height;
            if line_height <= height || plan.areas.room_at(&heights, self.containing) == line.room {
                return plan;
            }
            height = line_height;
        }
    }

    fn plan_line_as_high_as(
        &self,
        height: Pixels,
        top: Pixels,
        areas_before_line: &FloatedAreas,
        spots_before_line: &[Option<Spot>],
        line_breaker: &LineBreaker,
    ) -> LinePlan {
        let TextLook {
            white_space,
            space_width,
            ..
        } = self.look;
        let indent = self
            .first_line
            .as_ref()
            .map_or(Pixels::ZERO, |first_line| first_line.indent);
        let line_end_in = |room: &RoomBeside| {
            let width = room.frame.width - indent;
            line_breaker.line_end(&self.words, width, space_width, white_space)
        };
        let does_first_word_fit = |room: &RoomBeside| {
            let width = room.frame.width - indent;
            line_breaker.does_first_word_fit(&self.words, width, white_space)
        };
        let mut areas = areas_before_line.clone();
        let mut spots = spots_before_line.to_vec();
        let mut word_for_next_line: Option<usize> = None;
        let (mut top, mut room) = areas.beside(top, height, self.containing, does_first_word_fit);
        loop {
            let widest_end = line_end_in(&room);
            let end = match word_for_next_line {
                Some(word) if word <= widest_end.whole_words => LineEnd::after(word),
                _ => widest_end,
            };
            let floated_in_line = self.floated.get(spots.len()).filter(|floated| {
                let width_before = self.width_before(floated.point);
                floated.point.whole_words_before <= end.whole_words
                    && !word_for_next_line.is_some_and(|word| floated.point.is_inside(word))
                    && fits(
                        width_before + floated.block.width,
                        room.frame.width - indent,
                    )
            });
            if let Some(floated) = floated_in_line {
                let heights = top..top + height;
                let mut areas_with_floated = areas.clone();
                let spot = areas_with_floated.place(&floated.block, top);
                let room_beside = areas_with_floated.room_at(&heights, self.containing);
                let words_before = floated.point.whole_words_before;
                let is_word_too_wide = floated.point.is_inside_later_word()
                    && line_end_in(&room_beside).whole_words <= words_before;
                let is_at_line_top = spot.is_none_or(|spot| fits(spot.top, top));
                let next_top = match is_word_too_wide || does_first_word_fit(&room_beside) {
                    true => None,
                    false => areas_before_line.next_top_with_more_room(&heights, self.containing),
                };
                if is_word_too_wide || is_at_line_top {
                    if is_word_too_wide || next_top.is_some() {
                        areas = areas_before_line.clone();
                        spots.truncate(spots_before_line.len());
                        word_for_next_line = is_word_too_wide.then_some(words_before);
                    } else {
                        areas = areas_with_floated;
                        spots.push(spot);
                    }
                    (top, room) = areas.beside(
                        next_top.unwrap_or(top),
                        height,
                        self.containing,
                        does_first_word_fit,
                    );
                    continue;
                }
            }
            return LinePlan {
                areas,
                spots,
                line: PlannedLine {
                    top,
                    room,
                    line_box: self.line_box_of(end.words_in(&self.words), line_breaker),
                    end,
                },
            };
        }
    }

    fn width_before(&self, point: PointAmongWords) -> Pixels {
        let PointAmongWords {
            whole_words_before,
            word_pieces_before,
        } = point;
        let mut width = Pixels::ZERO;
        for (index, word) in self.words.iter().enumerate().take(whole_words_before + 1) {
            let pieces_before = match index < whole_words_before {
                true => word.pieces.len(),
                false => word_pieces_before,
            };
            if index > 0 && pieces_before > 0 && word.space_before.is_some() {
                width += self.look.space_width;
            }
            for piece in word.pieces.iter().take(pieces_before) {
                width += piece.width;
            }
        }
        width
    }

    fn line_box_of<'a>(
        &self,
        words: impl Iterator<Item = &'a UnbrokenWord>,
        line_breaker: &LineBreaker,
    ) -> LineBox {
        let mut line_box = LineBox::of(self.look.strut);
        let mut pictures = Vec::new();
        let mut look_measured: Option<(TextStyle, LineHeight)> = None;
        let pieces = words
            .flat_map(|word| &word.pieces)
            .filter(|piece| piece.run_edge.is_none());
        for piece in pieces {
            if let Some(picture) = &piece.picture {
                pictures.push(PlacedPicture {
                    height: picture.height,
                    place: picture.place,
                });
            } else if look_measured != Some((piece.style, piece.line_height)) {
                look_measured = Some((piece.style, piece.line_height));
                line_box.hold_letters(line_breaker.strut_of(piece.style, piece.line_height));
            }
        }
        line_box.hold_pictures(&pictures);
        line_box
    }

    pub(super) fn take_line(
        &mut self,
        planned: PlannedLine,
        areas: &mut FloatedAreas,
    ) -> (Line, Vec<Line>) {
        let PlannedLine {
            top,
            room,
            end,
            line_box,
        } = planned;
        let heights = top..top + line_box.height();
        let first_line = self.first_line.take();
        let (indent, kind) = first_line
            .as_ref()
            .map_or((Pixels::ZERO, LineKind::Wrapped), |first_line| {
                (first_line.indent, first_line.kind)
            });
        let start = self
            .words
            .first()
            .map(|word| word.start)
            .or(first_line.as_ref().map(|first_line| first_line.start))
            .unwrap_or_default();
        for floated in &mut self.floated {
            floated.point = floated.point.after_line_with(end.whole_words);
        }
        let line_frame = LineFrame {
            left: match self.look.text_direction {
                TextDirection::LeftToRight => room.frame.left + indent,
                TextDirection::RightToLeft => room.frame.left,
            },
            width: room.frame.width - indent,
        };
        let positioned = position_words(
            end.line_in(&self.words),
            line_frame,
            self.look.alignment,
            self.look.space_width,
            self.look.text_direction,
        );
        self.words.pass_line(end);
        let (mut line, lines_beside) = self.line_of(positioned, line_box, start, kind, &room);
        line.floated_line_starts = areas.take_line_starts_beside(&heights);
        for marker in first_line.into_iter().flat_map(|first| first.markers) {
            line.hold_marker(match marker.text_direction {
                TextDirection::LeftToRight => {
                    marker.moved_right(room.frame.left - self.containing.left)
                }
                TextDirection::RightToLeft => {
                    marker.moved_right(room.frame.right() - self.containing.right())
                }
            });
        }
        (line, lines_beside)
    }

    fn line_of(
        &self,
        positioned: PositionedLine,
        line_box: LineBox,
        start: CharacterCount,
        kind: LineKind,
        room: &RoomBeside,
    ) -> (Line, Vec<Line>) {
        let strut = self.look.strut;
        let lane = room.lane_in(self.lane);
        let mut pictures = Vec::new();
        let mut description_lines = Vec::new();
        let (mut grounds, mut borders) = (Vec::new(), Vec::new());
        let baseline = line_box.above_baseline;
        for run_part in &positioned.run_parts {
            borders.extend(run_part.look().borders_of(&run_part.part_at(baseline)));
        }
        let mut run_parts = positioned.run_parts;
        run_parts.sort_by_key(|run_part| run_part.runs_around);
        for run_part in run_parts {
            grounds.extend(run_part.look().grounds_of(run_part.part_at(baseline)));
        }
        for line_picture in positioned.pictures {
            let LinePicture {
                surround,
                left,
                width,
                height,
                ..
            } = line_picture;
            let margin_top = line_box.top_of(line_picture.placed());
            let margin = surround.margin;
            let area = Area {
                sides: left + margin.left..left + width - margin.right,
                heights: margin_top + margin.top..margin_top + height - margin.bottom,
            };
            let part = DecoratedPart::whole(area, surround.padding);
            borders.extend(surround.look.borders_of(&part));
            grounds.extend(surround.look.grounds_of(part));
            let top = margin_top + surround.insets().top;
            if let Some(description) = line_picture.description {
                let cell = self.wide_table_cell.as_ref();
                description_lines.extend(lines_of(description, top, lane, cell));
            }
            pictures.extend(
                line_picture
                    .picture
                    .map(|picture| Picture { top, ..picture }),
            );
        }
        let line = Line {
            top: Pixels::ZERO,
            height: line_box.height(),
            baseline,
            text_top: baseline - strut.above_baseline,
            text_height: strut.line_height(),
            text_size: self.look.text_size,
            start,
            kind,
            lane,
            words: positioned.words,
            pictures,
            grounds,
            borders,
            wide_table_cell: self.wide_table_cell.clone(),
            floated_line_starts: Vec::new(),
        };
        (line, description_lines)
    }
}

impl MarkerBeside {
    fn moved_right(mut self, distance: Pixels) -> MarkerBeside {
        for word in &mut self.words {
            word.left += distance;
        }
        for picture in &mut self.pictures {
            picture.left += distance;
        }
        self
    }
}

impl Line {
    pub(super) fn hold_marker(&mut self, marker: MarkerBeside) {
        let MarkerBeside {
            words,
            mut pictures,
            text_direction,
        } = marker;
        for picture in &mut pictures {
            picture.move_down(self.baseline);
        }
        match text_direction {
            TextDirection::LeftToRight => {
                self.words.splice(0..0, words);
            }
            TextDirection::RightToLeft => self.words.extend(words),
        }
        self.pictures.extend(pictures);
    }
}
