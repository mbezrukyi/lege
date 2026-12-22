use std::ops::Range;

use super::{PagePoint, PagesInWork, Position, ROUNDING_ERROR, fits};
use crate::Pixels;
use crate::pages::Page;
use crate::pages::table_look::{RowSlice, Slice, TableLook};
use crate::pages::table_rows::{Cell, Row, Rows};

struct TableInWork {
    look: TableLook,
    kept_below_rows: Vec<Option<Pixels>>,
    spanning_cells: Vec<SpanningCell>,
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
struct PageLengths {
    grounds: usize,
    borders: usize,
    lines: usize,
    horizontal_rules: usize,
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
}

impl PageLengths {
    fn of(page: &Page) -> PageLengths {
        PageLengths {
            grounds: page.grounds.len(),
            borders: page.borders.len(),
            lines: page.lines.len(),
            horizontal_rules: page.horizontal_rules.len(),
        }
    }
}

impl PagesInWork<'_> {
    pub(super) fn place_rows(
        &mut self,
        rows: Rows,
        start: Position,
        kept_below: Option<Pixels>,
    ) -> Position {
        let page_height = self.geometry.page_height();
        let is_visible = rows.look.grid.is_visible;
        let space_below = rows.rows.last().map_or(Pixels::ZERO, |row| row.space_below);
        let mut table = TableInWork {
            kept_below_rows: rows.kept_below_rows(kept_below),
            look: rows.look,
            spanning_cells: Vec::new(),
            slices: Vec::new(),
        };
        let mut position = start;
        for (index, row) in rows.rows.into_iter().enumerate() {
            position = self.place_row(row, index, position, &mut table);
            if is_visible {
                position.use_space_before(page_height);
            }
        }
        position.space_before += space_below;
        if is_visible {
            position.use_space_before(page_height);
            self.draw(&table.look, &table.slices);
        }
        position
    }

    fn place_row(
        &mut self,
        row: Row,
        index: usize,
        end_above: Position,
        table: &mut TableInWork,
    ) -> Position {
        let start = self.start_of_row(&row, index, end_above, table);
        let ending_cells = table.take_cells_that_end_in(index);
        let ending_cells_end = ending_cells
            .iter()
            .map(|spanning_cell| spanning_cell.end)
            .reduce(Position::later);
        let (top, end) = if row.is_only_space(table.kept_below_rows[index]) {
            let top = start.after_space(space_above(&row, index, &start));
            (top, top.after_space(row.height))
        } else {
            self.place_cells(row, index, start, ending_cells_end, table)
        };
        let end = ending_cells_end.map_or(end, |cells_end| end.later(cells_end));
        for spanning_cell in &ending_cells {
            self.align(spanning_cell, &end);
        }
        let page_edges = self.geometry.page_edges();
        table
            .slices
            .extend(slices_between(index, &top, &end, &page_edges));
        end
    }

    fn start_of_row(
        &mut self,
        row: &Row,
        index: usize,
        end_above: Position,
        table: &TableInWork,
    ) -> Position {
        let mut start = end_above;
        if index > 0 {
            start.space_before += table.look.grid.gap_between_rows;
        }
        if !start.is_on_page {
            return start;
        }
        let kept_below_rows = &table.kept_below_rows;
        let page_height = self.geometry.page_height();
        let space_above = space_above(row, index, &start);
        let bottom = start.next_top() + space_above + row.height;
        let room = start.room_on_page(page_height) - space_above;
        let room_on_next_page = page_height - row.space_above;
        let did_picture_above_leave =
            table.did_picture_leave(start.page, &(end_above.next_top()..bottom));
        let has_picture_for_next_page =
            row.has_tall_picture_for_next_page(room, room_on_next_page, kept_below_rows);
        if has_picture_for_next_page {
            self.points_left_by_pictures.push(start.point());
        }
        let does_part_fit = row.is_only_space(kept_below_rows[index])
            || row.whole_in(room, kept_below_rows[index]).is_some()
            || row
                .rooms_for_first_lines(kept_below_rows)
                .any(|needed| fits(needed, room));
        if did_picture_above_leave || has_picture_for_next_page || !does_part_fit {
            start.go_to_next_page();
        }
        start
    }

    fn place_cells(
        &mut self,
        mut row: Row,
        index: usize,
        mut start: Position,
        ending_cells_end: Option<Position>,
        table: &mut TableInWork,
    ) -> (Position, Position) {
        let page_height = self.geometry.page_height();
        let kept_below = table.kept_below_rows[index];
        let space_above = space_above(&row, index, &start);
        if let Some(end) = ending_cells_end.filter(|end| end.page == start.page) {
            row.make_room_for(end.next_top() - start.next_top() - space_above);
        }
        let does_cell_above_go_on = ending_cells_end.is_some_and(|end| end.page > start.page);
        let whole_row = row
            .whole_in(start.room_on_page(page_height) - space_above, kept_below)
            .filter(|_| !does_cell_above_go_on);
        let needed = whole_row
            .iter()
            .map(|whole_row| whole_row.room_for_lines + kept_below.unwrap_or(Pixels::ZERO))
            .chain(row.rooms_for_first_lines(&table.kept_below_rows))
            .fold(Pixels::ZERO, Pixels::max);
        start.keep_space_that_fits_above(space_above + needed, page_height);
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
            let height_on_pages_before = page_height * (end.page - top.page) as f32;
            let height_passed = height_on_pages_before + end.next_top() - top.next_top();
            let height_left = row.height - height_passed.max(row.least_height);
            let room_below = end.room_on_page(page_height) - kept_below.unwrap_or(Pixels::ZERO);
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

    fn align(&mut self, spanning_cell: &SpanningCell, area_end: &Position) {
        let SpanningCell { cell, start, .. } = spanning_cell;
        if start.page != area_end.page {
            return;
        }
        let area_end = area_end.next_top().min(self.geometry.page_height());
        let distance = cell.lines_top(area_end - start.next_top()) - cell.insets.top;
        if let Some(page) = self.pages.get_mut(start.page) {
            move_down(page, &spanning_cell.on_first_page, distance);
        }
    }

    pub(super) fn put_rows(&mut self, rows: Rows, page: usize, table_top: Pixels) {
        let tops: Vec<Pixels> = rows.with_tops().map(|(top, _)| table_top + top).collect();
        let heights: Vec<Pixels> = rows
            .cells()
            .map(|cell| rows.height_of(&cell.rows))
            .collect();
        if rows.look.grid.is_visible {
            let slices: Vec<RowSlice> = rows
                .rows
                .iter()
                .zip(&tops)
                .enumerate()
                .map(|(index, (row, top))| RowSlice {
                    row: index,
                    page,
                    slice: Slice::whole(*top, row.height),
                })
                .collect();
            self.draw(&rows.look, &slices);
        }
        let cells = rows.rows.into_iter().flat_map(|row| row.cells);
        for (cell, height) in cells.zip(heights) {
            let top = tops[cell.rows.start];
            self.put_cell(cell, page, top, height);
        }
    }

    fn put_cell(&mut self, cell: Cell, page: usize, area_top: Pixels, area_height: Pixels) {
        let lines_top = area_top + cell.lines_top(area_height);
        self.put_items(cell.stack.items, page, lines_top);
    }

    fn draw(&mut self, look: &TableLook, slices: &[RowSlice]) {
        let page_edges = self.geometry.page_edges();
        for rows_on_page in slices.chunk_by(|one, next| one.page == next.page) {
            let page = rows_on_page[0].page;
            self.add_pages_up_to(page);
            look.draw_on(&mut self.pages[page], rows_on_page, &page_edges);
        }
    }

    fn lengths_of(&self, page: usize) -> PageLengths {
        self.pages
            .get(page)
            .map_or(PageLengths::default(), PageLengths::of)
    }
}

fn space_above(row: &Row, index: usize, start: &Position) -> Pixels {
    match index > 0 && start.is_on_page {
        true => Pixels::ZERO,
        false => row.space_above,
    }
}

fn slices_between(
    row: usize,
    top: &Position,
    end: &Position,
    page_edges: &Range<Pixels>,
) -> impl Iterator<Item = RowSlice> {
    let (top, end) = (top.point(), end.point());
    let page_edges = page_edges.clone();
    (top.page..=end.page).map(move |page| {
        let is_cut_above = page > top.page;
        let is_cut_below = page < end.page;
        RowSlice {
            row,
            page,
            slice: Slice {
                top: match is_cut_above {
                    true => page_edges.start,
                    false => page_edges.start + top.top,
                },
                bottom: match is_cut_below {
                    true => page_edges.end,
                    false => page_edges.end.min(page_edges.start + end.top),
                },
                is_cut_above,
                is_cut_below,
            },
        }
    })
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
    for horizontal_rule in &mut page.horizontal_rules[start.horizontal_rules..end.horizontal_rules]
    {
        horizontal_rule.vertical_centre += distance;
    }
}
