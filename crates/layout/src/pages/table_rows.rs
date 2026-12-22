use std::ops::Range;

use content::CellVerticalAlign;

use super::{Item, Line, Stack};
use crate::Pixels;

pub(super) struct Row {
    pub(super) cells: Vec<Cell>,
    pub(super) height: Pixels,
    baseline: Pixels,
}

pub(super) struct Cell {
    pub(super) stack: Stack,
    pub(super) top: Pixels,
}

impl Row {
    pub(super) fn of(stacks: Vec<(Stack, CellVerticalAlign)>) -> Row {
        let shared_baseline = stacks
            .iter()
            .filter(|(_, vertical_align)| *vertical_align == CellVerticalAlign::Baseline)
            .map(|(stack, _)| stack.baseline())
            .reduce(Pixels::max);
        let room_above = |stack: &Stack, vertical_align: CellVerticalAlign| match vertical_align {
            CellVerticalAlign::Baseline => {
                shared_baseline.map_or(Pixels::ZERO, |baseline| baseline - stack.baseline())
            }
            CellVerticalAlign::Top | CellVerticalAlign::Middle | CellVerticalAlign::Bottom => {
                Pixels::ZERO
            }
        };
        let height = stacks
            .iter()
            .map(|(stack, vertical_align)| room_above(stack, *vertical_align) + stack.height)
            .fold(Pixels::ZERO, Pixels::max);
        let cells = stacks
            .into_iter()
            .map(|(stack, vertical_align)| Cell {
                top: match vertical_align {
                    CellVerticalAlign::Top | CellVerticalAlign::Baseline => {
                        room_above(&stack, vertical_align)
                    }
                    CellVerticalAlign::Middle => (height - stack.height) / 2.0,
                    CellVerticalAlign::Bottom => height - stack.height,
                },
                stack,
            })
            .collect();
        Row {
            cells,
            height,
            baseline: shared_baseline.unwrap_or(height),
        }
    }

    pub(super) fn holds_only_space(&self) -> bool {
        self.cells
            .iter()
            .flat_map(|cell| &cell.stack.items)
            .all(|item| matches!(item, Item::Space(_)))
    }

    pub(super) fn room_when_whole(&self) -> Option<Pixels> {
        if self.holds_page_break() {
            return None;
        }
        self.cells
            .iter()
            .filter_map(|cell| Some(cell.top + cell.stack.room_for_every_line()?))
            .reduce(Pixels::max)
    }

    pub(super) fn room_for_first_line(&self) -> Option<Pixels> {
        self.cells
            .iter()
            .filter_map(|cell| cell.stack.room_for_first_line())
            .reduce(Pixels::min)
    }

    pub(super) fn holds_tall_picture_that_ends_in(&self, room: &Range<Pixels>) -> bool {
        self.cells
            .iter()
            .any(|cell| cell.stack.holds_tall_picture_that_ends_in(room))
    }

    fn holds_page_break(&self) -> bool {
        self.cells.iter().any(|cell| cell.stack.holds_page_break())
    }
}

impl Stack {
    fn items_with_tops(&self) -> impl Iterator<Item = (Pixels, &Item)> {
        self.items.iter().scan(Pixels::ZERO, |bottom, item| {
            let top = *bottom;
            *bottom += item.height();
            Some((top, item))
        })
    }

    fn items_before_page_break(&self) -> impl Iterator<Item = (Pixels, &Item)> {
        self.items_with_tops()
            .take_while(|(_, item)| !matches!(item, Item::PageBreak))
    }

    fn holds_page_break(&self) -> bool {
        self.items.iter().any(|item| match item {
            Item::PageBreak => true,
            Item::Row(row) => row.holds_page_break(),
            Item::Space(_)
            | Item::Line(_)
            | Item::BlockPicture(_)
            | Item::Beside(_)
            | Item::Rule { .. } => false,
        })
    }

    fn baseline(&self) -> Pixels {
        self.items_with_tops()
            .find_map(|(top, item)| match item {
                Item::Line(line) => Some(top + line.baseline),
                Item::Row(row) => Some(top + row.baseline),
                Item::Space(_)
                | Item::PageBreak
                | Item::BlockPicture(_)
                | Item::Beside(_)
                | Item::Rule { .. } => None,
            })
            .unwrap_or(self.height)
    }

    fn room_for_first_line(&self) -> Option<Pixels> {
        self.items_before_page_break()
            .find_map(|(top, item)| match item {
                Item::Line(_) | Item::BlockPicture(_) | Item::Rule { .. } => {
                    Some(top + item.height())
                }
                Item::Row(row) => Some(top + row.room_for_first_line()?),
                Item::Space(_) | Item::PageBreak | Item::Beside(_) => None,
            })
    }

    fn room_for_every_line(&self) -> Option<Pixels> {
        self.items_with_tops()
            .filter_map(|(top, item)| match item {
                Item::Line(_) | Item::BlockPicture(_) | Item::Rule { .. } => {
                    Some(top + item.height())
                }
                Item::Row(row) => Some(top + row.room_when_whole()?),
                Item::Space(_) | Item::PageBreak | Item::Beside(_) => None,
            })
            .reduce(Pixels::max)
    }

    fn holds_tall_picture_that_ends_in(&self, room: &Range<Pixels>) -> bool {
        self.items_before_page_break().any(|(top, item)| {
            let room_below_top = room.start - top..room.end - top;
            match item {
                Item::Line(line) | Item::BlockPicture(line) => {
                    holds_tall_picture(line) && room_below_top.contains(&line.height)
                }
                Item::Row(row) => row.holds_tall_picture_that_ends_in(&room_below_top),
                Item::Space(_) | Item::PageBreak | Item::Beside(_) | Item::Rule { .. } => false,
            }
        })
    }
}

fn holds_tall_picture(line: &Line) -> bool {
    line.pictures
        .iter()
        .any(|picture| picture.height > line.text_height)
}
