use content::Clear;

use super::decorated_block::{DecoratedBlock, end_decoration_in};
use super::filling::fits;
use super::floated_blocks::{FloatedAreas, FloatedBlock, Room, Spot};
use super::flow_items::{FlowItem, Piece};
use super::page_ends::{EarlierPageEnd, PageEnd, page_end_above_first_solid};
use super::placing::{PageEndsInside, Placer, TopMargin, place_all};
use super::unbroken_text::UnbrokenText;
use super::{Item, Stack};
use crate::Pixels;
use crate::line_breaking::LineBreaker;

#[derive(Clone)]
struct Strip<'a> {
    line_breaker: LineBreaker<'a>,
    stack: Stack,
    areas: FloatedAreas,
    uncut: Option<UncutPart>,
}

#[derive(Clone)]
struct UncutPart {
    first_item: usize,
    top: Pixels,
}

pub(super) fn stack_of(
    items: Vec<FlowItem>,
    line_breaker: LineBreaker,
    page_ends_inside: PageEndsInside,
) -> Stack {
    let strip = Strip {
        line_breaker,
        stack: Stack::default(),
        areas: FloatedAreas::on_page(0, Room::ENDLESS),
        uncut: None,
    };
    let (mut strip, margin_below) =
        place_all(strip, items, TopMargin::StaysApart, page_ends_inside);
    let content_height = strip.stack.height + strip.floated_height_left().max(Pixels::ZERO);
    if margin_below != Pixels::ZERO {
        strip.add_space(margin_below);
    }
    strip.end_uncut_part();
    Stack {
        margin_below: strip.stack.height - content_height,
        ..strip.stack
    }
}

impl Strip<'_> {
    fn push(&mut self, item: Item) {
        if !matches!(item, Item::Beside(_)) {
            self.close_uncut_part_when_passed();
        }
        self.stack.height += item.height();
        self.stack.items.push(item);
    }

    fn push_page_end(&mut self, page_end: PageEnd) {
        if page_end != PageEnd::Allowed {
            self.stack.items.push(Item::PageEnd(page_end));
        }
    }

    fn floated_height_left(&self) -> Pixels {
        self.areas
            .lowest_bottom(Clear::Both)
            .map_or(Pixels::ZERO, |bottom| bottom - self.stack.height)
    }

    fn close_uncut_part_when_passed(&mut self) {
        if !fits(self.floated_height_left(), Pixels::ZERO) {
            return;
        }
        if let Some(UncutPart { first_item, top }) = self.uncut.take() {
            let items = self.stack.items.split_off(first_item);
            self.push_page_end(page_end_above_first_solid(&items));
            self.stack.items.push(Item::Uncut(Stack {
                items,
                height: self.stack.height - top,
                ..Stack::default()
            }));
        }
    }

    fn end_uncut_part(&mut self) {
        self.close_uncut_part_when_passed();
        if self.uncut.is_some() {
            self.push(Item::Space(self.floated_height_left()));
            self.close_uncut_part_when_passed();
        }
    }

    fn lower_to(&mut self, top: Pixels) {
        if top > self.stack.height {
            self.add_space(top - self.stack.height);
        }
    }

    fn put_floated(&mut self, block: FloatedBlock, spot: Spot) {
        let top = self.stack.height;
        self.uncut.get_or_insert(UncutPart {
            first_item: self.stack.items.len(),
            top,
        });
        self.stack.items.push(Item::Floated {
            space_above: spot.top - top,
            stack: block.stack_at(spot),
        });
    }
}

impl Placer for Strip<'_> {
    fn page(&self) -> Option<usize> {
        None
    }

    fn choose_page_end(&mut self, _: EarlierPageEnd) {}

    fn end_page_where_chosen(&mut self) {}

    fn line_breaker(&self) -> &LineBreaker<'_> {
        &self.line_breaker
    }

    fn add_space(&mut self, height: Pixels) {
        let height_left = self.floated_height_left();
        if self.uncut.is_some() && height > height_left {
            self.push(Item::Space(height_left));
            self.push(Item::Space(height - height_left));
        } else {
            self.push(Item::Space(height));
        }
    }

    fn break_page(&mut self) {
        self.end_uncut_part();
        self.push(Item::PageBreak);
    }

    fn place_next_line(
        &mut self,
        text: &mut UnbrokenText,
        page_end_above: PageEnd,
    ) -> Result<(), EarlierPageEnd> {
        self.close_uncut_part_when_passed();
        let plan = text.plan_line(self.stack.height, &self.areas, &self.line_breaker);
        self.areas = plan.areas;
        let mut spots = plan.spots.into_iter().flatten();
        while let Some(block) = text.take_floated_before_line()
            && let Some(spot) = spots.next()
        {
            self.put_floated(block, spot);
        }
        self.lower_to(plan.line.top);
        for spot in spots {
            if let Some(block) = text.take_floated() {
                self.put_floated(block, spot);
            }
        }
        let (line, lines_beside) = text.take_line(plan.line, &mut self.areas);
        self.close_uncut_part_when_passed();
        self.push_page_end(page_end_above);
        self.push(Item::Line(line));
        for line in lines_beside {
            self.push(Item::Beside(line));
        }
        Ok(())
    }

    fn place_piece(&mut self, piece: Piece, page_end_above: PageEnd) -> Result<(), EarlierPageEnd> {
        let (top, room) = self.areas.beside(
            self.stack.height,
            piece.item.height(),
            piece.containing,
            |room| piece.fits_in(room),
        );
        self.lower_to(top);
        self.close_uncut_part_when_passed();
        self.push_page_end(page_end_above);
        self.push(piece.item_in(&room));
        Ok(())
    }

    fn place_floated(&mut self, block: FloatedBlock) {
        self.close_uncut_part_when_passed();
        if let Some(spot) = self.areas.place(&block, self.stack.height) {
            self.put_floated(block, spot);
        }
    }

    fn start_decoration(&mut self, block: DecoratedBlock) {
        self.push(Item::DecorationStart(block));
    }

    fn end_decoration(&mut self) {
        self.close_uncut_part_when_passed();
        end_decoration_in(&mut self.stack.items);
    }

    fn has_to_clear(&self, clear: Clear, space_above: Pixels) -> bool {
        self.areas
            .is_any_below(clear, self.stack.height + space_above)
    }

    fn clear(&mut self, clear: Clear, _: PageEnd) -> Result<(), EarlierPageEnd> {
        if let Some(bottom) = self.areas.lowest_bottom(clear) {
            self.lower_to(bottom);
        }
        Ok(())
    }

    fn height_so_far(&self) -> Pixels {
        self.stack.height
    }
}
