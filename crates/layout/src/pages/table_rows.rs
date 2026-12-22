use std::ops::Range;

use content::{CellVerticalAlign, Sides};

use super::filling::fits;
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
    pub(super) least_height: Pixels,
    pub(super) space_above: Pixels,
    pub(super) space_below: Pixels,
    shared_baseline: Option<Pixels>,
}

pub(super) struct Cell {
    pub(super) rows: Range<usize>,
    pub(super) stack: Stack,
    pub(super) insets: Sides<Pixels>,
    vertical_align: CellVerticalAlign,
    space_to_shared_baseline: Pixels,
}

pub(super) struct WholeRow {
    pub(super) height: Pixels,
    pub(super) room_for_lines: Pixels,
}

struct TallPicture {
    top: Pixels,
    bottom: Pixels,
    kept_below: Pixels,
}

impl Rows {
    pub(super) fn of(rows: Vec<Row>, look: TableLook) -> Rows {
        let mut rows = Rows { rows, look };
        let mut spanning_cells: Vec<(Range<usize>, Pixels)> = rows
            .cells()
            .filter(|cell| cell.is_over_rows())
            .map(|cell| (cell.rows.clone(), cell.height_from_shared_baseline()))
            .collect();
        spanning_cells.sort_by_key(|(spanned_rows, _)| spanned_rows.len());
        for (spanned_rows, needed) in spanning_cells {
            let missing = needed - rows.height_of(&spanned_rows);
            if missing > Pixels::ZERO {
                make_room_for_spanning_cell(&mut rows.rows[spanned_rows], missing);
            }
        }
        rows
    }

    pub(super) fn height(&self) -> Pixels {
        self.with_tops().last().map_or(Pixels::ZERO, |(top, row)| {
            top + row.height + row.space_below
        })
    }

    pub(super) fn height_of(&self, rows: &Range<usize>) -> Pixels {
        let gaps_inside = self.look.grid.gap_between_rows * (rows.len() - 1) as f32;
        total_height(&self.rows[rows.clone()]) + gaps_inside
    }

    pub(super) fn stretch_to(&mut self, height: Pixels) {
        let missing = (height - self.height()).max(Pixels::ZERO);
        let rows_height = total_height(&self.rows);
        let even_share = missing / self.rows.len() as f32;
        for row in &mut self.rows {
            row.height += match rows_height > Pixels::ZERO {
                true => missing * (row.height / rows_height),
                false => even_share,
            };
        }
    }

    pub(super) fn kept_below_rows(&self, kept_below: Option<Pixels>) -> Vec<Option<Pixels>> {
        self.rows
            .iter()
            .enumerate()
            .map(|(index, row)| match kept_below {
                Some(kept_below) if index + 1 == self.rows.len() => {
                    Some(row.space_below + kept_below)
                }
                _ => self.look.grid.is_visible.then_some(row.space_below),
            })
            .collect()
    }

    pub(super) fn cells(&self) -> impl Iterator<Item = &Cell> {
        self.rows.iter().flat_map(|row| &row.cells)
    }

    pub(super) fn cells_mut(&mut self) -> impl Iterator<Item = &mut Cell> {
        self.rows.iter_mut().flat_map(|row| &mut row.cells)
    }

    pub(super) fn with_tops(&self) -> impl Iterator<Item = (Pixels, &Row)> {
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
        self.look.grid.is_visible || self.cells().any(|cell| cell.stack.is_solid())
    }

    fn holds_page_break(&self) -> bool {
        self.cells().any(|cell| cell.stack.holds_page_break())
    }

    fn baseline(&self) -> Option<Pixels> {
        self.with_tops()
            .next()
            .map(|(top, row)| top + row.baseline())
    }

    fn room_for_first_line(&self, kept_below: Option<Pixels>) -> Option<Pixels> {
        let kept_below_rows = self.kept_below_rows(kept_below);
        self.with_tops().find_map(|(top, row)| {
            let rooms = row.rooms_for_first_lines(&kept_below_rows);
            Some(top + rooms.reduce(Pixels::min)?)
        })
    }

    fn room_for_every_line(&self) -> Option<Pixels> {
        if self.look.grid.is_visible {
            return Some(self.height());
        }
        self.with_tops()
            .flat_map(|(top, row)| row.cells.iter().map(move |cell| (top, cell)))
            .filter_map(|(top, cell)| {
                Some(top + cell.room_for_every_line(self.height_of(&cell.rows))?)
            })
            .reduce(Pixels::max)
    }

    fn tall_pictures(&self, kept_below: Option<Pixels>) -> Vec<TallPicture> {
        let kept_below_rows = self.kept_below_rows(kept_below);
        self.with_tops()
            .flat_map(|(top, row)| {
                row.tall_pictures(&kept_below_rows)
                    .map(move |picture| picture.lower_by(top))
            })
            .collect()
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
            .filter(|cell| !cell.is_over_rows())
            .map(Cell::height_from_shared_baseline)
            .fold(Pixels::ZERO, Pixels::max);
        Row {
            cells,
            height,
            least_height: height,
            space_above,
            space_below,
            shared_baseline,
        }
    }

    pub(super) fn is_only_space(&self, kept_below: Option<Pixels>) -> bool {
        kept_below.is_none()
            && self
                .cells
                .iter()
                .all(|cell| !cell.stack.is_solid() && !cell.stack.holds_page_break())
    }

    pub(super) fn make_room_for(&mut self, height: Pixels) {
        self.height = self.height.max(height);
    }

    pub(super) fn whole_in(&self, room: Pixels, kept_below: Option<Pixels>) -> Option<WholeRow> {
        let mut cells = self.cells_that_end_here();
        if cells.any(|cell| cell.stack.holds_page_break()) {
            return None;
        }
        let room = room - kept_below.unwrap_or(Pixels::ZERO);
        [self.height, self.height.min(room).max(self.least_height)]
            .into_iter()
            .map(|height| WholeRow {
                height,
                room_for_lines: match kept_below {
                    Some(_) => height,
                    None => self.room_for_every_line(height),
                },
            })
            .find(|whole_row| fits(whole_row.room_for_lines, room))
    }

    pub(super) fn rooms_for_first_lines(
        &self,
        kept_below_rows: &[Option<Pixels>],
    ) -> impl Iterator<Item = Pixels> {
        self.cells.iter().filter_map(|cell| {
            let kept_below = cell.kept_below_lines(kept_below_rows);
            Some(cell.insets.top + cell.stack.room_for_first_line(kept_below)?)
        })
    }

    pub(super) fn has_tall_picture_for_next_page(
        &self,
        room: Pixels,
        room_on_next_page: Pixels,
        kept_below_rows: &[Option<Pixels>],
    ) -> bool {
        self.tall_pictures(kept_below_rows).any(|picture| {
            picture.top < self.height
                && !fits(picture.bottom + picture.kept_below, room)
                && fits(picture.bottom, room_on_next_page)
        })
    }

    fn cells_that_end_here(&self) -> impl Iterator<Item = &Cell> {
        self.cells.iter().filter(|cell| !cell.is_over_rows())
    }

    fn tall_pictures(
        &self,
        kept_below_rows: &[Option<Pixels>],
    ) -> impl Iterator<Item = TallPicture> {
        self.cells.iter().flat_map(|cell| {
            let top = cell.insets.top;
            cell.stack
                .tall_pictures(cell.kept_below_lines(kept_below_rows))
                .into_iter()
                .map(move |picture| picture.lower_by(top))
        })
    }

    fn room_for_every_line(&self, height: Pixels) -> Pixels {
        self.cells_that_end_here()
            .filter_map(|cell| cell.room_for_every_line(height))
            .fold(Pixels::ZERO, Pixels::max)
    }

    fn baseline(&self) -> Pixels {
        self.shared_baseline.unwrap_or_else(|| {
            self.cells
                .iter()
                .map(|cell| self.height - cell.insets.bottom)
                .reduce(Pixels::max)
                .unwrap_or(self.height)
        })
    }
}

impl Cell {
    pub(super) fn of(
        stack: Stack,
        rows: Range<usize>,
        insets: Sides<Pixels>,
        vertical_align: CellVerticalAlign,
    ) -> Cell {
        Cell {
            rows,
            stack,
            insets,
            vertical_align,
            space_to_shared_baseline: Pixels::ZERO,
        }
    }

    pub(super) fn is_over_rows(&self) -> bool {
        self.rows.len() > 1
    }

    pub(super) fn lines_top(&self, area_height: Pixels) -> Pixels {
        let room_beside = (area_height - self.height()).max(Pixels::ZERO);
        self.insets.top
            + match self.vertical_align {
                CellVerticalAlign::Top => Pixels::ZERO,
                CellVerticalAlign::Baseline => self.space_to_shared_baseline.min(room_beside),
                CellVerticalAlign::Middle => room_beside / 2.0,
                CellVerticalAlign::Bottom => room_beside,
            }
    }

    pub(super) fn kept_below_lines(&self, kept_below_rows: &[Option<Pixels>]) -> Option<Pixels> {
        kept_below_rows[self.rows.end - 1].map(|kept_below| self.insets.bottom + kept_below)
    }

    fn height(&self) -> Pixels {
        self.insets.top + self.stack.height + self.insets.bottom
    }

    fn height_from_shared_baseline(&self) -> Pixels {
        self.space_to_shared_baseline + self.height()
    }

    fn room_for_every_line(&self, area_height: Pixels) -> Option<Pixels> {
        Some(self.lines_top(area_height) + self.stack.room_for_every_line()?)
    }

    fn baseline(&self) -> Pixels {
        self.insets.top + self.stack.baseline()
    }
}

impl TallPicture {
    fn lower_by(self, distance: Pixels) -> TallPicture {
        TallPicture {
            top: self.top + distance,
            bottom: self.bottom + distance,
            ..self
        }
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
    fn is_solid(&self) -> bool {
        self.items.iter().any(Item::is_solid)
    }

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

    fn tall_pictures(&self, kept_below: Option<Pixels>) -> Vec<TallPicture> {
        let kept_below_item = kept_below_each_of(&self.items, kept_below);
        self.items_before_page_break()
            .enumerate()
            .flat_map(|(index, (top, item))| match item {
                Item::Line(line) | Item::BlockPicture(line) if line.holds_tall_picture() => {
                    vec![TallPicture {
                        top,
                        bottom: top + line.height,
                        kept_below: kept_below_item(index).unwrap_or(Pixels::ZERO),
                    }]
                }
                Item::Table(rows) => rows
                    .tall_pictures(kept_below_item(index))
                    .into_iter()
                    .map(|picture| picture.lower_by(top))
                    .collect(),
                Item::Line(_)
                | Item::BlockPicture(_)
                | Item::Space(_)
                | Item::PageBreak
                | Item::Beside(_)
                | Item::Rule { .. } => Vec::new(),
            })
            .collect()
    }
}

impl Line {
    pub(super) fn holds_tall_picture(&self) -> bool {
        self.pictures
            .iter()
            .any(|picture| picture.height > self.text_height)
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

fn make_room_for_spanning_cell(rows: &mut [Row], missing: Pixels) {
    let height = total_height(rows);
    let last = rows.len() - 1;
    for (index, row) in rows.iter_mut().enumerate() {
        let share = match height > Pixels::ZERO {
            true => missing * (row.height / height),
            false if index == last => missing,
            false => Pixels::ZERO,
        };
        row.height += share;
    }
}

fn total_height(rows: &[Row]) -> Pixels {
    rows.iter().fold(Pixels::ZERO, |sum, row| sum + row.height)
}
