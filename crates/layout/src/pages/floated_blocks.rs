use std::ops::Range;

use content::{CharacterCount, Clear, Inside, TextSide};

use super::filling::fits;
use super::{Frame, Item, Lane, Line, LineKind, Stack, first_line};
use crate::Pixels;

const ROUNDING_ERROR: Pixels = Pixels(0.01);
const NO_END: Pixels = Pixels(f32::INFINITY);

#[derive(Clone)]
pub(super) struct FloatedBlock {
    pub(super) side: TextSide,
    pub(super) clear: Clear,
    pub(super) containing: Frame,
    pub(super) left: Pixels,
    pub(super) width: Pixels,
    pub(super) margin_below: Pixels,
    pub(super) stack: Stack,
    pub(super) characters: Range<CharacterCount>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Room {
    pub(super) top: Pixels,
    pub(super) bottom: Pixels,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Spot {
    pub(super) left: Pixels,
    pub(super) top: Pixels,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct RoomBeside {
    pub(super) frame: Frame,
    pub(super) is_narrowed_at_left: bool,
    pub(super) is_narrowed_at_right: bool,
    lane_left: Option<Pixels>,
    lane_right: Option<Pixels>,
}

#[derive(Clone)]
struct Area {
    page: usize,
    side: TextSide,
    edges: Range<Pixels>,
    heights: Range<Pixels>,
    floated_line: Option<FloatedLine>,
}

#[derive(Clone)]
struct FloatedLine {
    waiting_start: Option<CharacterCount>,
    heights: Range<Pixels>,
}

#[derive(Clone)]
pub(super) struct FloatedAreas {
    page: usize,
    room: Room,
    areas: Vec<Area>,
    last_top: Pixels,
    is_page_full: bool,
}

impl FloatedBlock {
    fn height_on_page(&self) -> Pixels {
        let content_height = self.stack.content_height();
        let height = self.stack.height.min(content_height);
        content_height.max(height + self.margin_below)
    }

    pub(super) fn least_height_on_page(&self) -> Pixels {
        let least_height = match self.stack.holds_picture() {
            true => None,
            false => self.stack.room_for_first_part(None),
        };
        least_height.unwrap_or_else(|| self.height_on_page())
    }

    pub(super) fn only_line(&self) -> Option<&Line> {
        let mut solid_items = self.stack.items.iter().filter(|item| item.is_solid());
        match (solid_items.next(), solid_items.next()) {
            (Some(Item::Line(line)), None) if line.pictures.is_empty() => Some(line),
            _ => None,
        }
    }

    fn only_line_at(&self, top: Pixels) -> Option<FloatedLine> {
        let line = self.only_line()?;
        let items_above = self.stack.items.iter().take_while(|item| !item.is_solid());
        let line_top = items_above.fold(top, |top, item| top + item.height());
        Some(FloatedLine {
            waiting_start: (!line.holds_no_characters()).then_some(line.start),
            heights: line_top..line_top + line.height,
        })
    }

    fn height(&self) -> Pixels {
        self.stack.height + self.margin_below
    }

    pub(super) fn is_cleared_by(&self, clear: Clear) -> bool {
        clear.clears(self.side) && self.height() > Pixels::ZERO
    }

    pub(super) fn edges_at(&self, spot: Spot) -> Range<Pixels> {
        spot.left..spot.left + self.width
    }

    pub(super) fn take_line_kind(&mut self, kind: LineKind, inside: &Inside) -> LineKind {
        let Some(line) = first_line(&mut self.stack.items) else {
            return kind;
        };
        match inside {
            Inside::Lines(_) | Inside::Picture(_) => {
                line.kind = kind;
                LineKind::Wrapped
            }
            Inside::Blocks(_) | Inside::ListItem(_) | Inside::Table(_) => LineKind::FirstInBlock,
        }
    }

    pub(super) fn stack_at(self, spot: Spot) -> Stack {
        let Range { start, end } = self.edges_at(spot);
        let mut stack = self.stack;
        if spot.left != self.left {
            let edges = Lane {
                left: start,
                right: end,
            };
            stack.move_right(spot.left - self.left, edges);
        }
        stack
    }
}

impl Room {
    pub(super) const ENDLESS: Room = Room {
        top: Pixels(f32::NEG_INFINITY),
        bottom: Pixels(f32::INFINITY),
    };

    pub(super) fn height(&self) -> Pixels {
        self.bottom - self.top
    }
}

impl RoomBeside {
    fn whole(frame: Frame) -> RoomBeside {
        RoomBeside {
            frame,
            is_narrowed_at_left: false,
            is_narrowed_at_right: false,
            lane_left: None,
            lane_right: None,
        }
    }

    pub(super) fn is_narrowed(&self) -> bool {
        self.is_narrowed_at_left || self.is_narrowed_at_right
    }

    pub(super) fn lane_in(&self, lane: Lane) -> Lane {
        Lane {
            left: self.lane_left.unwrap_or(lane.left),
            right: self.lane_right.unwrap_or(lane.right),
        }
    }

    fn narrow_by(&mut self, area: &Area) {
        if area.narrows(self.frame) {
            match area.side {
                TextSide::Left => {
                    let right = self.frame.right();
                    self.frame.left = area.edges.end;
                    self.frame.width = (right - area.edges.end).max(Pixels::ZERO);
                    self.is_narrowed_at_left = true;
                    if area.floated_line.is_none() {
                        self.lane_left = Some(area.edges.end);
                    }
                }
                TextSide::Right => {
                    self.frame.width = (area.edges.start - self.frame.left).max(Pixels::ZERO);
                    self.is_narrowed_at_right = true;
                    if area.floated_line.is_none() {
                        self.lane_right = Some(area.edges.start);
                    }
                }
            }
        }
    }
}

impl Area {
    fn narrows(&self, frame: Frame) -> bool {
        let takes_room = self.edges.start < self.edges.end;
        takes_room
            && match self.side {
                TextSide::Left => self.edges.end > frame.left,
                TextSide::Right => self.edges.start < frame.right(),
            }
    }

    fn is_beside(&self, heights: &Range<Pixels>) -> bool {
        self.heights.start < self.heights.end && overlap(&self.heights, heights)
    }
}

fn overlap(heights: &Range<Pixels>, others: &Range<Pixels>) -> bool {
    heights.end - others.start > ROUNDING_ERROR && others.end - heights.start > ROUNDING_ERROR
}

impl FloatedAreas {
    pub(super) fn on_page(page: usize, room: Room) -> FloatedAreas {
        FloatedAreas {
            page,
            room,
            areas: Vec::new(),
            last_top: room.top,
            is_page_full: false,
        }
    }

    pub(super) fn turn_to(&mut self, page: usize) {
        if page != self.page {
            self.page = page;
            self.is_page_full = false;
            self.last_top = self.room.top;
            self.areas.retain(|area| area.page >= page);
        }
    }

    pub(super) fn holds_any(&self) -> bool {
        self.on_this_page().next().is_some()
    }

    pub(super) fn goes_on_after_page(&self, clear: Clear) -> bool {
        self.areas
            .iter()
            .any(|area| area.page > self.page && clear.clears(area.side))
    }

    pub(super) fn lowest_bottom(&self, clear: Clear) -> Option<Pixels> {
        self.on_this_page()
            .filter(|area| clear.clears(area.side))
            .map(|area| area.heights.end)
            .reduce(Pixels::max)
    }

    pub(super) fn is_any_below(&self, clear: Clear, top: Pixels) -> bool {
        self.lowest_bottom(clear)
            .is_some_and(|bottom| !fits(bottom, top))
    }

    pub(super) fn room_at(&self, heights: &Range<Pixels>, containing: Frame) -> RoomBeside {
        let mut room = RoomBeside::whole(containing);
        for area in self.on_this_page().filter(|area| area.is_beside(heights)) {
            room.narrow_by(area);
        }
        room
    }

    pub(super) fn take_line_starts_beside(
        &mut self,
        heights: &Range<Pixels>,
    ) -> Vec<CharacterCount> {
        let page = self.page;
        self.areas
            .iter_mut()
            .filter(|area| area.page == page)
            .filter_map(|area| area.floated_line.as_mut())
            .filter(|floated_line| overlap(&floated_line.heights, heights))
            .filter_map(|floated_line| floated_line.waiting_start.take())
            .collect()
    }

    pub(super) fn beside(
        &self,
        mut top: Pixels,
        height: Pixels,
        containing: Frame,
        is_wide_enough: impl Fn(&RoomBeside) -> bool,
    ) -> (Pixels, RoomBeside) {
        loop {
            let heights = top..top + height;
            let room = self.room_at(&heights, containing);
            if !room.is_narrowed() || is_wide_enough(&room) {
                return (top, room);
            }
            match self.next_top_with_more_room(&heights, containing) {
                Some(next_top) => top = next_top,
                None => return (top, room),
            }
        }
    }

    pub(super) fn next_top_with_more_room(
        &self,
        heights: &Range<Pixels>,
        containing: Frame,
    ) -> Option<Pixels> {
        self.on_this_page()
            .filter(|area| area.is_beside(heights) && area.narrows(containing))
            .map(|area| area.heights.end)
            .reduce(Pixels::min)
    }

    pub(super) fn place(&mut self, block: &FloatedBlock, top: Pixels) -> Option<Spot> {
        if self.is_page_full {
            return None;
        }
        let cleared_top = self.lowest_bottom(block.clear).unwrap_or(top);
        let highest_top = top.max(self.last_top).max(cleared_top);
        let (top, room) = self.beside(highest_top, NO_END, block.containing, |room| {
            fits(block.width, room.frame.width)
        });
        let is_at_page_top = top <= self.room.top + ROUNDING_ERROR;
        if !is_at_page_top && !fits(block.least_height_on_page(), self.room.bottom - top) {
            self.is_page_full = true;
            return None;
        }
        let spot = Spot {
            left: match block.side {
                TextSide::Left => room.frame.left,
                TextSide::Right => room.frame.right() - block.width,
            },
            top,
        };
        self.last_top = top;
        self.areas.push(Area {
            page: self.page,
            side: block.side,
            edges: block.edges_at(spot),
            heights: top..top + block.height().max(Pixels::ZERO),
            floated_line: block.only_line_at(top),
        });
        Some(spot)
    }

    pub(super) fn go_on(
        &mut self,
        side: TextSide,
        edges: &Range<Pixels>,
        last_page: usize,
        bottom: Pixels,
    ) {
        for page in self.page + 1..=last_page {
            self.areas.push(Area {
                page,
                side,
                edges: edges.clone(),
                heights: Range {
                    start: self.room.top,
                    end: match page == last_page {
                        true => bottom,
                        false => self.room.bottom,
                    },
                },
                floated_line: None,
            });
        }
    }

    fn on_this_page(&self) -> impl Iterator<Item = &Area> {
        self.areas.iter().filter(|area| area.page == self.page)
    }
}
