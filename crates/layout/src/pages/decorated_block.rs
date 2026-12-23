use std::ops::Range;

use super::table_look::Slice;
use super::{Frame, Item, Page};
use crate::Pixels;
use crate::decoration::Look;
use crate::wide_tables::Part;

#[derive(Clone)]
pub(super) struct DecoratedBlock {
    pub(super) sides: Range<Pixels>,
    pub(super) look: Look,
    pub(super) wide_table_part: Option<Part>,
}

impl DecoratedBlock {
    pub(super) fn move_right(&mut self, distance: Pixels) {
        self.sides = self.sides.start + distance..self.sides.end + distance;
        if let Some(part) = &mut self.wide_table_part {
            part.move_right(distance);
        }
    }

    pub(super) fn narrow_to(&mut self, frame: Frame) {
        let left = self.sides.start.max(frame.left);
        self.sides = left..self.sides.end.min(frame.right()).max(left);
    }

    pub(super) fn draw_on(&self, page: &mut Page, slice: &Slice) {
        if slice.bottom <= slice.top {
            return;
        }
        let look = Look {
            edges: slice.open_at_cuts(self.look.edges),
            ..self.look
        };
        look.draw(
            &self.sides,
            &slice.heights(),
            self.wide_table_part.as_ref(),
            &mut page.grounds,
            &mut page.borders,
        );
    }
}

pub(super) fn end_decoration_in(items: &mut Vec<Item>) {
    let is_space = |item: &Item| matches!(item, Item::Space(_));
    let last_not_space = items.iter().rposition(|item| !is_space(item));
    if let Some(index) = last_not_space
        && let Item::DecorationStart(block) = &items[index]
    {
        let block = block.clone();
        let height = items[index + 1..]
            .iter()
            .fold(Pixels::ZERO, |height, item| height + item.height());
        if height > Pixels::ZERO {
            items.truncate(index);
            items.push(Item::EmptyBlock { block, height });
        } else {
            items.remove(index);
        }
    } else {
        items.push(Item::DecorationEnd);
    }
}
