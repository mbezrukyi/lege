use std::ops::Range;

use content::{CellVerticalAlign, Sides};

use super::table_look::TableLook;
use super::{Item, Line, Stack};
use crate::Pixels;

pub(super) struct Rows {
    pub(super) rows: Vec<Row>,
    pub(super) look: TableLook,
}

pub(super) struct Row {
    pub(super) cells: Vec<Cell>,
    pub(super) height: Pixels,
    pub(super) space_above: Pixels,
    pub(super) space_below: Pixels,
    baseline: Pixels,
}

pub(super) struct Cell {
    pub(super) stack: Stack,
    pub(super) insets: Sides<Pixels>,
    vertical_align: CellVerticalAlign,
    space_to_shared_baseline: Pixels,
}

impl Rows {
    pub(super) fn height(&self) -> Pixels {
        let space_below = self.rows.last().map_or(Pixels::ZERO, |row| row.space_below);
        self.with_tops()
            .last()
            .map_or(Pixels::ZERO, |(top, row)| top + row.height + space_below)
    }

    pub(super) fn stretch_to(&mut self, height: Pixels) {
        let missing = height - self.height();
        let height_of_rows = self
            .rows
            .iter()
            .fold(Pixels::ZERO, |sum, row| sum + row.height);
        if missing > Pixels::ZERO && height_of_rows > Pixels::ZERO {
            for row in &mut self.rows {
                row.height += missing * (row.height / height_of_rows);
            }
        }
    }

    pub(super) fn kept_below(&self, row: usize, kept_below: Option<Pixels>) -> Option<Pixels> {
        let space_below = self.rows[row].space_below;
        match kept_below {
            Some(kept_below) if row + 1 == self.rows.len() => Some(space_below + kept_below),
            _ => self.look.grid.is_visible.then_some(space_below),
        }
    }

    pub(super) fn cells_mut(&mut self) -> impl Iterator<Item = &mut Cell> {
        self.rows.iter_mut().flat_map(|row| &mut row.cells)
    }

    fn with_tops(&self) -> impl Iterator<Item = (Pixels, &Row)> {
        self.rows
            .iter()
            .enumerate()
            .scan(Pixels::ZERO, |bottom, (index, row)| {
                let top = *bottom
                    + match index {
                        0 => row.space_above,
                        _ => self.look.grid.gap_between_rows,
                    };
                *bottom = top + row.height;
                Some((top, row))
            })
    }

    fn is_solid(&self) -> bool {
        self.look.grid.is_visible || self.rows.iter().any(Row::is_solid)
    }

    fn holds_page_break(&self) -> bool {
        self.rows.iter().any(Row::holds_page_break)
    }

    fn baseline(&self) -> Option<Pixels> {
        self.with_tops().next().map(|(top, row)| top + row.baseline)
    }

    fn room_for_first_line(&self, kept_below: Option<Pixels>) -> Option<Pixels> {
        self.with_tops()
            .enumerate()
            .find_map(|(index, (top, row))| {
                let rooms = row.rooms_for_first_lines(self.kept_below(index, kept_below));
                Some(top + rooms.reduce(Pixels::min)?)
            })
    }

    fn room_for_every_line(&self) -> Option<Pixels> {
        if self.look.grid.is_visible {
            return Some(self.height());
        }
        self.with_tops()
            .filter_map(|(top, row)| Some(top + row.room_for_every_line()?))
            .reduce(Pixels::max)
    }

    fn holds_tall_picture_that_ends_in(&self, room: &Range<Pixels>) -> bool {
        self.with_tops()
            .any(|(top, row)| row.holds_tall_picture_that_ends_in(&room_below(top, room)))
    }
}

impl Row {
    pub(super) fn of(mut cells: Vec<Cell>, space_above: Pixels, space_below: Pixels) -> Row {
        let shared_baseline = cells
            .iter()
            .filter(|cell| cell.vertical_align == CellVerticalAlign::Baseline)
            .map(Cell::baseline)
            .reduce(Pixels::max);
        for cell in &mut cells {
            if cell.vertical_align == CellVerticalAlign::Baseline {
                cell.space_to_shared_baseline =
                    shared_baseline.map_or(Pixels::ZERO, |shared| shared - cell.baseline());
            }
        }
        let height = cells
            .iter()
            .map(|cell| cell.space_to_shared_baseline + cell.height())
            .fold(Pixels::ZERO, Pixels::max);
        let lowest_content = cells
            .iter()
            .map(|cell| height - cell.insets.bottom)
            .fold(Pixels::ZERO, Pixels::max);
        Row {
            cells,
            height,
            space_above,
            space_below,
            baseline: shared_baseline.unwrap_or(lowest_content),
        }
    }

    pub(super) fn is_only_space(&self) -> bool {
        !self.is_solid() && !self.holds_page_break()
    }

    fn is_solid(&self) -> bool {
        self.cells
            .iter()
            .flat_map(|cell| &cell.stack.items)
            .any(Item::is_solid)
    }

    pub(super) fn room_when_whole(&self, kept_below: Option<Pixels>) -> Option<Pixels> {
        if self.holds_page_break() {
            return None;
        }
        match kept_below {
            Some(_) => Some(self.height),
            None => self.room_for_every_line(),
        }
    }

    pub(super) fn rooms_for_first_lines(
        &self,
        kept_below: Option<Pixels>,
    ) -> impl Iterator<Item = Pixels> {
        self.cells.iter().filter_map(move |cell| {
            let kept_below = cell.kept_below_lines(kept_below);
            Some(cell.insets.top + cell.stack.room_for_first_line(kept_below)?)
        })
    }

    pub(super) fn holds_tall_picture_that_ends_in(&self, room: &Range<Pixels>) -> bool {
        self.cells.iter().any(|cell| {
            let room = room_below(cell.insets.top, room);
            cell.stack.holds_tall_picture_that_ends_in(&room)
        })
    }

    fn room_for_every_line(&self) -> Option<Pixels> {
        self.cells
            .iter()
            .filter_map(|cell| {
                Some(cell.top_of_lines(self.height) + cell.stack.room_for_every_line()?)
            })
            .reduce(Pixels::max)
    }

    fn holds_page_break(&self) -> bool {
        self.cells.iter().any(|cell| cell.stack.holds_page_break())
    }
}

impl Cell {
    pub(super) fn of(
        stack: Stack,
        insets: Sides<Pixels>,
        vertical_align: CellVerticalAlign,
    ) -> Cell {
        Cell {
            stack,
            insets,
            vertical_align,
            space_to_shared_baseline: Pixels::ZERO,
        }
    }

    pub(super) fn top_of_lines(&self, row_height: Pixels) -> Pixels {
        let room_beside = row_height - self.height();
        self.insets.top
            + match self.vertical_align {
                CellVerticalAlign::Top | CellVerticalAlign::Baseline => {
                    self.space_to_shared_baseline
                }
                CellVerticalAlign::Middle => room_beside / 2.0,
                CellVerticalAlign::Bottom => room_beside,
            }
    }

    pub(super) fn kept_below_lines(&self, kept_below: Option<Pixels>) -> Option<Pixels> {
        kept_below.map(|kept_below| self.insets.bottom + kept_below)
    }

    fn height(&self) -> Pixels {
        self.insets.top + self.stack.height + self.insets.bottom
    }

    fn baseline(&self) -> Pixels {
        self.insets.top + self.stack.baseline()
    }
}

impl Item {
    fn is_solid(&self) -> bool {
        match self {
            Item::Line(_) | Item::BlockPicture(_) | Item::Rule { .. } => true,
            Item::Table(rows) => rows.is_solid(),
            Item::Space(_) | Item::PageBreak | Item::Beside(_) => false,
        }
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
            Item::Table(rows) => rows.holds_page_break(),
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
                Item::Table(rows) => Some(top + rows.baseline()?),
                Item::Space(_)
                | Item::PageBreak
                | Item::BlockPicture(_)
                | Item::Beside(_)
                | Item::Rule { .. } => None,
            })
            .unwrap_or(self.height)
    }

    fn room_for_first_line(&self, kept_below: Option<Pixels>) -> Option<Pixels> {
        let kept_below_item = kept_below_each_of(&self.items, kept_below);
        self.items_before_page_break()
            .enumerate()
            .find_map(|(index, (top, item))| match item {
                Item::Line(_) | Item::BlockPicture(_) | Item::Rule { .. } => {
                    let kept_below = kept_below_item(index).unwrap_or(Pixels::ZERO);
                    Some(top + item.height() + kept_below)
                }
                Item::Table(rows) => Some(top + rows.room_for_first_line(kept_below_item(index))?),
                Item::Space(_) | Item::PageBreak | Item::Beside(_) => None,
            })
    }

    fn room_for_every_line(&self) -> Option<Pixels> {
        self.items_with_tops()
            .filter_map(|(top, item)| match item {
                Item::Line(_) | Item::BlockPicture(_) | Item::Rule { .. } => {
                    Some(top + item.height())
                }
                Item::Table(rows) => Some(top + rows.room_for_every_line()?),
                Item::Space(_) | Item::PageBreak | Item::Beside(_) => None,
            })
            .reduce(Pixels::max)
    }

    fn holds_tall_picture_that_ends_in(&self, room: &Range<Pixels>) -> bool {
        self.items_before_page_break().any(|(top, item)| {
            let room = room_below(top, room);
            match item {
                Item::Line(line) | Item::BlockPicture(line) => {
                    holds_tall_picture(line) && room.contains(&line.height)
                }
                Item::Table(rows) => rows.holds_tall_picture_that_ends_in(&room),
                Item::Space(_) | Item::PageBreak | Item::Beside(_) | Item::Rule { .. } => false,
            }
        })
    }
}

pub(super) fn kept_below_each_of(
    items: &[Item],
    kept_below: Option<Pixels>,
) -> impl Fn(usize) -> Option<Pixels> + use<> {
    let last_solid = items.iter().rposition(Item::is_solid);
    let after_last_solid = &items[last_solid.map_or(items.len(), |last| last + 1)..];
    let ends_its_page = after_last_solid
        .iter()
        .any(|item| matches!(item, Item::PageBreak));
    let kept_below = kept_below.filter(|_| !ends_its_page).map(|kept_below| {
        after_last_solid
            .iter()
            .fold(kept_below, |sum, item| sum + item.height())
    });
    move |index| kept_below.filter(|_| last_solid == Some(index))
}

fn room_below(top: Pixels, room: &Range<Pixels>) -> Range<Pixels> {
    room.start - top..room.end - top
}

fn holds_tall_picture(line: &Line) -> bool {
    line.pictures
        .iter()
        .any(|picture| picture.height > line.text_height)
}
