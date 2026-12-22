mod flow;
mod tables;

use std::ops::Range;

use content::CharacterCount;

pub(super) use flow::pages_of;

use super::floated_blocks::Room;
use super::table_rows::kept_below_each_of;
use super::{Geometry, HorizontalRule, Item, Line, Page, Word};
use crate::Pixels;

const ROUNDING_ERROR: Pixels = Pixels(0.01);

#[derive(Clone, Copy)]
struct Position {
    page: usize,
    is_on_page: bool,
    page_top: Pixels,
    used: Pixels,
    space_before: Pixels,
    last_line_top: Pixels,
}

#[derive(Clone, Copy)]
struct PagePoint {
    page: usize,
    top: Pixels,
}

struct CharacterRun {
    start: CharacterCount,
    page: usize,
    is_carried_over: bool,
}

struct PagesInWork<'a> {
    geometry: &'a Geometry,
    room: Room,
    pages: Vec<Page>,
    runs: Vec<CharacterRun>,
    points_left_by_pictures: Vec<PagePoint>,
}

impl Position {
    const CHAPTER_START: Position = Position {
        page: 0,
        is_on_page: false,
        page_top: Pixels::ZERO,
        used: Pixels::ZERO,
        space_before: Pixels::ZERO,
        last_line_top: Pixels::ZERO,
    };

    fn go_to_next_page(&mut self, room: Room) {
        if self.is_on_page {
            self.page += 1;
            self.is_on_page = false;
            self.page_top = room.top;
            self.used = room.top;
        }
        self.space_before = Pixels::ZERO;
    }

    fn room_on_page(&self, room: Room) -> Pixels {
        let top = match self.is_on_page {
            true => self.next_top(),
            false => self.page_top,
        };
        room.bottom - top
    }

    fn next_top(&self) -> Pixels {
        (self.used + self.space_before).max(self.page_top)
    }

    fn with_space(self, height: Pixels) -> Position {
        Position {
            space_before: self.space_before + height,
            ..self
        }
    }

    fn lower_to(&mut self, top: Pixels) {
        self.space_before = top - self.used;
    }

    fn point(&self) -> PagePoint {
        PagePoint {
            page: self.page,
            top: self.next_top(),
        }
    }

    fn after_space(self, space: Pixels) -> Position {
        let top = self.next_top() + space;
        Position {
            page_top: self.page_top.min(top),
            space_before: top - self.used,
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

    fn under_head(self, bottom: Pixels) -> Position {
        Position {
            page_top: match self.is_on_page {
                true => self.page_top,
                false => bottom,
            },
            used: bottom,
            space_before: Pixels::ZERO,
            ..self
        }
    }

    fn leave_room_above(&mut self, room: Pixels) {
        self.page_top = self.page_top - room;
        self.used = self.used - room;
    }

    fn keep_space_that_fits_above(&mut self, height: Pixels, room: Room) {
        if !self.is_on_page && !fits(self.next_top() + height, room.bottom) {
            self.space_before = (room.bottom - height).max(self.page_top) - self.used;
        }
    }

    fn use_space_before(&mut self, room: Room) {
        self.is_on_page = true;
        self.used = self.next_top().min(room.bottom);
        self.space_before = Pixels::ZERO;
    }

    fn later(self, other: Position) -> Position {
        if self.page != other.page {
            return if self.page < other.page { other } else { self };
        }
        Position {
            is_on_page: self.is_on_page || other.is_on_page,
            space_before: self.next_top().max(other.next_top()) - self.used,
            ..self
        }
    }
}

impl PagesInWork<'_> {
    fn with(geometry: &Geometry) -> PagesInWork<'_> {
        PagesInWork {
            geometry,
            room: Room {
                top: Pixels::ZERO,
                bottom: geometry.page_height(),
            },
            pages: Vec::new(),
            runs: Vec::new(),
            points_left_by_pictures: Vec::new(),
        }
    }

    fn place(&mut self, items: Vec<Item>, start: Position, kept_below: Option<Pixels>) -> Position {
        let kept_below_item = kept_below_each_of(&items, kept_below);
        let mut position = start;
        for (index, item) in items.into_iter().enumerate() {
            let kept_below = kept_below_item(index);
            match item {
                Item::Space(space) => position.space_before += space,
                Item::PageBreak => position.go_to_next_page(self.room),
                Item::Line(line) | Item::BlockPicture(line) => {
                    let before = position;
                    position.last_line_top = self.take_room(line.height, kept_below, &mut position);
                    if position.page > before.page && line.holds_tall_picture() {
                        self.points_left_by_pictures.push(before.point());
                    }
                    self.put_line(line, position.page, position.last_line_top);
                }
                Item::Beside(line) => self.put_line(line, position.page, position.last_line_top),
                Item::Uncut(stack) if fits(stack.height, self.room.height()) => {
                    let before = position;
                    let top = self.take_room(stack.height, kept_below, &mut position);
                    if position.page > before.page {
                        self.points_left_by_pictures.push(before.point());
                    }
                    self.put_items(stack.items, position.page, top);
                }
                Item::Uncut(stack) => position = self.place(stack.items, position, kept_below),
                Item::Floated { space_above, stack } => {
                    let top = self.geometry.first_row_top + position.next_top() + space_above;
                    self.add_pages_up_to(position.page);
                    self.put_items(stack.items, position.page, top);
                }
                Item::Rule {
                    horizontal_rule,
                    height,
                } => {
                    let top = self.take_room(height, kept_below, &mut position);
                    self.put_rule(horizontal_rule, position.page, top);
                }
                Item::Table(rows) => position = self.place_rows(*rows, position, kept_below),
            }
        }
        position
    }

    fn take_room(
        &mut self,
        height: Pixels,
        kept_below: Option<Pixels>,
        position: &mut Position,
    ) -> Pixels {
        let room = self.room;
        let most_room = match room.bottom - position.used {
            room_in_cell if !position.is_on_page && fits(height, room_in_cell) => room_in_cell,
            _ if position.is_on_page => room.height(),
            _ => position.room_on_page(room),
        };
        let needed = Some(height + kept_below.unwrap_or(Pixels::ZERO))
            .filter(|needed| *needed <= most_room)
            .unwrap_or(height);
        if position.is_on_page && !fits(needed, position.room_on_page(room)) {
            position.go_to_next_page(room);
        }
        position.keep_space_that_fits_above(needed, room);
        self.take_room_on_page(height, position)
    }

    fn take_room_on_page(&mut self, height: Pixels, position: &mut Position) -> Pixels {
        position.is_on_page = true;
        self.add_pages_up_to(position.page);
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

    fn put_items(&mut self, items: Vec<Item>, page: usize, mut top: Pixels) {
        let mut last_line_top = top;
        for item in items {
            let height = item.height();
            match item {
                Item::Space(_) | Item::PageBreak => {}
                Item::Line(line) | Item::BlockPicture(line) => {
                    last_line_top = top;
                    self.put_line(line, page, top);
                }
                Item::Beside(line) => self.put_line(line, page, last_line_top),
                Item::Uncut(stack) => self.put_items(stack.items, page, top),
                Item::Floated { space_above, stack } => {
                    self.put_items(stack.items, page, top + space_above);
                }
                Item::Rule {
                    horizontal_rule, ..
                } => self.put_rule(horizontal_rule, page, top),
                Item::Table(rows) => self.put_rows(*rows, page, top),
            }
            top += height;
        }
    }

    fn put_line(&mut self, mut line: Line, page: usize, top: Pixels) {
        line.move_down(top);
        self.start_run(line.start, page);
        self.pages[page].lines.push(line);
    }

    fn start_run(&mut self, start: CharacterCount, page: usize) {
        let goes_on = |run: &CharacterRun| run.page == page && run.start <= start;
        if !self.runs.last().is_some_and(goes_on) {
            self.runs.push(CharacterRun {
                start,
                page,
                is_carried_over: false,
            });
        }
    }

    fn put_rule(&mut self, mut horizontal_rule: HorizontalRule, page: usize, top: Pixels) {
        horizontal_rule.vertical_centre += top;
        self.pages[page].horizontal_rules.push(horizontal_rule);
    }

    fn with_characters(mut self) -> Vec<Page> {
        self.runs
            .retain(|run| shows_something(&self.pages[run.page]));
        self.runs.sort_by_key(|run| run.start);
        self.runs.dedup_by(|next, kept| {
            let starts_at_same_character = next.start == kept.start;
            if starts_at_same_character {
                std::mem::swap(kept, next);
            }
            starts_at_same_character
        });
        let mut carried_over = Vec::new();
        for (index, run) in self.runs.iter().enumerate() {
            let next_run = self.runs.get(index + 1);
            let start = match index {
                0 => CharacterCount(0),
                _ => run.start,
            };
            let end = next_run.map_or(CharacterCount(usize::MAX), |next_run| next_run.start);
            let goes_on_here = next_run.is_some_and(|next_run| next_run.page == run.page);
            if run.is_carried_over && !goes_on_here {
                carried_over.push((run.page, start..end));
            } else {
                add_run(&mut self.pages[run.page].characters, start..end);
            }
        }
        for (page, characters) in carried_over {
            add_run(&mut self.pages[page].characters, characters);
        }
        self.pages.retain(|page| !page.characters.is_empty());
        self.pages
    }
}

pub(super) fn fits(height: Pixels, room: Pixels) -> bool {
    height <= room + ROUNDING_ERROR
}

fn add_run(characters: &mut Vec<Range<CharacterCount>>, run: Range<CharacterCount>) {
    match characters.last_mut() {
        Some(last) if last.end == run.start => last.end = run.end,
        _ => characters.push(run),
    }
}

fn shows_something(page: &Page) -> bool {
    page.lines.iter().any(|line| {
        let shows_word = |word: &Word| !word.text.chars().all(char::is_whitespace);
        !line.pictures.is_empty() || line.words.iter().any(shows_word)
    })
}
