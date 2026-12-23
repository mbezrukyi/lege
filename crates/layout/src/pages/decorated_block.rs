use std::ops::Range;

use content::Sides;

use super::table_look::Slice;
use super::{Frame, Item, Page};
use crate::Pixels;
use crate::decoration::{DecoratedPart, Look};
use crate::painting::{Area, Whole};
use crate::wide_tables::Part;

#[derive(Clone)]
pub(super) struct DecoratedBlock {
    pub(super) sides: Range<Pixels>,
    pub(super) look: Look,
    pub(super) padding: Sides<Pixels>,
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

    pub(super) fn draw_whole(&self, page: &mut Page, top: Pixels, height: Pixels) {
        let ground_count = page.grounds.len();
        self.draw_on(
            page,
            &Slice::whole(top, height),
            Whole::ThisPart,
            ground_count,
        );
    }

    pub(super) fn draw_on(
        &self,
        page: &mut Page,
        slice: &Slice,
        whole: Whole,
        grounds_below: usize,
    ) {
        if slice.bottom <= slice.top {
            return;
        }
        let area = Area {
            sides: self.sides.clone(),
            heights: slice.heights(),
        };
        let part = DecoratedPart {
            cut_sides: Sides {
                top: slice.is_cut_above,
                bottom: slice.is_cut_below,
                ..Sides::all(false)
            },
            whole,
            wide_table_part: self.wide_table_part.as_ref(),
            ..DecoratedPart::whole(area, self.padding)
        };
        page.borders.extend(self.look.borders_of(&part));
        page.grounds
            .splice(grounds_below..grounds_below, self.look.grounds_of(part));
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
