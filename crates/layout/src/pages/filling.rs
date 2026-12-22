use std::ops::Range;

use content::CharacterCount;

use super::table_rows::Row;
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
    in_work.place(stack.items, Position::CHAPTER_START);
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
            true => self.used + self.space_before,
            false => Pixels::ZERO,
        };
        page_height - used + ROUNDING_ERROR
    }

    fn is_before(&self, other: &Position) -> bool {
        (self.page, self.used + self.space_before, self.is_on_page)
            < (
                other.page,
                other.used + other.space_before,
                other.is_on_page,
            )
    }
}

impl PagesInWork<'_> {
    fn place(&mut self, items: Vec<Item>, start: Position) -> Position {
        let mut position = start;
        for item in items {
            match item {
                Item::Space(space) => position.space_before += space,
                Item::PageBreak => position.go_to_next_page(),
                Item::Line(line) | Item::BlockPicture(line) => {
                    position.last_line_top = self.take_room(line.height, &mut position);
                    self.put_line(line, position.page, position.last_line_top);
                }
                Item::Beside(line) => self.put_line(line, position.page, position.last_line_top),
                Item::Rule {
                    horizontal_rule,
                    height,
                } => {
                    let top = self.take_room(height, &mut position);
                    self.put_rule(horizontal_rule, position.page, top);
                }
                Item::Row(row) => position = self.place_row(row, position),
            }
        }
        position
    }

    fn place_row(&mut self, row: Row, start: Position) -> Position {
        let page_height = self.geometry.page_height();
        let mut row_start = start;
        if start.is_on_page && moves_to_next_page(&row, &start, page_height) {
            row_start.go_to_next_page();
        }
        let room = row_start.room_on_page(page_height);
        if let Some(room_when_whole) = row.room_when_whole().filter(|needed| *needed <= room) {
            let mut row_end = row_start;
            let top = self.take_room(room_when_whole, &mut row_end);
            row_end.space_before = row.height - room_when_whole;
            self.put_whole(row, row_end.page, top);
            return row_end;
        }
        let mut row_end = row_start;
        for cell in row.cells {
            let cell_end = self.place(cell.stack.items, row_start);
            if row_end.is_before(&cell_end) {
                row_end = cell_end;
            }
        }
        row_end
    }

    fn take_room(&mut self, height: Pixels, position: &mut Position) -> Pixels {
        let page_height = self.geometry.page_height();
        if position.is_on_page && height > position.room_on_page(page_height) {
            position.go_to_next_page();
        }
        if !position.is_on_page {
            if position.space_before + height > position.room_on_page(page_height) {
                position.space_before = (page_height - height).max(Pixels::ZERO);
            }
            position.is_on_page = true;
            if position.page == self.pages.len() {
                self.pages.push(Page::default());
            }
        }
        let top_on_page = (position.used + position.space_before).max(Pixels::ZERO);
        position.used = top_on_page + height;
        position.space_before = Pixels::ZERO;
        self.geometry.first_row_top + top_on_page
    }

    fn put_whole(&mut self, row: Row, page: usize, row_top: Pixels) {
        for cell in row.cells {
            let mut top = row_top + cell.top;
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
                    Item::Row(inner_row) => self.put_whole(inner_row, page, top),
                }
                top += height;
            }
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

fn moves_to_next_page(row: &Row, start: &Position, page_height: Pixels) -> bool {
    let room = start.room_on_page(page_height);
    let room_on_next_page = page_height + ROUNDING_ERROR;
    let fits_whole = row.room_when_whole().is_some_and(|needed| needed <= room);
    let fits_some_line = row
        .room_for_first_line()
        .is_some_and(|needed| needed <= room);
    !fits_whole
        && (!fits_some_line || row.holds_tall_picture_that_ends_in(&(room..room_on_next_page)))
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
