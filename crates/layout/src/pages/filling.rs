use std::ops::Range;

use content::CharacterCount;

use super::table_look::{RowSlice, Slice, TableLook};
use super::table_rows::{Row, Rows, kept_below_each_of};
use super::{Geometry, HorizontalRule, Item, Line, Page, Stack};
use crate::Pixels;

const ROUNDING_ERROR: Pixels = Pixels(0.01);

#[derive(Clone, Copy)]
struct Position {
    page: usize,
    is_on_page: bool,
    used: Pixels,
    space_before: Pixels,
    last_line_top: Pixels,
}

struct CharacterRun {
    start: CharacterCount,
    page: usize,
}

struct PagesInWork<'a> {
    geometry: &'a Geometry,
    pages: Vec<Page>,
    runs: Vec<CharacterRun>,
}

pub(super) fn pages_of(stack: Stack, geometry: &Geometry) -> Vec<Page> {
    let mut in_work = PagesInWork {
        geometry,
        pages: Vec::new(),
        runs: Vec::new(),
    };
    in_work.place(stack.items, Position::CHAPTER_START, None);
    in_work.with_characters()
}

impl Position {
    const CHAPTER_START: Position = Position {
        page: 0,
        is_on_page: false,
        used: Pixels::ZERO,
        space_before: Pixels::ZERO,
        last_line_top: Pixels::ZERO,
    };

    fn go_to_next_page(&mut self) {
        if self.is_on_page {
            self.page += 1;
            self.is_on_page = false;
            self.used = Pixels::ZERO;
        }
        self.space_before = Pixels::ZERO;
    }

    fn room_on_page(&self, page_height: Pixels) -> Pixels {
        let used = match self.is_on_page {
            true => self.next_top(),
            false => Pixels::ZERO,
        };
        page_height - used + ROUNDING_ERROR
    }

    fn next_top(&self) -> Pixels {
        (self.used + self.space_before).max(Pixels::ZERO)
    }

    fn after_space(self, space: Pixels) -> Position {
        Position {
            space_before: self.next_top() + space - self.used,
            ..self
        }
    }

    fn inside_cell(self, inset: Pixels) -> Position {
        Position {
            used: self.next_top() + inset,
            space_before: Pixels::ZERO,
            ..self
        }
    }

    fn keep_space_that_fits_above(&mut self, height: Pixels, page_height: Pixels) {
        if !self.is_on_page && self.next_top() + height > self.room_on_page(page_height) {
            self.space_before = (page_height - height).max(Pixels::ZERO) - self.used;
        }
    }

    fn use_space_before(&mut self, page_height: Pixels) {
        self.is_on_page = true;
        self.used = self.next_top().min(page_height);
        self.space_before = Pixels::ZERO;
    }

    fn is_before(&self, other: &Position) -> bool {
        (self.page, self.next_top(), self.is_on_page)
            < (other.page, other.next_top(), other.is_on_page)
    }
}

impl PagesInWork<'_> {
    fn place(&mut self, items: Vec<Item>, start: Position, kept_below: Option<Pixels>) -> Position {
        let kept_below_item = kept_below_each_of(&items, kept_below);
        let mut position = start;
        for (index, item) in items.into_iter().enumerate() {
            let kept_below = kept_below_item(index);
            match item {
                Item::Space(space) => position.space_before += space,
                Item::PageBreak => position.go_to_next_page(),
                Item::Line(line) | Item::BlockPicture(line) => {
                    position.last_line_top = self.take_room(line.height, kept_below, &mut position);
                    self.put_line(line, position.page, position.last_line_top);
                }
                Item::Beside(line) => self.put_line(line, position.page, position.last_line_top),
                Item::Rule {
                    horizontal_rule,
                    height,
                } => {
                    let top = self.take_room(height, kept_below, &mut position);
                    self.put_rule(horizontal_rule, position.page, top);
                }
                Item::Table(rows) => position = self.place_rows(rows, position, kept_below),
            }
        }
        position
    }

    fn place_rows(&mut self, rows: Rows, start: Position, kept_below: Option<Pixels>) -> Position {
        let kept_below_rows: Vec<Option<Pixels>> = (0..rows.rows.len())
            .map(|row| rows.kept_below(row, kept_below))
            .collect();
        let Rows { rows, look } = rows;
        let mut position = start;
        let mut slices = Vec::new();
        let mut space_below = Pixels::ZERO;
        for ((index, row), kept_below) in rows.into_iter().enumerate().zip(kept_below_rows) {
            if index > 0 {
                position.space_before += look.grid.gap_between_rows;
            }
            space_below = row.space_below;
            position = self.place_row(row, index, position, kept_below, &mut slices);
            if look.grid.is_visible {
                position.use_space_before(self.geometry.page_height());
            }
        }
        position.space_before += space_below;
        if look.grid.is_visible {
            position.use_space_before(self.geometry.page_height());
            self.draw(&look, &slices);
        }
        position
    }

    fn place_row(
        &mut self,
        row: Row,
        index: usize,
        start: Position,
        kept_below: Option<Pixels>,
        slices: &mut Vec<RowSlice>,
    ) -> Position {
        let page_height = self.geometry.page_height();
        let space_above = |position: &Position| match index > 0 && position.is_on_page {
            true => Pixels::ZERO,
            false => row.space_above,
        };
        if kept_below.is_none() && row.is_only_space() {
            return start.after_space(space_above(&start) + row.height);
        }
        let mut row_start = start;
        let room = start.room_on_page(page_height) - space_above(&start);
        let room_on_next_page = page_height + ROUNDING_ERROR - row.space_above;
        if start.is_on_page && moves_to_next_page(&row, room..room_on_next_page, kept_below) {
            row_start.go_to_next_page();
        }
        let space_above = space_above(&row_start);
        let mut row_end = row_start;
        let room = row_start.room_on_page(page_height) - space_above;
        if let Some(needed) = row
            .room_when_whole(kept_below)
            .filter(|needed| fits(*needed, kept_below, room))
        {
            let top = space_above + self.take_room(space_above + needed, kept_below, &mut row_end);
            row_end.space_before = row.height - needed;
            slices.push(RowSlice {
                row: index,
                page: row_end.page,
                slice: Slice::whole(top, row.height),
            });
            self.put_row(row, row_end.page, top);
            return row_end;
        }
        let room_for_first_lines = row
            .rooms_for_first_lines(kept_below)
            .fold(Pixels::ZERO, Pixels::max);
        row_start.keep_space_that_fits_above(space_above + room_for_first_lines, page_height);
        let row_start = row_start.after_space(space_above);
        for cell in row.cells {
            let kept_below = cell.kept_below_lines(kept_below);
            let cell_start = row_start.inside_cell(cell.insets.top);
            let cell_end = self
                .place(cell.stack.items, cell_start, kept_below)
                .after_space(cell.insets.bottom);
            if row_end.is_before(&cell_end) {
                row_end = cell_end;
            }
        }
        let page_edges = self.geometry.page_edges();
        slices.extend((row_start.page..=row_end.page).map(|page| {
            let is_cut_above = page > row_start.page;
            let is_cut_below = page < row_end.page;
            RowSlice {
                row: index,
                page,
                slice: Slice {
                    top: match is_cut_above {
                        true => page_edges.start,
                        false => page_edges.start + row_start.next_top(),
                    },
                    bottom: match is_cut_below {
                        true => page_edges.end,
                        false => page_edges.end.min(page_edges.start + row_end.next_top()),
                    },
                    is_cut_above,
                    is_cut_below,
                },
            }
        }));
        row_end
    }

    fn take_room(
        &mut self,
        height: Pixels,
        kept_below: Option<Pixels>,
        position: &mut Position,
    ) -> Pixels {
        let page_height = self.geometry.page_height();
        let most_room = match page_height - position.used {
            room_in_cell if !position.is_on_page && height <= room_in_cell => room_in_cell,
            _ => page_height,
        };
        let needed = Some(height + kept_below.unwrap_or(Pixels::ZERO))
            .filter(|needed| *needed <= most_room)
            .unwrap_or(height);
        if position.is_on_page && needed > position.room_on_page(page_height) {
            position.go_to_next_page();
        }
        if !position.is_on_page {
            position.keep_space_that_fits_above(needed, page_height);
            position.is_on_page = true;
            self.add_pages_up_to(position.page);
        }
        let top_on_page = position.next_top();
        position.used = top_on_page + height;
        position.space_before = Pixels::ZERO;
        self.geometry.first_row_top + top_on_page
    }

    fn add_pages_up_to(&mut self, page: usize) {
        if self.pages.len() <= page {
            self.pages.resize_with(page + 1, Page::default);
        }
    }

    fn put_rows(&mut self, rows: Rows, page: usize, table_top: Pixels) {
        let Rows { rows, look } = rows;
        let mut slices = Vec::new();
        let mut bottom = table_top;
        for (index, row) in rows.into_iter().enumerate() {
            let top = bottom
                + match index {
                    0 => row.space_above,
                    _ => look.grid.gap_between_rows,
                };
            let slice = Slice::whole(top, row.height);
            bottom = slice.bottom;
            slices.push(RowSlice {
                row: index,
                page,
                slice,
            });
            self.put_row(row, page, top);
        }
        if look.grid.is_visible {
            self.draw(&look, &slices);
        }
    }

    fn put_row(&mut self, row: Row, page: usize, row_top: Pixels) {
        for cell in row.cells {
            let mut top = row_top + cell.top_of_lines(row.height);
            let mut last_line_top = top;
            for item in cell.stack.items {
                let height = item.height();
                match item {
                    Item::Space(_) | Item::PageBreak => {}
                    Item::Line(line) | Item::BlockPicture(line) => {
                        last_line_top = top;
                        self.put_line(line, page, top);
                    }
                    Item::Beside(line) => self.put_line(line, page, last_line_top),
                    Item::Rule {
                        horizontal_rule, ..
                    } => self.put_rule(horizontal_rule, page, top),
                    Item::Table(rows) => self.put_rows(rows, page, top),
                }
                top += height;
            }
        }
    }

    fn draw(&mut self, look: &TableLook, slices: &[RowSlice]) {
        let page_edges = self.geometry.page_edges();
        for rows_on_page in slices.chunk_by(|one, next| one.page == next.page) {
            let page = rows_on_page[0].page;
            self.add_pages_up_to(page);
            look.draw_on(&mut self.pages[page], rows_on_page, &page_edges);
        }
    }

    fn put_line(&mut self, mut line: Line, page: usize, top: Pixels) {
        line.move_down(top);
        while self.runs.last().is_some_and(|run| line.start <= run.start) {
            self.runs.pop();
        }
        if self.runs.last().is_none_or(|run| run.page != page) {
            self.runs.push(CharacterRun {
                start: line.start,
                page,
            });
        }
        self.pages[page].lines.push(line);
    }

    fn put_rule(&mut self, mut horizontal_rule: HorizontalRule, page: usize, top: Pixels) {
        horizontal_rule.vertical_centre += top;
        self.pages[page].horizontal_rules.push(horizontal_rule);
    }

    fn with_characters(mut self) -> Vec<Page> {
        self.runs
            .retain(|run| shows_something(&self.pages[run.page]));
        for (index, run) in self.runs.iter().enumerate() {
            let start = match index {
                0 => CharacterCount(0),
                _ => run.start,
            };
            let end = self
                .runs
                .get(index + 1)
                .map_or(CharacterCount(usize::MAX), |next_run| next_run.start);
            add_run(&mut self.pages[run.page].characters, start..end);
        }
        self.pages.retain(|page| !page.characters.is_empty());
        self.pages
    }
}

fn moves_to_next_page(row: &Row, rooms: Range<Pixels>, kept_below: Option<Pixels>) -> bool {
    let room = rooms.start;
    let fits_whole = row
        .room_when_whole(kept_below)
        .is_some_and(|needed| fits(needed, kept_below, room));
    let fits_some_line = row
        .rooms_for_first_lines(kept_below)
        .any(|needed| needed <= room);
    !fits_whole && (!fits_some_line || row.holds_tall_picture_that_ends_in(&rooms))
}

fn fits(height: Pixels, kept_below: Option<Pixels>, room: Pixels) -> bool {
    height + kept_below.unwrap_or(Pixels::ZERO) <= room
}

fn add_run(characters: &mut Vec<Range<CharacterCount>>, run: Range<CharacterCount>) {
    match characters.last_mut() {
        Some(last) if last.end == run.start => last.end = run.end,
        _ => characters.push(run),
    }
}

fn shows_something(page: &Page) -> bool {
    page.pictures().next().is_some()
        || page
            .lines
            .iter()
            .flat_map(|line| &line.words)
            .any(|word| !word.text.chars().all(char::is_whitespace))
}
