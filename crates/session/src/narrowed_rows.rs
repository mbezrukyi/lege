use std::ops::Range;

use crate::Key;
use crate::list_box::{ListBox, Motion, RowCounts};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Narrowing<'a> {
    pub typed: &'a str,
    pub is_being_typed: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct IndexInTheWholeList(pub(crate) usize);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct ShownRow {
    pub(crate) index: IndexInTheWholeList,
    pub(crate) is_selected: bool,
}

pub(crate) struct NarrowedRows {
    names: Vec<String>,
    typed: Option<String>,
    is_narrowing_being_typed: bool,
    rows_left: Vec<IndexInTheWholeList>,
    list_box: ListBox,
}

fn fits(name: &str, typed: &str) -> bool {
    let is_case_exact = typed.chars().any(char::is_uppercase);
    if is_case_exact {
        name.contains(typed)
    } else {
        name.to_lowercase().contains(typed)
    }
}

impl NarrowedRows {
    pub(crate) fn of(
        names: Vec<String>,
        selected: IndexInTheWholeList,
        rows_that_fit_in_the_box: usize,
    ) -> NarrowedRows {
        let mut rows = NarrowedRows {
            names,
            typed: None,
            is_narrowing_being_typed: false,
            rows_left: Vec::new(),
            list_box: ListBox::open_on(
                0,
                RowCounts {
                    in_the_list: 0,
                    that_fit_in_the_box: rows_that_fit_in_the_box,
                },
            ),
        };
        rows.narrow_again(Some(selected), rows_that_fit_in_the_box);
        rows
    }

    fn row_counts(&self, rows_that_fit_in_the_box: usize) -> RowCounts {
        RowCounts {
            in_the_list: self.rows_left.len(),
            that_fit_in_the_box: rows_that_fit_in_the_box,
        }
    }

    fn narrow_again(
        &mut self,
        row_to_select: Option<IndexInTheWholeList>,
        rows_that_fit_in_the_box: usize,
    ) {
        let typed = self.typed.as_deref().unwrap_or_default();
        self.rows_left = self
            .names
            .iter()
            .enumerate()
            .filter(|(_, name)| fits(name, typed))
            .map(|(index, _)| IndexInTheWholeList(index))
            .collect();
        let selected = row_to_select
            .and_then(|row_to_select| {
                self.rows_left
                    .iter()
                    .position(|row_left| *row_left == row_to_select)
            })
            .unwrap_or(0);
        self.list_box = ListBox::open_on(selected, self.row_counts(rows_that_fit_in_the_box));
    }

    pub(crate) fn is_narrowing_being_typed(&self) -> bool {
        self.is_narrowing_being_typed
    }

    pub(crate) fn narrowing(&self) -> Option<Narrowing<'_>> {
        self.typed.as_deref().map(|typed| Narrowing {
            typed,
            is_being_typed: self.is_narrowing_being_typed,
        })
    }

    pub(crate) fn start_narrowing(&mut self, rows_that_fit_in_the_box: usize) {
        self.typed = Some(String::new());
        self.is_narrowing_being_typed = true;
        self.narrow_again(self.selected(), rows_that_fit_in_the_box);
    }

    pub(crate) fn press_while_narrowing(&mut self, key: Key, rows_that_fit_in_the_box: usize) {
        let row_selected_before = self.selected();
        let is_nothing_typed = self.typed.as_deref().is_none_or(str::is_empty);
        match key {
            Key::Character(character) => {
                self.typed.get_or_insert_default().push(character);
                self.narrow_again(None, rows_that_fit_in_the_box);
            }
            Key::Backspace if !is_nothing_typed => {
                if let Some(typed) = &mut self.typed {
                    typed.pop();
                }
                self.narrow_again(None, rows_that_fit_in_the_box);
            }
            Key::Enter if !is_nothing_typed => self.is_narrowing_being_typed = false,
            Key::Escape | Key::Backspace | Key::Enter => {
                self.typed = None;
                self.is_narrowing_being_typed = false;
                self.narrow_again(row_selected_before, rows_that_fit_in_the_box);
            }
            Key::Control(_) | Key::Tab => {}
        }
    }

    pub(crate) fn rows_left(&self) -> &[IndexInTheWholeList] {
        &self.rows_left
    }

    pub(crate) fn selected(&self) -> Option<IndexInTheWholeList> {
        self.rows_left.get(self.list_box.selected()).copied()
    }

    pub(crate) fn move_by(
        &mut self,
        motion: Motion,
        count: Option<usize>,
        rows_that_fit_in_the_box: usize,
    ) {
        let rows = self.row_counts(rows_that_fit_in_the_box);
        self.list_box.move_by(motion, count, rows);
    }

    pub(crate) fn keep_the_selection_shown(&mut self, rows_that_fit_in_the_box: usize) {
        let rows = self.row_counts(rows_that_fit_in_the_box);
        self.list_box.keep_the_selection_shown(rows);
    }

    pub(crate) fn show_the_rows_around_the_selection(&mut self, rows_that_fit_in_the_box: usize) {
        self.list_box = ListBox::open_on(
            self.list_box.selected(),
            self.row_counts(rows_that_fit_in_the_box),
        );
    }

    pub(crate) fn remove_the_selected(&mut self, rows_that_fit_in_the_box: usize) {
        let Some(IndexInTheWholeList(removed)) = self.selected() else {
            return;
        };
        let place_among_the_rows_left = self.list_box.selected();
        self.names.remove(removed);
        self.narrow_again(None, rows_that_fit_in_the_box);
        let row_to_select = self
            .rows_left
            .get(place_among_the_rows_left)
            .or(self.rows_left.last())
            .copied();
        self.narrow_again(row_to_select, rows_that_fit_in_the_box);
    }

    pub(crate) fn shown(
        &self,
        rows_that_fit_in_the_box: usize,
    ) -> impl Iterator<Item = ShownRow> + '_ {
        let shown: Range<usize> = self
            .list_box
            .shown_rows(self.row_counts(rows_that_fit_in_the_box));
        shown.filter_map(|place_among_the_rows_left| {
            Some(ShownRow {
                index: *self.rows_left.get(place_among_the_rows_left)?,
                is_selected: place_among_the_rows_left == self.list_box.selected(),
            })
        })
    }
}

#[cfg(test)]
mod tests;
