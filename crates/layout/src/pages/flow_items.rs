use std::slice;

use content::{Clear, Length, Sides};

use super::filling::fits;
use super::floated_blocks::{FloatedBlock, RoomBeside};
use super::unbroken_text::UnbrokenText;
use super::{Frame, Item, Lane, first_line, left_in};
use crate::Pixels;

pub(super) enum FlowItem {
    BlockStart { margin_top: Pixels, clear: Clear },
    BlockEnd { margin_bottom: Pixels },
    HeightStart,
    HeightEnd(Pixels),
    Space(Pixels),
    PageBreak,
    Text(Box<UnbrokenText>),
    Piece(Box<Piece>),
    Floated(Box<FloatedBlock>),
}

pub(super) struct Piece {
    pub(super) item: Item,
    pub(super) containing: Frame,
    pub(super) left: Pixels,
    pub(super) width: Pixels,
    pub(super) least_width: Pixels,
    pub(super) margin: Sides<Length>,
    pub(super) margin_right: Pixels,
    pub(super) lane: Lane,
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
        let width = match (&self.item, room.is_narrowed_at_right) {
            (Item::Rule { .. }, _) => {
                let right = room.frame.right().min(self.left + self.width);
                right - room.frame.left.max(self.left)
            }
            (_, true) => room.frame.width,
            (_, false) => room.frame.width + self.margin_right,
        };
        fits(self.least_width, width)
    }

    pub(super) fn item_in(mut self, room: &RoomBeside) -> Item {
        if !room.is_narrowed() {
            return self.item;
        }
        if let Item::Rule {
            horizontal_rule, ..
        } = &mut self.item
        {
            horizontal_rule.narrow_to(room.frame);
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
