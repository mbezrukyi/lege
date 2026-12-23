use super::filling::fits;
use super::floated_blocks::Room;
use super::table_rows::kept_below_each_of;
use super::{Item, Stack};
use crate::Pixels;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum PageEnd {
    Allowed,
    Avoided,
    LeavesTooFewLines,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct EarlierPageEnd {
    solids_before: usize,
    page_end: PageEnd,
}

#[derive(Clone)]
pub(super) struct PageEnds {
    page: usize,
    solids_placed: usize,
    is_solid_on_page: bool,
    best_on_page: Option<EarlierPageEnd>,
    chosen: Option<EarlierPageEnd>,
}

pub(super) struct Solid {
    pub(super) item: usize,
    page_end_above: PageEnd,
    top: Pixels,
    bottom_with_kept: Pixels,
    can_be_cut: bool,
}

impl PageEnds {
    pub(super) fn on_page(page: usize) -> PageEnds {
        PageEnds {
            page,
            solids_placed: 0,
            is_solid_on_page: false,
            best_on_page: None,
            chosen: None,
        }
    }

    pub(super) fn turn_to(&mut self, page: usize) {
        if page != self.page {
            *self = PageEnds {
                solids_placed: self.solids_placed,
                ..PageEnds::on_page(page)
            };
        }
    }

    pub(super) fn choose(&mut self, page_end: EarlierPageEnd) {
        self.chosen = Some(page_end);
    }

    pub(super) fn is_chosen_here(&self) -> bool {
        self.chosen
            .is_some_and(|chosen| chosen.solids_before == self.solids_placed)
    }

    pub(super) fn refuse_worse_than_earlier(&self, here: PageEnd) -> Result<(), EarlierPageEnd> {
        match self.best_on_page {
            Some(best) if best.page_end < here => Err(best),
            _ => Ok(()),
        }
    }

    pub(super) fn refuse_cut_in_kept_table(&self, above: PageEnd) -> Result<(), EarlierPageEnd> {
        let mut with_table = self.clone();
        with_table.pass_solid(above);
        with_table.refuse_worse_than_earlier(PageEnd::Avoided)
    }

    pub(super) fn pass_solid(&mut self, above: PageEnd) {
        let is_best = self.best_on_page.is_none_or(|best| above <= best.page_end);
        if self.is_solid_on_page && is_best {
            self.best_on_page = Some(EarlierPageEnd {
                solids_before: self.solids_placed,
                page_end: above,
            });
        }
        self.solids_placed += 1;
        self.is_solid_on_page = true;
    }

    pub(super) fn pass_solid_with_nothing_on_page(&mut self) {
        self.solids_placed += 1;
    }
}

pub(super) fn solids_of(
    items: &[Item],
    kept_below: Option<Pixels>,
    page_height: Pixels,
) -> Vec<Solid> {
    let kept_below_items = kept_below_each_of(items, kept_below);
    let mut solids = Vec::new();
    let mut page_end_above = PageEnd::Allowed;
    let mut top = Pixels::ZERO;
    for (index, item) in items.iter().enumerate() {
        match item {
            Item::PageEnd(page_end) => page_end_above = *page_end,
            item if item.is_solid() => {
                let kept_below = kept_below_items[index];
                let (height, can_be_cut) = match item {
                    Item::Table(rows) if !rows.is_kept_together => {
                        (rows.room_for_first_part(kept_below), true)
                    }
                    _ => {
                        let height = item.height();
                        let with_kept = height + kept_below.unwrap_or(Pixels::ZERO);
                        let height = match fits(with_kept, page_height) {
                            true => with_kept,
                            false => height,
                        };
                        (Some(height), false)
                    }
                };
                solids.push(Solid {
                    item: index,
                    page_end_above: match solids.is_empty() {
                        true => PageEnd::Allowed,
                        false => page_end_above,
                    },
                    top,
                    bottom_with_kept: top + height.unwrap_or_else(|| item.height()),
                    can_be_cut,
                });
                page_end_above = PageEnd::Allowed;
            }
            _ => {}
        }
        top += item.height();
    }
    solids
}

pub(super) fn does_page_end_above_first(
    solids: &[Solid],
    best_on_page: Option<PageEnd>,
    room: Pixels,
) -> bool {
    let Some(first) = solids.first() else {
        return false;
    };
    let is_worse_than_earlier = best_on_page.is_some_and(|best| best < first.page_end_above);
    !first.can_be_cut
        && !is_worse_than_earlier
        && kept_with_first(solids)
            .iter()
            .any(|solid| !fits(solid.bottom_with_kept - first.top, room))
}

fn kept_with_first(solids: &[Solid]) -> &[Solid] {
    let Some(first) = solids.first() else {
        return solids;
    };
    let kept_below_first = solids
        .iter()
        .zip(&solids[1..])
        .take_while(|(above, below)| {
            !above.can_be_cut && below.page_end_above > first.page_end_above
        })
        .count();
    &solids[..=kept_below_first]
}

impl Solid {
    pub(super) fn page_end_with(&self, best_on_page: Option<PageEnd>) -> PageEnd {
        best_on_page.map_or(self.page_end_above, |best| best.min(self.page_end_above))
    }
}

impl Stack {
    pub(super) fn room_for_first_part(&self, kept_below: Option<Pixels>) -> Option<Pixels> {
        let page_break = self
            .items
            .iter()
            .position(|item| matches!(item, Item::PageBreak));
        let solids = match page_break {
            Some(index) => solids_of(&self.items[..index], None, Room::ENDLESS.height()),
            None => solids_of(&self.items, kept_below, Room::ENDLESS.height()),
        };
        kept_with_first(&solids)
            .iter()
            .map(|solid| solid.bottom_with_kept)
            .reduce(Pixels::max)
    }
}

pub(super) fn page_end_above_first_solid(items: &[Item]) -> PageEnd {
    items
        .iter()
        .take_while(|item| !item.is_solid())
        .find_map(|item| match item {
            Item::PageEnd(page_end) => Some(*page_end),
            _ => None,
        })
        .unwrap_or(PageEnd::Allowed)
}
