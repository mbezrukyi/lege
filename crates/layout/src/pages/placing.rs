use content::Clear;

use super::decorated_block::DecoratedBlock;
use super::floated_blocks::FloatedBlock;
use super::flow_items::{FlowItem, Piece, keep_room_below_last_lines};
use super::margins::Margins;
use super::unbroken_text::UnbrokenText;
use crate::Pixels;

pub(super) trait Placer {
    fn add_space(&mut self, height: Pixels);

    fn break_page(&mut self);

    fn place_next_line(&mut self, text: &mut UnbrokenText);

    fn place_piece(&mut self, piece: Piece);

    fn place_floated(&mut self, block: FloatedBlock);

    fn start_decoration(&mut self, block: DecoratedBlock);

    fn end_decoration(&mut self);

    fn has_to_clear(&self, clear: Clear, space_above: Pixels) -> bool;

    fn clear(&mut self, clear: Clear);

    fn height_so_far(&self) -> Pixels;
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum TopMargin {
    JoinsMarginsInside,
    StaysApart,
}

struct Placing<'a, P> {
    placer: &'a mut P,
    margins: Margins,
    margins_end_with_block: Option<usize>,
    at_block_top: Vec<AtBlockTop>,
    open_blocks: Vec<OpenBlock>,
    settled_count: usize,
    height_starts: Vec<Pixels>,
}

struct OpenBlock {
    settled_count_before: usize,
    margin_top: Pixels,
    clear_index: Option<usize>,
}

enum AtBlockTop {
    Floated(Box<FloatedBlock>),
    Clear {
        clear: Clear,
        margins_before: Margins,
    },
    DecorationStart(Box<DecoratedBlock>),
    HeightStart,
}

pub(super) fn place_all(
    placer: &mut impl Placer,
    mut items: Vec<FlowItem>,
    top_margin: TopMargin,
) -> Pixels {
    keep_room_below_last_lines(&mut items);
    let mut placing = Placing {
        placer,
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
    for item in items {
        placing.place(item);
    }
    if !placing.at_block_top.is_empty() {
        placing.settle_margins_so_far();
    }
    placing.margins.unsettled_space()
}

impl<P: Placer> Placing<'_, P> {
    fn place(&mut self, item: FlowItem) {
        match item {
            FlowItem::BlockStart { margin_top, clear } => self.start_block(margin_top, clear),
            FlowItem::BlockEnd { margin_bottom } => self.end_block(margin_bottom),
            FlowItem::DecorationStart(block) => {
                self.at_block_top.push(AtBlockTop::DecorationStart(block));
            }
            FlowItem::DecorationEnd => self.end_decoration(),
            FlowItem::HeightStart if self.is_block_top_open() => {
                self.at_block_top.push(AtBlockTop::HeightStart);
            }
            FlowItem::HeightStart => self.height_starts.push(self.placer.height_so_far()),
            FlowItem::HeightEnd(height) => self.end_height(height),
            FlowItem::Space(height) => {
                self.settle_margins();
                self.placer.add_space(height);
            }
            FlowItem::PageBreak => {
                if !self.at_block_top.is_empty() {
                    self.settle_margins_so_far();
                }
                self.forget_margins();
                self.settled_count += 1;
                self.placer.break_page();
            }
            FlowItem::Text(mut text) => {
                self.settle_margins();
                while !text.is_finished() {
                    self.placer.place_next_line(&mut text);
                    while let Some(block) = text.take_floated_before_line() {
                        self.placer.place_floated(block);
                    }
                }
            }
            FlowItem::Piece(piece) => {
                self.settle_margins();
                self.placer.place_piece(*piece);
            }
            FlowItem::Floated(block) => {
                let is_block_top_open = self.is_block_top_open();
                self.at_block_top.push(AtBlockTop::Floated(block));
                if !is_block_top_open {
                    self.settle_margins_so_far();
                }
            }
        }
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

    fn end_block(&mut self, margin_bottom: Pixels) {
        let is_empty = self.is_block_top_open();
        let Some(block) = self.open_blocks.pop() else {
            return;
        };
        let block_count = self.open_blocks.len();
        if is_empty && let Some(clear_index) = block.clear_index {
            match self.first_to_clear() {
                Some(first) if first == clear_index => {
                    self.settle_margins();
                    self.margins.add(block.margin_top);
                    self.margins.use_up();
                    self.margins.add(margin_bottom);
                    self.margins_end_with_block = Some(block_count);
                    return;
                }
                Some(_) => {}
                None => {
                    self.at_block_top.remove(clear_index);
                }
            }
        }
        if is_empty && !self.is_block_top_open() && !self.at_block_top.is_empty() {
            self.settle_margins_so_far();
        }
        if self.margins_end_with_block == Some(block_count + 1) {
            self.margins.keep_space_and_start_again();
            self.margins_end_with_block = None;
        }
        self.margins.add(margin_bottom);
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

    fn end_height(&mut self, height: Pixels) {
        if self.is_block_top_open() {
            self.settle_margins();
        }
        let start = self.height_starts.pop().unwrap_or_default();
        let missing = height - (self.placer.height_so_far() - start);
        if missing > Pixels::ZERO {
            self.placer.add_space(missing);
            self.forget_margins();
        }
    }

    fn is_block_top_open(&self) -> bool {
        let settled_count_before = self
            .open_blocks
            .last()
            .map_or(0, |block| block.settled_count_before);
        settled_count_before == self.settled_count
    }

    fn settle_margins(&mut self) {
        self.settle_margins_so_far();
        self.forget_margins();
    }

    fn settle_margins_so_far(&mut self) {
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
                AtBlockTop::Floated(block) => self.placer.place_floated(*block),
                AtBlockTop::Clear { clear, .. } => {
                    if first_to_clear == Some(index) {
                        self.add_space(space_taken_back);
                    }
                    self.placer.clear(clear);
                }
                AtBlockTop::DecorationStart(block) => self.placer.start_decoration(*block),
                AtBlockTop::HeightStart => self.height_starts.push(self.placer.height_so_far()),
            }
        }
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
