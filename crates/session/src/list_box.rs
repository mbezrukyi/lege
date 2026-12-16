use std::ops::Range;

use crate::Key;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct RowCounts {
    pub(crate) in_the_list: usize,
    pub(crate) that_fit_in_the_box: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Motion {
    Down,
    Up,
    ToTheFirstRow,
    ToTheLastRow,
    HalfABoxDown,
    HalfABoxUp,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum BoxAction {
    Move(Motion),
    ChooseTheSelectedRow,
    RemoveTheSelectedRow,
    GoUpAFolder,
    Narrow,
    Quit,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum KindOfBox {
    TableOfContents,
    RecentBooks,
    FilePicker,
    Keys,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum BoundInBoxMode {
    Action(BoxAction),
    MoreKeysToCome,
    Nothing,
}

struct BoxBinding {
    keys: &'static [Key],
    action: BoxAction,
    boxes: &'static [KindOfBox],
}

const EVERY_BOX: &[KindOfBox] = &[
    KindOfBox::TableOfContents,
    KindOfBox::RecentBooks,
    KindOfBox::FilePicker,
    KindOfBox::Keys,
];
const BOXES_WITH_ROWS_TO_CHOOSE: &[KindOfBox] = &[
    KindOfBox::TableOfContents,
    KindOfBox::RecentBooks,
    KindOfBox::FilePicker,
];
const BOXES_THAT_NARROW: &[KindOfBox] = &[
    KindOfBox::RecentBooks,
    KindOfBox::FilePicker,
    KindOfBox::Keys,
];

const BINDINGS_OF_BOX_MODE: [BoxBinding; 12] = [
    BoxBinding {
        keys: &[Key::Character('j')],
        action: BoxAction::Move(Motion::Down),
        boxes: EVERY_BOX,
    },
    BoxBinding {
        keys: &[Key::Character('k')],
        action: BoxAction::Move(Motion::Up),
        boxes: EVERY_BOX,
    },
    BoxBinding {
        keys: &[Key::Character('g'), Key::Character('g')],
        action: BoxAction::Move(Motion::ToTheFirstRow),
        boxes: EVERY_BOX,
    },
    BoxBinding {
        keys: &[Key::Character('G')],
        action: BoxAction::Move(Motion::ToTheLastRow),
        boxes: EVERY_BOX,
    },
    BoxBinding {
        keys: &[Key::Control('d')],
        action: BoxAction::Move(Motion::HalfABoxDown),
        boxes: EVERY_BOX,
    },
    BoxBinding {
        keys: &[Key::Control('u')],
        action: BoxAction::Move(Motion::HalfABoxUp),
        boxes: EVERY_BOX,
    },
    BoxBinding {
        keys: &[Key::Enter],
        action: BoxAction::ChooseTheSelectedRow,
        boxes: BOXES_WITH_ROWS_TO_CHOOSE,
    },
    BoxBinding {
        keys: &[Key::Character('/')],
        action: BoxAction::Narrow,
        boxes: BOXES_THAT_NARROW,
    },
    BoxBinding {
        keys: &[Key::Character('d'), Key::Character('d')],
        action: BoxAction::RemoveTheSelectedRow,
        boxes: &[KindOfBox::RecentBooks],
    },
    BoxBinding {
        keys: &[Key::Character('q')],
        action: BoxAction::Quit,
        boxes: &[KindOfBox::RecentBooks],
    },
    BoxBinding {
        keys: &[Key::Character('l')],
        action: BoxAction::ChooseTheSelectedRow,
        boxes: &[KindOfBox::FilePicker],
    },
    BoxBinding {
        keys: &[Key::Character('h')],
        action: BoxAction::GoUpAFolder,
        boxes: &[KindOfBox::FilePicker],
    },
];

pub(crate) fn bound_in_box_mode(keys: &[Key], kind: KindOfBox) -> BoundInBoxMode {
    let mut bound = BoundInBoxMode::Nothing;
    for binding in &BINDINGS_OF_BOX_MODE {
        if !binding.boxes.contains(&kind) || !binding.keys.starts_with(keys) {
            continue;
        }
        if binding.keys.len() == keys.len() {
            return BoundInBoxMode::Action(binding.action);
        }
        bound = BoundInBoxMode::MoreKeysToCome;
    }
    bound
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct ListBox {
    selected: usize,
    first_shown_row: usize,
}

impl ListBox {
    pub(crate) fn open_on(selected: usize, rows: RowCounts) -> ListBox {
        let mut list_box = ListBox {
            selected,
            first_shown_row: selected.saturating_sub(rows.that_fit_in_the_box / 2),
        };
        list_box.keep_the_selection_shown(rows);
        list_box
    }

    pub(crate) fn selected(&self) -> usize {
        self.selected
    }

    pub(crate) fn shown_rows(&self, rows: RowCounts) -> Range<usize> {
        let end = (self.first_shown_row + rows.that_fit_in_the_box).min(rows.in_the_list);
        self.first_shown_row.min(end)..end
    }

    pub(crate) fn move_by(&mut self, motion: Motion, count: Option<usize>, rows: RowCounts) {
        let last_row = rows.in_the_list.saturating_sub(1);
        let repeats = count.unwrap_or(1);
        let half_a_box = (rows.that_fit_in_the_box / 2).max(1);
        self.selected = match motion {
            Motion::Down => self.selected.saturating_add(repeats),
            Motion::Up => self.selected.saturating_sub(repeats),
            Motion::HalfABoxDown => self
                .selected
                .saturating_add(half_a_box.saturating_mul(repeats)),
            Motion::HalfABoxUp => self
                .selected
                .saturating_sub(half_a_box.saturating_mul(repeats)),
            Motion::ToTheFirstRow | Motion::ToTheLastRow if count.is_some() => self.selected,
            Motion::ToTheFirstRow => 0,
            Motion::ToTheLastRow => last_row,
        }
        .min(last_row);
        self.keep_the_selection_shown(rows);
    }

    pub(crate) fn keep_the_selection_shown(&mut self, rows: RowCounts) {
        let rows_that_fit = rows.that_fit_in_the_box.max(1);
        if self.selected < self.first_shown_row {
            self.first_shown_row = self.selected;
        }
        if self.selected >= self.first_shown_row + rows_that_fit {
            self.first_shown_row = self.selected + 1 - rows_that_fit;
        }
        self.first_shown_row = self
            .first_shown_row
            .min(rows.in_the_list.saturating_sub(rows_that_fit));
    }
}

#[cfg(test)]
mod tests;
