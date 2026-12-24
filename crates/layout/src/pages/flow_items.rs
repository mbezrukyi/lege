use std::slice;

use content::{Clear, Length, Sides};

use super::decorated_block::DecoratedBlock;
use super::filling::fits;
use super::floated_blocks::{FloatedBlock, RoomBeside};
use super::margins::Margins;
use super::unbroken_text::UnbrokenText;
use super::{Frame, Item, Lane, first_line, left_in};
use crate::Pixels;

#[derive(Clone)]
pub(super) enum FlowItem {
    BlockStart { margin_top: Pixels, clear: Clear },
    BlockEnd { margin_bottom: Pixels },
    DecorationStart(Box<DecoratedBlock>),
    DecorationEnd,
    HeightStart,
    HeightEnd(Pixels),
    Space(Pixels),
    PageBreak,
    PageEndAvoided,
    KeptWholeStart,
    KeptWholeEnd,
    Text(Box<UnbrokenText>),
    Piece(Box<Piece>),
    Floated(Box<FloatedBlock>),
}

#[derive(Clone)]
pub(super) struct Piece {
    pub(super) item: Item,
    pub(super) containing: Frame,
    pub(super) left: Pixels,
    pub(super) width: Pixels,
    pub(super) margin: Sides<Length>,
    pub(super) margin_right: Pixels,
    pub(super) lane: Lane,
    pub(super) kept_below: Option<Pixels>,
    pub(super) width_beside_floated: WidthBesideFloated,
}

#[derive(Clone, Copy)]
pub(super) enum WidthBesideFloated {
    Kept,
    Narrowed { least: Pixels },
}

pub(super) enum FirstLineHolder<'a> {
    Text(&'a mut UnbrokenText),
    Item(&'a mut Item),
}

impl Piece {
    pub(super) fn is_table(&self) -> bool {
        matches!(self.item, Item::Table(_))
    }

    pub(super) fn fits_in(&self, room: &RoomBeside) -> bool {
        match (self.width_beside_floated, room.is_narrowed_at_right) {
            (WidthBesideFloated::Narrowed { least }, _) => {
                let right = room.frame.right().min(self.left + self.width);
                fits(least, right - room.frame.left.max(self.left))
            }
            (WidthBesideFloated::Kept, true) => fits(self.width, room.frame.width),
            (WidthBesideFloated::Kept, false) => {
                fits(self.width, room.frame.width + self.margin_right)
            }
        }
    }

    pub(super) fn item_in(mut self, room: &RoomBeside) -> Item {
        if !room.is_narrowed() {
            return self.item;
        }
        if let WidthBesideFloated::Narrowed { .. } = self.width_beside_floated
            && let Item::EmptyBlock { block, .. } = &mut self.item
        {
            block.narrow_to(room.frame);
            return self.item;
        }
        let distance = left_in(room.frame, self.width, &self.margin) - self.left;
        self.item.move_right(distance, room.lane_in(self.lane));
        self.item
    }
}

pub(super) fn first_line_holder(items: &mut [FlowItem]) -> Option<FirstLineHolder<'_>> {
    items.iter_mut().find_map(|item| match item {
        FlowItem::Text(text) => Some(FirstLineHolder::Text(text)),
        FlowItem::Piece(piece) => first_line(slice::from_mut(&mut piece.item))
            .is_some()
            .then_some(FirstLineHolder::Item(&mut piece.item)),
        _ => None,
    })
}

pub(super) fn keep_room_below_last_lines(items: &mut [FlowItem]) {
    let mut room_below: Option<RoomBelow> = None;
    let take_room = |room_below: &mut Option<RoomBelow>| Some(room_below.take()?.height());
    for item in items.iter_mut().rev() {
        match item {
            FlowItem::DecorationEnd => {
                room_below.get_or_insert_default();
            }
            FlowItem::BlockEnd { margin_bottom } => {
                if let Some(margins) = room_below.as_mut().and_then(|room| room.margins.as_mut()) {
                    margins.add(*margin_bottom);
                }
            }
            FlowItem::Space(height) => {
                if let Some(room) = &mut room_below {
                    *room = RoomBelow {
                        settled: room.height() + *height,
                        margins: Some(Margins::default()),
                    };
                }
            }
            FlowItem::HeightEnd(_)
            | FlowItem::PageEndAvoided
            | FlowItem::KeptWholeStart
            | FlowItem::KeptWholeEnd => {}
            FlowItem::Text(text) => text.kept_below_last_line = take_room(&mut room_below),
            FlowItem::Piece(piece) => piece.kept_below = take_room(&mut room_below),
            FlowItem::BlockStart { .. }
            | FlowItem::DecorationStart(_)
            | FlowItem::HeightStart
            | FlowItem::PageBreak
            | FlowItem::Floated(_) => room_below = None,
        }
    }
}

#[derive(Default)]
struct RoomBelow {
    settled: Pixels,
    margins: Option<Margins>,
}

impl RoomBelow {
    fn height(&self) -> Pixels {
        let margin = self.margins.as_ref().map(Margins::unsettled_space);
        self.settled + margin.unwrap_or(Pixels::ZERO)
    }
}
