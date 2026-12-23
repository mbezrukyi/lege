use std::ops::Range;
use std::rc::Rc;

use super::{BlockStart, PagePoint, PagesInWork, Position, ROUNDING_ERROR, Room, fits};
use crate::Pixels;
use crate::pages::Page;
use crate::pages::table_look::{RowSlice, Slice, TableDrawing, TableLook};
use crate::pages::table_repeats::{RepeatedRows, Repeats};
use crate::pages::table_rows::{Cell, Row, Rows};

pub(super) struct PlacedTable {
    pub(super) first_page: usize,
    pub(super) end: Position,
}

struct TableInWork {
    look: TableLook,
    first_row: usize,
    kept_below_rows: Vec<Option<Pixels>>,
    spanning_cells: Vec<SpanningCell>,
    slices: Vec<RowSlice>,
}

#[derive(Clone)]
struct DrawnRepeat {
    page: Page,
    slices: Vec<RowSlice>,
}

struct SpanningCell {
    cell: Cell,
    start: Position,
    end: Position,
    on_first_page: Range<PageLengths>,
    points_left_by_pictures: Vec<PagePoint>,
}

#[derive(Clone, Copy, Default)]
pub(super) struct PageLengths {
    pub(super) grounds: usize,
    borders: usize,
    lines: usize,
}

impl TableInWork {
    fn did_picture_leave(&self, page: usize, heights: &Range<Pixels>) -> bool {
        self.spanning_cells
            .iter()
            .flat_map(|spanning_cell| &spanning_cell.points_left_by_pictures)
            .filter(|point| point.page == page)
            .map(|point| point.top + ROUNDING_ERROR)
            .any(|top| heights.start <= top && top < heights.end)
    }

    fn take_cells_that_end_in(&mut self, row: usize) -> Vec<SpanningCell> {
        self.spanning_cells
            .extract_if(.., |spanning_cell| spanning_cell.cell.rows.end == row + 1)
            .collect()
    }

    fn space_above(&self, row: &Row, index: usize, start: &Position) -> Pixels {
        match index > self.first_row && start.is_on_page {
            true => Pixels::ZERO,
            false => row.space_above,
        }
    }
}

impl DrawnRepeat {
    fn lowered_by(&self, distance: Pixels) -> DrawnRepeat {
        let mut lowered = self.clone();
        let everything = PageLengths::default()..PageLengths::of(&lowered.page);
        move_down(&mut lowered.page, &everything, distance);
        for RowSlice { slice, .. } in &mut lowered.slices {
            slice.top += distance;
            slice.bottom += distance;
        }
        lowered
    }

    fn add_to(self, page: &mut Page) {
        page.grounds.extend(self.page.grounds);
        page.borders.extend(self.page.borders);
        page.repeated_lines.extend(self.page.lines);
    }
}

impl PageLengths {
    fn of(page: &Page) -> PageLengths {
        PageLengths {
            grounds: page.grounds.len(),
            borders: page.borders.len(),
            lines: page.lines.len(),
        }
    }
}

impl PagesInWork<'_> {
    pub(super) fn place_rows(
        &mut self,
        rows: Rows,
        start: Position,
        kept_below: Option<Pixels>,
    ) -> PlacedTable {
        let room_around = self.room;
        let kept_below_rows = rows.kept_below_rows(kept_below);
        let rows_between_repeats = rows.rows_between_repeats();
        let space_below_table = rows.rows.last().map_or(Pixels::ZERO, |row| row.space_below);
        let Rows {
            rows: mut head_rows,
            look,
            repeats,
            ..
        } = rows;
        let foot_rows = head_rows.split_off(rows_between_repeats.end);
        let rows = head_rows.split_off(rows_between_repeats.start);
        let mut table = TableInWork {
            look,
            first_row: rows_between_repeats.start,
            kept_below_rows,
            spanning_cells: Vec::new(),
            slices: Vec::new(),
        };
        self.room = Room {
            top: room_around.top + repeats.room_above_rows(),
            bottom: room_around.bottom - repeats.room_below_rows(),
        };
        let table_start = self.start_at(start.point());
        let mut position = start;
        if let Some(head) = &repeats.head {
            position = self.place_head(head_rows, head, &rows, position, room_around, &mut table);
        }
        let mut space_below_rows = Pixels::ZERO;
        for (index, row) in rows_between_repeats.zip(rows) {
            space_below_rows = row.space_below;
            position = self.place_row(row, index, position, &mut table);
        }
        if let Some(foot) = &repeats.foot {
            position.space_before += space_below_rows;
            position = self.place_foot(foot_rows, foot, position, &mut table);
        }
        let rows_room = std::mem::replace(&mut self.room, room_around);
        let first_page = table
            .slices
            .first()
            .map_or(position.page, |first| first.page);
        position.is_on_page |= repeats.head.is_some() && position.page == first_page;
        if !position.is_on_page && position.page > first_page {
            position.leave_room_above(repeats.room_above_rows());
        }
        let end_page = position.page + usize::from(position.is_on_page);
        self.draw_table(
            &table,
            &repeats,
            table_start,
            first_page..end_page,
            rows_room,
        );
        position.space_before += space_below_table;
        if table.look.grid.is_visible {
            position.use_space_before(self.room);
        }
        PlacedTable {
            first_page,
            end: position,
        }
    }

    fn place_head(
        &mut self,
        rows: Vec<Row>,
        head: &RepeatedRows,
        rows_below: &[Row],
        mut start: Position,
        room_around: Room,
        table: &mut TableInWork,
    ) -> Position {
        let TableInWork {
            look,
            first_row,
            kept_below_rows,
            ..
        } = &*table;
        let space_above = rows.first().map_or(Pixels::ZERO, |row| row.space_above);
        let empty_row_count = rows_below
            .iter()
            .zip(&kept_below_rows[*first_row..])
            .take_while(|(row, kept_below)| row.is_only_space(**kept_below))
            .count();
        let (empty_rows, rows_below) = rows_below.split_at(empty_row_count);
        let room_above_row = empty_rows.iter().fold(
            space_above + head.height + head.space_below,
            |room, empty_row| room + empty_row.height + look.grid.gap_between_rows,
        );
        let index = first_row + empty_row_count;
        let row_below = rows_below.first();
        let does_table_leave_page = start.is_on_page
            && match row_below {
                Some(row) => {
                    let row_top = start.after_space(room_above_row + row.space_above);
                    self.does_row_leave_page(row, index, &row_top, start.point(), kept_below_rows)
                }
                None => !fits(room_above_row, start.room_on_page(self.room)),
            };
        if does_table_leave_page {
            start.go_to_next_page(room_around);
        }
        let room_for_row = row_below.map_or(Pixels::ZERO, |row| {
            let room = start.room_on_page(self.room) - room_above_row - row.space_above;
            let whole_row = row.whole_in(room, kept_below_rows[index]);
            row.space_above + row.room_needed_at_start(whole_row.as_ref(), index, kept_below_rows)
        });
        start.keep_space_that_fits_above(room_above_row + room_for_row, self.room);
        self.settle_waiting_blocks(&mut start);
        let top = start.next_top() + space_above;
        self.put_repeated_rows(rows, head, start.page, top, table);
        start.under_head(top + head.height + head.space_below)
    }

    fn place_foot(
        &mut self,
        rows: Vec<Row>,
        foot: &RepeatedRows,
        mut end_above: Position,
        table: &mut TableInWork,
    ) -> Position {
        end_above.use_space_before(self.room);
        let top = end_above.next_top() + foot.space_above;
        self.put_repeated_rows(rows, foot, end_above.page, top, table);
        Position {
            used: top + foot.height,
            ..end_above
        }
    }

    fn put_repeated_rows(
        &mut self,
        rows: Vec<Row>,
        repeated: &RepeatedRows,
        page: usize,
        top: Pixels,
        table: &mut TableInWork,
    ) {
        self.add_pages_up_to(page);
        let slices = repeated.slices_at(
            page,
            self.geometry.first_row_top + top,
            table.look.grid.gap_between_rows,
        );
        self.put_cells(rows, &slices);
        table.slices.extend(slices);
    }

    fn place_row(
        &mut self,
        row: Row,
        index: usize,
        end_above: Position,
        table: &mut TableInWork,
    ) -> Position {
        let room_with_border_below = Room {
            bottom: self.room.bottom - row.space_below.min(Pixels::ZERO),
            ..self.room
        };
        let start = self.row_start(&row, index, end_above, table);
        let ending_cells = table.take_cells_that_end_in(index);
        let ending_cells_end = ending_cells
            .iter()
            .map(|spanning_cell| spanning_cell.end)
            .reduce(Position::later);
        let (top, end) = if row.is_only_space(table.kept_below_rows[index]) {
            let top = start.after_space(table.space_above(&row, index, &start));
            (top, top.after_space(row.height))
        } else {
            self.place_cells(row, index, start, ending_cells_end, table)
        };
        let mut end = ending_cells_end.map_or(end, |cells_end| end.later(cells_end));
        let bottom = end.next_top().min(room_with_border_below.bottom);
        for spanning_cell in &ending_cells {
            self.align(spanning_cell, end.page, bottom);
        }
        table
            .slices
            .extend(self.slices_between(index, &top, end.page, bottom));
        if table.look.grid.is_visible {
            end.use_space_before(room_with_border_below);
        }
        end
    }

    fn row_start(
        &mut self,
        row: &Row,
        index: usize,
        end_above: Position,
        table: &TableInWork,
    ) -> Position {
        let mut start = end_above;
        if index > table.first_row {
            start.space_before += table.look.grid.gap_between_rows;
        }
        if !start.is_on_page {
            return start;
        }
        let row_top = start.after_space(table.space_above(row, index, &start));
        let bottom = row_top.next_top() + row.height;
        let did_picture_above_leave =
            table.did_picture_leave(start.page, &(end_above.next_top()..bottom));
        let does_row_leave_page =
            self.does_row_leave_page(row, index, &row_top, start.point(), &table.kept_below_rows);
        if did_picture_above_leave || does_row_leave_page {
            start.go_to_next_page(self.room);
        }
        start
    }

    fn does_row_leave_page(
        &mut self,
        row: &Row,
        index: usize,
        row_top: &Position,
        left_point: PagePoint,
        kept_below_rows: &[Option<Pixels>],
    ) -> bool {
        let room = row_top.room_on_page(self.room);
        let room_on_next_page = self.room.height() - row.space_above;
        let has_picture_for_next_page =
            row.has_tall_picture_for_next_page(room, room_on_next_page, kept_below_rows);
        if has_picture_for_next_page {
            self.points_left_by_pictures.push(left_point);
        }
        let does_part_fit = row.is_only_space(kept_below_rows[index])
            || match row.room_for_first_parts(kept_below_rows) {
                Some(needed) => fits(needed, room),
                None => row.whole_in(room, kept_below_rows[index]).is_some(),
            };
        has_picture_for_next_page || !does_part_fit
    }

    fn place_cells(
        &mut self,
        mut row: Row,
        index: usize,
        mut start: Position,
        ending_cells_end: Option<Position>,
        table: &mut TableInWork,
    ) -> (Position, Position) {
        let kept_below = table.kept_below_rows[index];
        let space_above = table.space_above(&row, index, &start);
        if let Some(end) = ending_cells_end.filter(|end| end.page == start.page) {
            row.make_room_for(end.next_top() - start.next_top() - space_above);
        }
        let does_cell_above_go_on = ending_cells_end.is_some_and(|end| end.page > start.page);
        let whole_row = row
            .whole_in(start.room_on_page(self.room) - space_above, kept_below)
            .filter(|_| !does_cell_above_go_on);
        let needed = row.room_needed_at_start(whole_row.as_ref(), index, &table.kept_below_rows);
        start.keep_space_that_fits_above(space_above + needed, self.room);
        self.settle_waiting_blocks(&mut start);
        let top = start.after_space(space_above);
        let mut end = top;
        if let Some(whole_row) = &whole_row {
            self.take_room(whole_row.room_for_lines, kept_below, &mut end);
            end.space_before = whole_row.height - whole_row.room_for_lines;
        }
        for cell in row.cells {
            if cell.is_over_rows() {
                let spanning_cell = self.place_spanning_cell(cell, top, &table.kept_below_rows);
                table.spanning_cells.push(spanning_cell);
            } else if let Some(whole_row) = &whole_row {
                let area_top = self.geometry.first_row_top + top.next_top();
                self.put_cell(cell, top.page, area_top, whole_row.height);
            } else {
                let (_, cell_end) = self.place_cell(cell, top, &table.kept_below_rows);
                end = end.later(cell_end);
            }
        }
        if whole_row.is_none() {
            let height_on_pages_before = self.room.height() * (end.page - top.page) as f32;
            let height_passed = height_on_pages_before + end.next_top() - top.next_top();
            let height_left = row.height - height_passed.max(row.least_height);
            let room_below = end.room_on_page(self.room) - kept_below.unwrap_or(Pixels::ZERO);
            end = end.after_space(height_left.min(room_below).max(Pixels::ZERO));
        }
        (top, end)
    }

    fn place_spanning_cell(
        &mut self,
        cell: Cell,
        start: Position,
        kept_below_rows: &[Option<Pixels>],
    ) -> SpanningCell {
        let lengths_before = self.lengths_of(start.page);
        let point_count_before = self.points_left_by_pictures.len();
        let (cell, end) = self.place_cell(cell, start, kept_below_rows);
        SpanningCell {
            cell,
            start,
            end,
            on_first_page: lengths_before..self.lengths_of(start.page),
            points_left_by_pictures: self.points_left_by_pictures[point_count_before..].to_vec(),
        }
    }

    fn place_cell(
        &mut self,
        mut cell: Cell,
        start: Position,
        kept_below_rows: &[Option<Pixels>],
    ) -> (Cell, Position) {
        let items = std::mem::take(&mut cell.stack.items);
        let kept_below = cell.kept_below_lines(kept_below_rows);
        let end = self
            .place(items, start.inside_cell(cell.insets.top), kept_below)
            .after_space(cell.insets.bottom);
        (cell, end)
    }

    fn align(&mut self, spanning_cell: &SpanningCell, end_page: usize, area_bottom: Pixels) {
        let SpanningCell { cell, start, .. } = spanning_cell;
        if start.page != end_page {
            return;
        }
        let distance = cell.lines_top(area_bottom - start.next_top()) - cell.insets.top;
        if start.page < self.pages.len() {
            move_down(
                self.page_mut(start.page),
                &spanning_cell.on_first_page,
                distance,
            );
        }
    }

    pub(super) fn put_rows(&mut self, rows: Rows, page: usize, table_top: Pixels) {
        let slices: Vec<RowSlice> = rows
            .with_tops()
            .enumerate()
            .map(|(index, (top, row))| RowSlice {
                row: index,
                page,
                slice: Slice::whole(table_top + top, row.height),
                is_repeat: false,
            })
            .collect();
        if rows.look.grid.is_visible {
            let edges = self.edges_of(self.room);
            let table_drawing = TableDrawing {
                drawing: self.next_drawing(),
                grounds_below: self.pages[page].grounds.len(),
            };
            rows.look
                .draw_on(self.page_mut(page), &slices, &edges, table_drawing);
        }
        self.put_cells(rows.rows, &slices);
    }

    fn put_cells(&mut self, rows: Vec<Row>, slices: &[RowSlice]) {
        let first_row = slices.first().map_or(0, |first| first.row);
        for cell in rows.into_iter().flat_map(|row| row.cells) {
            let spanned = &slices[cell.rows.start - first_row..cell.rows.end - first_row];
            if let (Some(first), Some(last)) = (spanned.first(), spanned.last()) {
                let height = last.slice.bottom - first.slice.top;
                self.put_cell(cell, first.page, first.slice.top, height);
            }
        }
    }

    fn put_cell(&mut self, cell: Cell, page: usize, area_top: Pixels, area_height: Pixels) {
        let lines_top = area_top + cell.lines_top(area_height);
        self.put_items(cell.stack.items, page, lines_top);
    }

    fn draw_table(
        &mut self,
        table: &TableInWork,
        repeats: &Repeats,
        start: BlockStart,
        pages: Range<usize>,
        rows_room: Room,
    ) {
        let drawing = self.next_drawing();
        let look = &table.look;
        let edges = self.edges_of(self.room);
        let rows_bottom = self.edges_of(rows_room).end;
        let drawn = |repeated: &'_ Option<RepeatedRows>| {
            let repeated = repeated.as_ref().filter(|_| pages.len() > 1)?;
            Some(self.drawn_apart(repeated, look.grid.gap_between_rows))
        };
        let (head, foot) = (drawn(&repeats.head), drawn(&repeats.foot));
        for rows_on_page in table
            .slices
            .chunk_by(|above, below| above.page == below.page)
        {
            let last = rows_on_page[rows_on_page.len() - 1];
            self.add_pages_up_to(last.page);
            let page = self.page_mut(last.page);
            let head_on_page = head
                .as_ref()
                .filter(|_| pages.start < last.page && last.page < pages.end)
                .map(|head| head.lowered_by(edges.start));
            let foot_on_page = foot
                .as_ref()
                .filter(|_| last.page + 1 < pages.end)
                .map(|foot| {
                    let space_below = match last.slice.is_cut_below {
                        true => Pixels::ZERO,
                        false => repeats.space_below(last.row, &look.grid),
                    };
                    let bottom = (last.slice.bottom + space_below).max(look.lines_bottom_on(page));
                    foot.lowered_by(bottom.min(rows_bottom))
                });
            if look.grid.is_visible {
                let head_slices = slices_of(head_on_page.as_ref());
                let foot_slices = slices_of(foot_on_page.as_ref());
                let slices = [head_slices, rows_on_page, foot_slices].concat();
                let table_drawing = TableDrawing {
                    drawing,
                    grounds_below: start.grounds_below_on(last.page),
                };
                look.draw_on(page, &slices, &edges, table_drawing);
            }
            for repeat in head_on_page.into_iter().chain(foot_on_page) {
                repeat.add_to(page);
            }
        }
    }

    fn drawn_apart(&self, repeated: &RepeatedRows, gap: Pixels) -> DrawnRepeat {
        let mut apart = PagesInWork::with(self.geometry);
        apart.add_pages_up_to(0);
        let slices: Vec<RowSlice> = repeated
            .slices_at(0, repeated.space_above, gap)
            .into_iter()
            .map(|row_slice| RowSlice {
                is_repeat: true,
                ..row_slice
            })
            .collect();
        apart.put_cells(repeated.copied_rows(), &slices);
        DrawnRepeat {
            page: Rc::unwrap_or_clone(apart.pages.swap_remove(0)),
            slices,
        }
    }

    fn slices_between(
        &self,
        row: usize,
        top: &Position,
        end_page: usize,
        bottom: Pixels,
    ) -> impl Iterator<Item = RowSlice> + use<> {
        let bottom = PagePoint {
            page: end_page,
            top: bottom,
        };
        self.page_slices(top.point(), bottom)
            .map(move |(page, slice)| RowSlice {
                row,
                page,
                slice,
                is_repeat: false,
            })
    }

    pub(super) fn lengths_of(&self, page: usize) -> PageLengths {
        self.pages
            .get(page)
            .map_or(PageLengths::default(), |page| PageLengths::of(page))
    }
}

fn slices_of(repeat: Option<&DrawnRepeat>) -> &[RowSlice] {
    repeat.map_or(&[], |repeat| &repeat.slices)
}

fn move_down(page: &mut Page, part: &Range<PageLengths>, distance: Pixels) {
    let Range { start, end } = part;
    for ground in &mut page.grounds[start.grounds..end.grounds] {
        ground.top += distance;
    }
    for border in &mut page.borders[start.borders..end.borders] {
        border.top += distance;
    }
    for line in &mut page.lines[start.lines..end.lines] {
        line.move_down(distance);
    }
}
