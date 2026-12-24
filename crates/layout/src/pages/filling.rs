mod flow;
mod tables;

use std::collections::BTreeMap;
use std::ops::Range;
use std::rc::Rc;

use content::CharacterCount;

pub(super) use flow::pages_of;

use super::decorated_block::DecoratedBlock;
use super::floated_blocks::Room;
use super::page_ends::{PageEnd, does_page_end_above_first, solids_of};
use super::table_look::Slice;
use super::table_rows::kept_below_each_of;
use super::{Geometry, Item, Line, Page, Word};
use crate::Pixels;
use crate::painting::{PartsKey, Whole};

pub(super) const ROUNDING_ERROR: Pixels = Pixels(0.01);

#[derive(Clone, Copy)]
struct Position {
    page: usize,
    is_on_page: bool,
    page_top: Pixels,
    used: Pixels,
    space_before: Pixels,
    waiting_blocks: Option<WaitingBlocks>,
}

#[derive(Clone, Copy)]
struct WaitingBlocks {
    top: Pixels,
    count: usize,
}

#[derive(Clone)]
struct OpenBlock {
    block: DecoratedBlock,
    top: BlockTop,
}

#[derive(Clone, Copy)]
enum BlockTop {
    Waiting { distance_from_first: Pixels },
    OnPage(BlockStart),
}

#[derive(Clone, Copy)]
struct BlockStart {
    point: PagePoint,
    grounds_below: usize,
}

#[derive(Clone, Copy)]
struct PagePoint {
    page: usize,
    top: Pixels,
}

#[derive(Clone)]
struct CharacterRun {
    start: CharacterCount,
    page: usize,
    is_carried_over: bool,
}

#[derive(Clone)]
struct PagesInWork<'a> {
    geometry: &'a Geometry,
    room: Room,
    pages: Vec<Rc<Page>>,
    runs: Vec<CharacterRun>,
    points_left_by_pictures: Vec<PagePoint>,
    open_blocks: Vec<OpenBlock>,
    drawing_count: usize,
}

impl BlockStart {
    fn grounds_below_on(&self, page: usize) -> usize {
        match page == self.point.page {
            true => self.grounds_below,
            false => 0,
        }
    }
}

impl Position {
    const CHAPTER_START: Position = Position {
        page: 0,
        is_on_page: false,
        page_top: Pixels::ZERO,
        used: Pixels::ZERO,
        space_before: Pixels::ZERO,
        waiting_blocks: None,
    };

    fn go_to_next_page(&mut self, room: Room) {
        let space_in_waiting_blocks = self.space_in_waiting_blocks();
        if self.is_on_page {
            self.page += 1;
            self.is_on_page = false;
            self.page_top = room.top;
            self.used = room.top;
        }
        self.space_before = Pixels::ZERO;
        let top = self.next_top();
        if let Some(waiting) = &mut self.waiting_blocks {
            waiting.top = top;
            self.lower_to(top + space_in_waiting_blocks);
        }
    }

    fn space_in_waiting_blocks(&self) -> Pixels {
        self.waiting_blocks
            .map_or(Pixels::ZERO, |waiting| self.next_top() - waiting.top)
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
            let top_before = self.next_top();
            self.space_before = (room.bottom - height).max(self.page_top) - self.used;
            let distance_up = top_before - self.next_top();
            if let Some(waiting) = &mut self.waiting_blocks {
                waiting.top = (waiting.top - distance_up).max(self.page_top);
            }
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
                bottom: geometry.column.height,
            },
            pages: Vec::new(),
            runs: Vec::new(),
            points_left_by_pictures: Vec::new(),
            open_blocks: Vec::new(),
            drawing_count: 0,
        }
    }

    fn place(&mut self, items: Vec<Item>, start: Position, kept_below: Option<Pixels>) -> Position {
        let kept_below_items = kept_below_each_of(&items, kept_below);
        let solids = solids_of(&items, kept_below, self.room.height());
        let mut next_solid = 0;
        let mut best_page_end: Option<PageEnd> = None;
        let mut position = start;
        let mut last_line_top = Pixels::ZERO;
        for (index, item) in items.into_iter().enumerate() {
            let kept_below = kept_below_items[index];
            let before_item = position;
            let solids_left = &solids[next_solid..];
            let solid = solids_left.first().filter(|solid| solid.item == index);
            if solid.is_some()
                && position.is_on_page
                && does_page_end_above_first(
                    solids_left,
                    best_page_end,
                    position.room_on_page(self.room),
                )
            {
                position.go_to_next_page(self.room);
            }
            match item {
                Item::PageEnd(_) => {}
                Item::Space(space) => position.space_before += space,
                Item::PageBreak => position.go_to_next_page(self.room),
                Item::DecorationStart(block) => self.start_block(block, &mut position),
                Item::DecorationEnd => self.end_block(kept_below, &mut position),
                Item::EmptyBlock { block, height } => {
                    self.place_empty_block(&block, height, kept_below, &mut position);
                }
                Item::Line(line) | Item::BlockPicture(line) => {
                    last_line_top = self.take_room(line.height, kept_below, &mut position);
                    if position.page > before_item.page && line.holds_tall_picture() {
                        self.points_left_by_pictures.push(before_item.point());
                    }
                    self.put_line(line, position.page, last_line_top);
                }
                Item::Beside(line) => self.put_line(line, position.page, last_line_top),
                Item::Uncut(stack) if fits(stack.height, self.room.height()) => {
                    let top = self.take_room(stack.height, kept_below, &mut position);
                    if position.page > before_item.page {
                        self.points_left_by_pictures.push(before_item.point());
                    }
                    self.put_items(stack.items, position.page, top);
                }
                Item::Uncut(stack) => position = self.place(stack.items, position, kept_below),
                Item::Floated { space_above, stack } => {
                    self.settle_waiting_blocks(&mut position);
                    let top = self.geometry.first_row_top + position.next_top() + space_above;
                    self.add_pages_up_to(position.page);
                    self.put_items(stack.items, position.page, top);
                }
                Item::Table(rows) => {
                    position = self.place_rows(*rows, position, kept_below).end;
                }
            }
            if let Some(solid) = solid {
                next_solid += 1;
                best_page_end = match position.page == before_item.page {
                    true if before_item.is_on_page => Some(solid.page_end_with(best_page_end)),
                    true => best_page_end,
                    false => None,
                };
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
            _ if position.is_on_page => room.height() - position.space_in_waiting_blocks(),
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
        self.settle_waiting_blocks(position);
        let top_on_page = position.next_top();
        position.used = top_on_page + height;
        position.space_before = Pixels::ZERO;
        self.geometry.first_row_top + top_on_page
    }

    fn start_block(&mut self, block: DecoratedBlock, position: &mut Position) {
        let top = position.next_top();
        let waiting = position
            .waiting_blocks
            .get_or_insert(WaitingBlocks { top, count: 0 });
        waiting.count += 1;
        self.open_blocks.push(OpenBlock {
            block,
            top: BlockTop::Waiting {
                distance_from_first: top - waiting.top,
            },
        });
    }

    fn settle_waiting_blocks(&mut self, position: &mut Position) {
        let Some(WaitingBlocks { top, count }) = position.waiting_blocks.take() else {
            return;
        };
        let grounds_below = self.lengths_of(position.page).grounds;
        for open in self.open_blocks.iter_mut().rev().take(count) {
            if let BlockTop::Waiting {
                distance_from_first,
            } = open.top
            {
                open.top = BlockTop::OnPage(BlockStart {
                    point: PagePoint {
                        page: position.page,
                        top: top + distance_from_first,
                    },
                    grounds_below,
                });
            }
        }
    }

    fn end_block(&mut self, kept_below: Option<Pixels>, position: &mut Position) {
        let Some(OpenBlock { block, top }) = self.open_blocks.pop() else {
            return;
        };
        match top {
            BlockTop::OnPage(top) => {
                position.use_space_before(self.room);
                self.draw_block(&block, top, position.point());
            }
            BlockTop::Waiting {
                distance_from_first,
            } => {
                let Some(waiting) = &mut position.waiting_blocks else {
                    return;
                };
                let block_top = waiting.top + distance_from_first;
                waiting.count -= 1;
                if waiting.count == 0 {
                    position.waiting_blocks = None;
                }
                let height = position.next_top() - block_top;
                if height > Pixels::ZERO {
                    position.lower_to(block_top);
                    self.place_empty_block(&block, height, kept_below, position);
                }
            }
        }
    }

    fn place_empty_block(
        &mut self,
        block: &DecoratedBlock,
        height: Pixels,
        kept_below: Option<Pixels>,
        position: &mut Position,
    ) {
        let top = self.take_room(height, kept_below, position);
        block.draw_whole(self.page_mut(position.page), top, height);
    }

    fn draw_block(&mut self, block: &DecoratedBlock, start: BlockStart, bottom: PagePoint) {
        self.add_pages_up_to(bottom.page);
        let whole = match start.point.page == bottom.page {
            true => Whole::ThisPart,
            false => Whole::PartsOnPages(PartsKey {
                drawing: self.next_drawing(),
                layer: 0,
            }),
        };
        for (page, slice) in self.page_slices(start.point, bottom) {
            block.draw_on(
                self.page_mut(page),
                &slice,
                whole.clone(),
                start.grounds_below_on(page),
            );
        }
    }

    fn next_drawing(&mut self) -> usize {
        self.drawing_count += 1;
        self.drawing_count
    }

    fn start_at(&self, point: PagePoint) -> BlockStart {
        BlockStart {
            point,
            grounds_below: self.lengths_of(point.page).grounds,
        }
    }

    fn page_slices(
        &self,
        top: PagePoint,
        bottom: PagePoint,
    ) -> impl Iterator<Item = (usize, Slice)> + use<> {
        let first_row_top = self.geometry.first_row_top;
        let edges = self.edges_of(self.room);
        (top.page..=bottom.page).map(move |page| {
            let is_cut_above = page > top.page;
            let is_cut_below = page < bottom.page;
            let slice = Slice {
                top: match is_cut_above {
                    true => edges.start,
                    false => first_row_top + top.top,
                },
                bottom: match is_cut_below {
                    true => edges.end,
                    false => first_row_top + bottom.top,
                },
                is_cut_above,
                is_cut_below,
            };
            (page, slice)
        })
    }

    fn edges_of(&self, room: Room) -> Range<Pixels> {
        let first_row_top = self.geometry.first_row_top;
        first_row_top + room.top..first_row_top + room.bottom
    }

    fn add_pages_up_to(&mut self, page: usize) {
        if self.pages.len() <= page {
            self.pages.resize_with(page + 1, Rc::default);
        }
    }

    fn page_mut(&mut self, page: usize) -> &mut Page {
        Rc::make_mut(&mut self.pages[page])
    }

    fn put_items(&mut self, items: Vec<Item>, page: usize, mut top: Pixels) {
        let mut last_line_top = top;
        for item in items {
            let height = item.height();
            match item {
                Item::Space(_) | Item::PageBreak | Item::PageEnd(_) => {}
                Item::DecorationStart(block) => self.open_blocks.push(OpenBlock {
                    block,
                    top: BlockTop::OnPage(self.start_at(self.point_at(page, top))),
                }),
                Item::DecorationEnd => {
                    if let Some(OpenBlock {
                        block,
                        top: BlockTop::OnPage(block_top),
                    }) = self.open_blocks.pop()
                    {
                        self.draw_block(&block, block_top, self.point_at(page, top));
                    }
                }
                Item::EmptyBlock { block, height } => {
                    block.draw_whole(self.page_mut(page), top, height);
                }
                Item::Line(line) | Item::BlockPicture(line) => {
                    last_line_top = top;
                    self.put_line(line, page, top);
                }
                Item::Beside(line) => self.put_line(line, page, last_line_top),
                Item::Uncut(stack) => self.put_items(stack.items, page, top),
                Item::Floated { space_above, stack } => {
                    self.put_items(stack.items, page, top + space_above);
                }
                Item::Table(rows) => self.put_rows(*rows, page, top),
            }
            top += height;
        }
    }

    fn put_line(&mut self, mut line: Line, page: usize, top: Pixels) {
        line.move_down(top);
        self.start_run(line.start, page);
        self.page_mut(page).lines.push(line);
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

    fn page_holding(&self, character: CharacterCount) -> usize {
        self.runs
            .iter()
            .filter(|run| run.start <= character)
            .max_by_key(|run| run.start)
            .map_or(0, |run| run.page)
    }

    fn point_at(&self, page: usize, top: Pixels) -> PagePoint {
        PagePoint {
            page,
            top: top - self.geometry.first_row_top,
        }
    }

    fn with_characters(mut self) -> Vec<Page> {
        self.runs
            .retain(|run| shows_something(&self.pages[run.page]));
        if self.runs.is_empty()
            && let Some(page) = self
                .pages
                .iter()
                .position(|page| page.has_painted_picture())
        {
            self.start_run(CharacterCount(0), page);
        }
        let mut last_run_at = BTreeMap::new();
        for run in self.runs {
            last_run_at.insert(run.start, run);
        }
        let runs: Vec<CharacterRun> = last_run_at.into_values().collect();
        let mut pages: Vec<Page> = self.pages.into_iter().map(Rc::unwrap_or_clone).collect();
        let mut carried_over = Vec::new();
        for (index, run) in runs.iter().enumerate() {
            let next_run = runs.get(index + 1);
            let start = match index {
                0 => CharacterCount(0),
                _ => run.start,
            };
            let end = next_run.map_or(CharacterCount(usize::MAX), |next_run| next_run.start);
            let goes_on_here = next_run.is_some_and(|next_run| next_run.page == run.page);
            if run.is_carried_over && !goes_on_here {
                carried_over.push((run.page, start..end));
            } else {
                add_run(&mut pages[run.page].characters, start..end);
            }
        }
        for (page, characters) in carried_over {
            add_run(&mut pages[page].characters, characters);
        }
        pages.retain(|page| !page.characters.is_empty());
        pages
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
    page.has_painted_picture()
        || page.lines.iter().any(|line| {
            let shows_word = |word: &Word| !word.text.chars().all(char::is_whitespace);
            !line.pictures.is_empty() || line.words.iter().any(shows_word)
        })
}
