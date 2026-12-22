use content::CharacterCount;

use super::{Geometry, HorizontalRule, Item, Page, Stack};
use crate::Pixels;

const ROUNDING_ERROR: Pixels = Pixels(0.01);

#[derive(Clone, Copy)]
struct Position {
    page: usize,
    is_on_page: bool,
    used: Pixels,
    space_before: Pixels,
    keeps_space_at_top: bool,
    last_line_top: Pixels,
}

struct PagesInWork<'a> {
    geometry: &'a Geometry,
    pages: Vec<Page>,
}

pub(super) fn pages_of(stack: Stack, geometry: &Geometry) -> Vec<Page> {
    let mut in_work = PagesInWork {
        geometry,
        pages: Vec::new(),
    };
    in_work.place(stack.items, Position::CHAPTER_START);
    in_work.pages.retain(shows_something);
    in_work.pages
}

impl Position {
    const CHAPTER_START: Position = Position {
        page: 0,
        is_on_page: false,
        used: Pixels::ZERO,
        space_before: Pixels::ZERO,
        keeps_space_at_top: true,
        last_line_top: Pixels::ZERO,
    };

    fn go_to_next_page(&mut self) {
        if self.is_on_page {
            self.page += 1;
            self.is_on_page = false;
            self.used = Pixels::ZERO;
        }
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
                Item::PageBreak => {
                    position.go_to_next_page();
                    position.space_before = Pixels::ZERO;
                    position.keeps_space_at_top = true;
                }
                Item::Line(mut line) => {
                    let top = self.take_room(line.height, line.start, &mut position);
                    line.move_down(top);
                    position.last_line_top = top;
                    self.pages[position.page].lines.push(line);
                }
                Item::Beside(mut line) => {
                    line.move_down(position.last_line_top);
                    self.pages[position.page].lines.push(line);
                }
                Item::Rule {
                    start,
                    left,
                    width,
                    height,
                    wide_table_cell,
                } => {
                    let top = self.take_room(height, start, &mut position);
                    self.pages[position.page]
                        .horizontal_rules
                        .push(HorizontalRule {
                            left,
                            vertical_centre: top + height / 2.0,
                            width,
                            wide_table_cell,
                        });
                }
                Item::Row(cells) => {
                    let row_start = position;
                    for cell in cells {
                        let cell_end = self.place(cell.items, row_start);
                        if position.is_before(&cell_end) {
                            position = cell_end;
                        }
                    }
                }
            }
        }
        position
    }

    fn take_room(
        &mut self,
        height: Pixels,
        start: CharacterCount,
        position: &mut Position,
    ) -> Pixels {
        let page_height = self.geometry.page_height() + ROUNDING_ERROR;
        if position.is_on_page && position.used + position.space_before + height > page_height {
            position.go_to_next_page();
            position.keeps_space_at_top = false;
        }
        if !position.is_on_page {
            if !position.keeps_space_at_top || position.space_before + height > page_height {
                position.space_before = Pixels::ZERO;
            }
            position.space_before = position.space_before.max(Pixels::ZERO);
            position.keeps_space_at_top = false;
            position.is_on_page = true;
            if position.page == self.pages.len() {
                self.pages.push(Page {
                    start,
                    ..Page::default()
                });
            }
        }
        let top_on_page = (position.used + position.space_before).max(Pixels::ZERO);
        position.used = top_on_page + height;
        position.space_before = Pixels::ZERO;
        self.geometry.first_row_top + top_on_page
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
