use std::ops::Range;

use crate::Key;
use crate::list_box::{ListBox, Motion, RowCounts};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Narrowing {
    pub typed: String,
    pub is_being_typed: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct WholeListIndex(pub(crate) usize);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct ShownRow {
    pub(crate) index: WholeListIndex,
    pub(crate) is_selected: bool,
}

pub(crate) struct NarrowedRows {
    names: Vec<String>,
    narrowing: Option<Narrowing>,
    rows_left: Vec<WholeListIndex>,
    list_box: ListBox,
}

impl Narrowing {
    pub(crate) fn started() -> Narrowing {
        Narrowing {
            typed: String::new(),
            is_being_typed: true,
        }
    }

    pub(crate) fn leaves(&self, name: &str) -> bool {
        let is_case_exact = self.typed.chars().any(char::is_uppercase);
        if is_case_exact {
            name.contains(&self.typed)
        } else {
            name.to_lowercase().contains(&self.typed)
        }
    }

    pub(crate) fn after_key(&self, key: Key) -> Option<Narrowing> {
        let mut after_key = self.clone();
        match key {
            Key::Character(character) => after_key.typed.push(character),
            Key::Backspace if !self.typed.is_empty() => {
                after_key.typed.pop();
            }
            Key::Enter if !self.typed.is_empty() => after_key.is_being_typed = false,
            Key::Escape | Key::Backspace | Key::Enter => return None,
            Key::Control(_) | Key::Tab => {}
        }
        Some(after_key)
    }
}

impl NarrowedRows {
    pub(crate) fn of(
        names: Vec<String>,
        selected: WholeListIndex,
        rows_that_fit: usize,
    ) -> NarrowedRows {
        let mut rows = NarrowedRows {
            names,
            narrowing: None,
            rows_left: Vec::new(),
            list_box: ListBox::open_on(
                0,
                RowCounts {
                    in_list: 0,
                    that_fit: rows_that_fit,
                },
            ),
        };
        rows.narrow_again(Some(selected), rows_that_fit);
        rows
    }

    fn row_counts(&self, rows_that_fit: usize) -> RowCounts {
        RowCounts {
            in_list: self.rows_left.len(),
            that_fit: rows_that_fit,
        }
    }

    fn narrow_again(&mut self, row_to_select: Option<WholeListIndex>, rows_that_fit: usize) {
        self.rows_left = self
            .names
            .iter()
            .enumerate()
            .filter(|(_, name)| {
                self.narrowing
                    .as_ref()
                    .is_none_or(|narrowing| narrowing.leaves(name))
            })
            .map(|(index, _)| WholeListIndex(index))
            .collect();
        let selected = row_to_select
            .and_then(|row_to_select| {
                self.rows_left
                    .iter()
                    .position(|row_left| *row_left == row_to_select)
            })
            .unwrap_or(0);
        self.list_box = ListBox::open_on(selected, self.row_counts(rows_that_fit));
    }

    pub(crate) fn is_narrowing_being_typed(&self) -> bool {
        self.narrowing
            .as_ref()
            .is_some_and(|narrowing| narrowing.is_being_typed)
    }

    pub(crate) fn narrowing(&self) -> Option<Narrowing> {
        self.narrowing.clone()
    }

    pub(crate) fn start_narrowing(&mut self, rows_that_fit: usize) {
        self.narrowing = Some(Narrowing::started());
        self.narrow_again(self.selected(), rows_that_fit);
    }

    pub(crate) fn press_while_narrowing(&mut self, key: Key, rows_that_fit: usize) {
        let Some(narrowing) = &self.narrowing else {
            return;
        };
        let after_key = narrowing.after_key(key);
        let row_to_select = match &after_key {
            Some(after_key) if after_key.typed != narrowing.typed => None,
            _ => self.selected(),
        };
        self.narrowing = after_key;
        self.narrow_again(row_to_select, rows_that_fit);
    }

    pub(crate) fn rows_left(&self) -> &[WholeListIndex] {
        &self.rows_left
    }

    pub(crate) fn selected(&self) -> Option<WholeListIndex> {
        self.rows_left.get(self.list_box.selected()).copied()
    }

    pub(crate) fn move_by(&mut self, motion: Motion, count: Option<usize>, rows_that_fit: usize) {
        let rows = self.row_counts(rows_that_fit);
        self.list_box.move_by(motion, count, rows);
    }

    pub(crate) fn keep_selection_shown(&mut self, rows_that_fit: usize) {
        let rows = self.row_counts(rows_that_fit);
        self.list_box.keep_selection_shown(rows);
    }

    pub(crate) fn show_rows_around_selection(&mut self, rows_that_fit: usize) {
        self.list_box = ListBox::open_on(self.list_box.selected(), self.row_counts(rows_that_fit));
    }

    pub(crate) fn remove_selected(&mut self, rows_that_fit: usize) {
        let Some(WholeListIndex(removed)) = self.selected() else {
            return;
        };
        let index_in_rows_left = self.list_box.selected();
        self.names.remove(removed);
        self.narrow_again(None, rows_that_fit);
        let row_to_select = self
            .rows_left
            .get(index_in_rows_left)
            .or(self.rows_left.last())
            .copied();
        self.narrow_again(row_to_select, rows_that_fit);
    }

    pub(crate) fn shown(&self, rows_that_fit: usize) -> impl Iterator<Item = ShownRow> + '_ {
        let shown: Range<usize> = self.list_box.shown_rows(self.row_counts(rows_that_fit));
        shown.filter_map(|index_in_rows_left| {
            Some(ShownRow {
                index: *self.rows_left.get(index_in_rows_left)?,
                is_selected: index_in_rows_left == self.list_box.selected(),
            })
        })
    }
}

#[cfg(test)]
mod tests;
