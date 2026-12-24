use std::rc::Rc;

use content::{BreakInside, Clear};

use super::decorated_block::DecoratedBlock;
use super::floated_blocks::FloatedBlock;
use super::flow_items::{FlowItem, Piece, keep_room_below_last_lines};
use super::margins::Margins;
use super::page_ends::{EarlierPageEnd, PageEnd};
use super::unbroken_text::UnbrokenText;
use crate::Pixels;
use crate::line_breaking::LineBreaker;

pub(super) trait Placer: Clone {
    fn page(&self) -> Option<usize>;

    fn choose_page_end(&mut self, page_end: EarlierPageEnd);

    fn end_page_where_chosen(&mut self);

    fn line_breaker(&self) -> &LineBreaker<'_>;

    fn add_space(&mut self, height: Pixels);

    fn break_page(&mut self);

    fn place_next_line(
        &mut self,
        text: &mut UnbrokenText,
        page_end_above: PageEnd,
    ) -> Result<(), EarlierPageEnd>;

    fn place_piece(&mut self, piece: Piece, page_end_above: PageEnd) -> Result<(), EarlierPageEnd>;

    fn place_floated(&mut self, block: FloatedBlock);

    fn start_decoration(&mut self, block: DecoratedBlock);

    fn end_decoration(&mut self);

    fn has_to_clear(&self, clear: Clear, space_above: Pixels) -> bool;

    fn clear(&mut self, clear: Clear, page_end_above: PageEnd) -> Result<(), EarlierPageEnd>;

    fn height_so_far(&self) -> Pixels;
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum TopMargin {
    JoinsMarginsInside,
    StaysApart,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum PageEndsInside {
    Allowed,
    Avoided,
}

impl PageEndsInside {
    pub(super) fn with(self, break_inside: BreakInside) -> PageEndsInside {
        match break_inside {
            BreakInside::Auto => self,
            BreakInside::Avoid => PageEndsInside::Avoided,
        }
    }
}

#[derive(Clone)]
struct Placing<P> {
    placer: P,
    items: Rc<[FlowItem]>,
    next_item: usize,
    text: Option<Box<UnbrokenText>>,
    lines_in_block: usize,
    page_end_between_blocks: PageEnd,
    blocks_kept_whole: Vec<BlockKeptWhole>,
    margins: Margins,
    margins_end_with_block: Option<usize>,
    at_block_top: Vec<AtBlockTop>,
    open_blocks: Vec<OpenBlock>,
    settled_count: usize,
    height_starts: Vec<Pixels>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum BlockKeptWhole {
    WithNothingOnPage,
    WithPartOnPage,
}

#[derive(Clone, Copy)]
struct OpenBlock {
    settled_count_before: usize,
    margin_top: Pixels,
    clear_index: Option<usize>,
}

#[derive(Clone)]
enum AtBlockTop {
    Floated(Box<FloatedBlock>),
    Clear {
        clear: Clear,
        margins_before: Margins,
    },
    DecorationStart(Box<DecoratedBlock>),
    HeightStart,
}

pub(super) fn place_all<P: Placer>(
    placer: P,
    mut items: Vec<FlowItem>,
    top_margin: TopMargin,
    page_ends_inside: PageEndsInside,
) -> (P, Pixels) {
    keep_room_below_last_lines(&mut items);
    let mut placing = Placing {
        placer,
        items: Rc::from(items),
        next_item: 0,
        text: None,
        lines_in_block: 0,
        page_end_between_blocks: PageEnd::Allowed,
        blocks_kept_whole: match page_ends_inside {
            PageEndsInside::Allowed => Vec::new(),
            PageEndsInside::Avoided => vec![BlockKeptWhole::WithNothingOnPage],
        },
        margins: Margins::default(),
        margins_end_with_block: None,
        at_block_top: Vec::new(),
        open_blocks: Vec::new(),
        settled_count: match top_margin {
            TopMargin::JoinsMarginsInside => 0,
            TopMargin::StaysApart => 1,
        },
        height_starts: Vec::new(),
    };
    let mut at_page_start = placing.clone();
    while !placing.is_finished() {
        if placing.placer.page() != at_page_start.placer.page() {
            at_page_start = placing.clone();
        }
        if let Err(page_end) = placing.place_next() {
            placing = at_page_start.clone();
            placing.placer.choose_page_end(page_end);
        }
    }
    let margin_below = placing.margins.unsettled_space();
    (placing.placer, margin_below)
}

impl<P: Placer> Placing<P> {
    fn is_finished(&self) -> bool {
        self.text.is_none() && self.next_item == self.items.len() && self.at_block_top.is_empty()
    }

    fn place_next(&mut self) -> Result<(), EarlierPageEnd> {
        if let Some(text) = self.text.take() {
            return self.place_next_line(text);
        }
        let Some(item) = self.items.get(self.next_item).cloned() else {
            return self.settle_margins_so_far();
        };
        self.next_item += 1;
        self.place(item)
    }

    fn place_next_line(&mut self, mut text: Box<UnbrokenText>) -> Result<(), EarlierPageEnd> {
        let page_end_above = self.page_end_above_line(&text);
        self.placer.place_next_line(&mut text, page_end_above)?;
        self.pass_solid();
        self.lines_in_block += 1;
        while let Some(block) = text.take_floated_before_line() {
            self.placer.place_floated(block);
        }
        if !text.is_finished() {
            self.text = Some(text);
        }
        Ok(())
    }

    fn page_end_above_line(&self, text: &UnbrokenText) -> PageEnd {
        let line_breaker = self.placer.line_breaker();
        if self.lines_in_block > 0 && !text.leaves_enough_lines(self.lines_in_block, line_breaker) {
            return PageEnd::LeavesTooFewLines;
        }
        self.page_end_here()
    }

    fn page_end_here(&self) -> PageEnd {
        match self
            .blocks_kept_whole
            .contains(&BlockKeptWhole::WithPartOnPage)
        {
            true => PageEnd::Avoided,
            false => self.page_end_between_blocks,
        }
    }

    fn pass_solid(&mut self) {
        self.page_end_between_blocks = PageEnd::Allowed;
        self.blocks_kept_whole.fill(BlockKeptWhole::WithPartOnPage);
    }

    fn place(&mut self, item: FlowItem) -> Result<(), EarlierPageEnd> {
        match item {
            FlowItem::PageEndAvoided => self.page_end_between_blocks = PageEnd::Avoided,
            FlowItem::KeptWholeStart => self
                .blocks_kept_whole
                .push(BlockKeptWhole::WithNothingOnPage),
            FlowItem::KeptWholeEnd => {
                self.blocks_kept_whole.pop();
            }
            FlowItem::BlockStart { margin_top, clear } => self.start_block(margin_top, clear),
            FlowItem::BlockEnd { margin_bottom } => self.end_block(margin_bottom)?,
            FlowItem::DecorationStart(block) => {
                self.at_block_top.push(AtBlockTop::DecorationStart(block));
            }
            FlowItem::DecorationEnd => self.end_decoration(),
            FlowItem::HeightStart if self.is_block_top_open() => {
                self.at_block_top.push(AtBlockTop::HeightStart);
            }
            FlowItem::HeightStart => self.height_starts.push(self.placer.height_so_far()),
            FlowItem::HeightEnd(height) => self.end_height(height)?,
            FlowItem::Space(height) => {
                self.settle_margins()?;
                self.placer.add_space(height);
            }
            FlowItem::PageBreak => {
                if !self.at_block_top.is_empty() {
                    self.settle_margins_so_far()?;
                }
                self.forget_margins();
                self.settled_count += 1;
                self.placer.break_page();
                self.page_end_between_blocks = PageEnd::Allowed;
                self.blocks_kept_whole
                    .fill(BlockKeptWhole::WithNothingOnPage);
            }
            FlowItem::Text(text) => {
                self.settle_margins()?;
                if text.block_lines.starts_block {
                    self.lines_in_block = 0;
                }
                self.text = Some(text);
            }
            FlowItem::Piece(piece) => {
                self.settle_margins()?;
                self.placer.place_piece(*piece, self.page_end_here())?;
                self.pass_solid();
            }
            FlowItem::Floated(block) => {
                let is_block_top_open = self.is_block_top_open();
                self.at_block_top.push(AtBlockTop::Floated(block));
                if !is_block_top_open {
                    self.settle_margins_so_far()?;
                }
            }
        }
        Ok(())
    }

    fn start_block(&mut self, margin_top: Pixels, clear: Clear) {
        let has_clear = clear != Clear::None;
        self.open_blocks.push(OpenBlock {
            settled_count_before: self.settled_count,
            margin_top,
            clear_index: has_clear.then_some(self.at_block_top.len()),
        });
        if has_clear {
            self.at_block_top.push(AtBlockTop::Clear {
                clear,
                margins_before: self.margins,
            });
        }
        self.margins.add(margin_top);
    }

    fn end_block(&mut self, margin_bottom: Pixels) -> Result<(), EarlierPageEnd> {
        let is_empty = self.is_block_top_open();
        let Some(block) = self.open_blocks.pop() else {
            return Ok(());
        };
        let block_count = self.open_blocks.len();
        if is_empty && let Some(clear_index) = block.clear_index {
            match self.first_to_clear() {
                Some(first) if first == clear_index => {
                    self.settle_margins()?;
                    self.margins.add(block.margin_top);
                    self.margins.use_up();
                    self.margins.add(margin_bottom);
                    self.margins_end_with_block = Some(block_count);
                    return Ok(());
                }
                Some(_) => {}
                None => {
                    self.at_block_top.remove(clear_index);
                }
            }
        }
        if is_empty && !self.is_block_top_open() && !self.at_block_top.is_empty() {
            self.settle_margins_so_far()?;
        }
        if self.margins_end_with_block == Some(block_count + 1) {
            self.margins.keep_space_and_start_again();
            self.margins_end_with_block = None;
        }
        self.margins.add(margin_bottom);
        Ok(())
    }

    fn first_to_clear(&self) -> Option<usize> {
        let space_above = self.margins.unsettled_space();
        let has_to_clear = |index: usize, clear: Clear| {
            let is_below_waiting = self.at_block_top[..index].iter().any(|waiting| {
                matches!(waiting, AtBlockTop::Floated(block) if block.is_cleared_by(clear))
            });
            is_below_waiting || self.placer.has_to_clear(clear, space_above)
        };
        self.at_block_top
            .iter()
            .enumerate()
            .find_map(|(index, waiting)| match waiting {
                AtBlockTop::Clear { clear, .. } => has_to_clear(index, *clear).then_some(index),
                AtBlockTop::Floated(_)
                | AtBlockTop::DecorationStart(_)
                | AtBlockTop::HeightStart => None,
            })
    }

    fn end_decoration(&mut self) {
        let waiting_start = self
            .at_block_top
            .iter()
            .rposition(|waiting| matches!(waiting, AtBlockTop::DecorationStart(_)));
        match waiting_start {
            Some(index) => {
                self.at_block_top.remove(index);
            }
            None => {
                let distance_to_bottom =
                    match self.margins_end_with_block == Some(self.open_blocks.len()) {
                        true => self.margins.unsettled_space(),
                        false => -self.margins.settled_space(),
                    };
                self.add_space(distance_to_bottom);
                self.placer.end_decoration();
                self.add_space(-distance_to_bottom);
            }
        }
    }

    fn end_height(&mut self, height: Pixels) -> Result<(), EarlierPageEnd> {
        if self.is_block_top_open() {
            self.settle_margins()?;
        }
        let start = self.height_starts.pop().unwrap_or_default();
        let missing = height - (self.placer.height_so_far() - start);
        if missing > Pixels::ZERO {
            self.placer.add_space(missing);
            self.forget_margins();
        }
        Ok(())
    }

    fn is_block_top_open(&self) -> bool {
        let settled_count_before = self
            .open_blocks
            .last()
            .map_or(0, |block| block.settled_count_before);
        settled_count_before == self.settled_count
    }

    fn settle_margins(&mut self) -> Result<(), EarlierPageEnd> {
        self.settle_margins_so_far()?;
        self.forget_margins();
        Ok(())
    }

    fn settle_margins_so_far(&mut self) -> Result<(), EarlierPageEnd> {
        let first_to_clear = self.first_to_clear();
        let waiting = std::mem::take(&mut self.at_block_top);
        let margins_above = match first_to_clear.map(|index| &waiting[index]) {
            Some(AtBlockTop::Clear { margins_before, .. }) => *margins_before,
            _ => self.margins,
        };
        let space = margins_above.unsettled_space();
        let space_taken_back = (self.margins.unsettled_space() - space).min(Pixels::ZERO);
        self.margins.use_up();
        self.add_space(space);
        self.settled_count += 1;
        for (index, waiting) in waiting.into_iter().enumerate() {
            match waiting {
                AtBlockTop::Floated(block) => {
                    if block.only_line().is_some() {
                        self.placer.end_page_where_chosen();
                    }
                    self.placer.place_floated(*block);
                }
                AtBlockTop::Clear { clear, .. } => {
                    if first_to_clear == Some(index) {
                        self.add_space(space_taken_back);
                    }
                    self.placer.clear(clear, self.page_end_here())?;
                }
                AtBlockTop::DecorationStart(block) => self.placer.start_decoration(*block),
                AtBlockTop::HeightStart => self.height_starts.push(self.placer.height_so_far()),
            }
        }
        Ok(())
    }

    fn add_space(&mut self, height: Pixels) {
        if height != Pixels::ZERO {
            self.placer.add_space(height);
        }
    }

    fn forget_margins(&mut self) {
        self.margins = Margins::default();
        self.margins_end_with_block = None;
    }
}
