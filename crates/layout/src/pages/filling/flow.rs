use std::collections::VecDeque;

use content::Clear;

use super::{PagesInWork, Position, fits};
use crate::Pixels;
use crate::line_breaking::LineBreaker;
use crate::pages::decorated_block::DecoratedBlock;
use crate::pages::floated_blocks::{FloatedAreas, FloatedBlock, RoomBeside, Spot};
use crate::pages::flow_items::{FlowItem, Piece};
use crate::pages::page_ends::{EarlierPageEnd, PageEnd, PageEnds};
use crate::pages::placing::{PageEndsInside, Placer, TopMargin, place_all};
use crate::pages::unbroken_text::{LinePlan, UnbrokenText};
use crate::pages::{Geometry, Item, Page};

#[derive(Clone)]
struct FlowOnPages<'a> {
    pages: PagesInWork<'a>,
    line_breaker: LineBreaker<'a>,
    position: Position,
    height_so_far: Pixels,
    areas: FloatedAreas,
    page_ends: PageEnds,
    waiting: VecDeque<WaitingBlock>,
}

#[derive(Clone)]
struct WaitingBlock {
    block: FloatedBlock,
    page_after: usize,
}

pub(in crate::pages) fn pages_of(
    items: Vec<FlowItem>,
    geometry: &Geometry,
    line_breaker: LineBreaker,
) -> Vec<Page> {
    let pages = PagesInWork::with(geometry);
    let position = Position::CHAPTER_START;
    let flow = FlowOnPages {
        areas: FloatedAreas::on_page(position.page, pages.room),
        page_ends: PageEnds::on_page(position.page),
        pages,
        line_breaker,
        position,
        height_so_far: Pixels::ZERO,
        waiting: VecDeque::new(),
    };
    let (mut flow, _) = place_all(
        flow,
        items,
        TopMargin::JoinsMarginsInside,
        PageEndsInside::Allowed,
    );
    while !flow.waiting.is_empty() {
        flow.break_page();
    }
    flow.pages.with_characters()
}

impl FlowOnPages<'_> {
    fn turn_to_page_of_position(&mut self) {
        self.areas.turn_to(self.position.page);
        self.page_ends.turn_to(self.position.page);
    }

    fn start_page_of_position(&mut self) {
        self.turn_to_page_of_position();
        self.position.is_on_page |= self.areas.holds_any();
        while let Some(waiting) = self.waiting.pop_front() {
            match self.areas.place(&waiting.block, self.pages.room.top) {
                Some(spot) => self.put_floated(waiting.block, spot, waiting.page_after),
                None => return self.waiting.push_front(waiting),
            }
        }
    }

    fn room_below(&self, top: Pixels) -> Pixels {
        self.pages.room.bottom - top
    }

    fn lower_to(&mut self, top: Pixels) {
        let next_top = self.position.next_top();
        if top > next_top {
            self.position.lower_to(top);
            self.height_so_far += top - next_top;
        }
    }

    fn place_or_wait(&mut self, block: FloatedBlock, spot: Option<Spot>) {
        match spot {
            Some(spot) => {
                self.pages.settle_waiting_blocks(&mut self.position);
                self.put_floated(block, spot, self.position.page);
            }
            None => self.waiting.push_back(WaitingBlock {
                block,
                page_after: self.position.page,
            }),
        }
    }

    fn put_floated(&mut self, block: FloatedBlock, spot: Spot, page_after: usize) {
        let page = self.position.page;
        let character_after = block.characters.end;
        let run_count_before = self.pages.runs.len();
        let (side, edges, margin_below) = (block.side, block.edges_at(spot), block.margin_below);
        let stack = block.stack_at(spot);
        self.position.is_on_page = true;
        self.pages.add_pages_up_to(page);
        if fits(stack.content_height(), self.room_below(spot.top)) {
            let top = self.pages.geometry.first_row_top + spot.top;
            self.pages.put_items(stack.items, page, top);
        } else {
            let start = Position {
                page,
                used: spot.top,
                ..Position::CHAPTER_START
            };
            let end = self.pages.place(stack.items, start, None);
            self.areas
                .go_on(side, &edges, end.page, end.next_top() + margin_below);
        }
        for run in &mut self.pages.runs[run_count_before..] {
            run.is_carried_over = run.page > page_after;
        }
        self.pages.start_run(character_after, page_after);
    }

    fn keep_space_that_fits_above(&mut self, height: Pixels) {
        self.position
            .keep_space_that_fits_above(height, self.pages.room);
    }

    fn put_next_line(&mut self, text: &mut UnbrokenText, plan: LinePlan) {
        let LinePlan { areas, spots, line } = plan;
        self.areas = areas;
        for spot in spots {
            if let Some(block) = text.take_floated() {
                self.place_or_wait(block, spot);
            }
        }
        self.lower_to(line.top);
        let height = line.height();
        self.height_so_far += height;
        let top = self.pages.take_room_on_page(height, &mut self.position);
        let (line, lines_beside) = text.take_line(line, &mut self.areas);
        for line in std::iter::once(line).chain(lines_beside) {
            self.pages.put_line(line, self.position.page, top);
        }
    }

    fn has_to_clear_on_later_page(&self, clear: Clear) -> bool {
        let is_cleared = |waiting: &WaitingBlock| clear.clears(waiting.block.side);
        self.waiting.iter().any(is_cleared) || self.areas.goes_on_after_page(clear)
    }

    fn table_room(&self, piece: &Piece) -> Option<(Pixels, RoomBeside)> {
        (!self.has_to_clear_on_later_page(Clear::Both)).then(|| {
            self.areas.beside(
                self.position.next_top(),
                piece.item.height(),
                piece.containing,
                |_| false,
            )
        })
    }

    fn piece_room(&self, piece: &Piece) -> Option<(Pixels, RoomBeside)> {
        let height = piece.item.height() + piece.kept_below.unwrap_or(Pixels::ZERO);
        let (top, room) =
            self.areas
                .beside(self.position.next_top(), height, piece.containing, |room| {
                    piece.fits_in(room)
                });
        let stands_here = fits(height, self.room_below(top)) || !self.position.is_on_page;
        stands_here.then_some((top, room))
    }
}

impl Placer for FlowOnPages<'_> {
    fn page(&self) -> Option<usize> {
        Some(self.position.page)
    }

    fn choose_page_end(&mut self, page_end: EarlierPageEnd) {
        self.page_ends.choose(page_end);
    }

    fn line_breaker(&self) -> &LineBreaker<'_> {
        &self.line_breaker
    }

    fn add_space(&mut self, height: Pixels) {
        self.position = self.position.with_space(height);
        self.height_so_far += height;
    }

    fn break_page(&mut self) {
        self.position.go_to_next_page(self.pages.room);
        self.start_page_of_position();
    }

    fn place_next_line(
        &mut self,
        text: &mut UnbrokenText,
        page_end_above: PageEnd,
    ) -> Result<(), EarlierPageEnd> {
        if self.page_ends.is_chosen_here() {
            self.break_page();
        }
        loop {
            let floated_height = text
                .floated_before_line()
                .next()
                .map(FloatedBlock::least_height_on_page);
            if let Some(height) = floated_height {
                self.keep_space_that_fits_above(height);
            }
            let top = self.position.next_top();
            let is_page_empty = !self.position.is_on_page;
            let has_floated_before = floated_height.is_some();
            let is_page_full =
                !is_page_empty && !fits(text.least_line_height(), self.room_below(top));
            if is_page_full && !has_floated_before {
                self.page_ends.refuse_worse_than_earlier(page_end_above)?;
                self.break_page();
                continue;
            }
            let plan = text.plan_line(top, &self.areas, &self.line_breaker);
            if !is_page_empty && text.has_first_letter_waiting(&plan) {
                self.page_ends.refuse_worse_than_earlier(page_end_above)?;
                self.break_page();
                continue;
            }
            let line_top = plan.line.top;
            let height = plan.line.height() + text.kept_below(&plan.line);
            if fits(height, self.room_below(line_top)) {
                break self.put_next_line(text, plan);
            }
            if is_page_empty {
                self.keep_space_that_fits_above(height);
                if self.position.next_top() < top {
                    continue;
                }
                if !has_floated_before {
                    break self.put_next_line(text, plan);
                }
            }
            self.page_ends.refuse_worse_than_earlier(page_end_above)?;
            if is_page_empty || line_top > top {
                while let Some(block) = text.take_floated_before_line() {
                    self.place_floated(block);
                }
            }
            self.break_page();
        }
        self.page_ends.pass_solid(page_end_above);
        Ok(())
    }

    fn place_piece(&mut self, piece: Piece, page_end_above: PageEnd) -> Result<(), EarlierPageEnd> {
        if self.page_ends.is_chosen_here() {
            self.break_page();
        }
        loop {
            let room_here = self
                .piece_room(&piece)
                .or_else(|| self.table_room(&piece).filter(|_| piece.is_table()));
            let Some((top, room)) = room_here else {
                self.page_ends.refuse_worse_than_earlier(page_end_above)?;
                self.break_page();
                continue;
            };
            self.lower_to(top);
            self.height_so_far += piece.item.height();
            let kept_below = piece.kept_below;
            match piece.item_in(&room) {
                Item::Table(rows) => {
                    let page_before = self.position.page;
                    let is_kept_together = rows.is_kept_together;
                    let table = self.pages.place_rows(*rows, self.position, kept_below);
                    if table.first_page > page_before {
                        self.page_ends.refuse_worse_than_earlier(page_end_above)?;
                    } else if is_kept_together && table.end.page > page_before {
                        self.page_ends.refuse_cut_in_kept_table(page_end_above)?;
                    }
                    self.position = table.end;
                }
                item => {
                    self.position = self.pages.place(vec![item], self.position, kept_below);
                }
            }
            self.turn_to_page_of_position();
            match self.position.is_on_page {
                true => self.page_ends.pass_solid(page_end_above),
                false => self.page_ends.pass_solid_with_nothing_on_page(),
            }
            return Ok(());
        }
    }

    fn place_floated(&mut self, block: FloatedBlock) {
        self.keep_space_that_fits_above(block.least_height_on_page());
        let spot = self.areas.place(&block, self.position.next_top());
        self.place_or_wait(block, spot);
    }

    fn start_decoration(&mut self, block: DecoratedBlock) {
        self.pages.start_block(block, &mut self.position);
    }

    fn end_decoration(&mut self) {
        let page_before = self.position.page;
        self.pages.end_block(None, &mut self.position);
        if self.position.page > page_before {
            self.start_page_of_position();
        }
    }

    fn has_to_clear(&self, clear: Clear, space_above: Pixels) -> bool {
        let top = self.position.with_space(space_above).next_top();
        self.has_to_clear_on_later_page(clear) || self.areas.is_any_below(clear, top)
    }

    fn clear(&mut self, clear: Clear, page_end_above: PageEnd) -> Result<(), EarlierPageEnd> {
        while self.has_to_clear_on_later_page(clear) {
            self.page_ends.refuse_worse_than_earlier(page_end_above)?;
            self.break_page();
        }
        if let Some(bottom) = self.areas.lowest_bottom(clear) {
            self.lower_to(bottom);
        }
        Ok(())
    }

    fn height_so_far(&self) -> Pixels {
        self.height_so_far
    }
}
