use crate::list_box::Motion;
use crate::narrowed_rows::{IndexInTheWholeList, NarrowedRows, Narrowing};
use crate::{Key, NAME_OF_THE_CONTROL_KEY};

const NAME_OF_THE_ESCAPE_KEY: &str = "Esc";
const NAME_OF_THE_ENTER_KEY: &str = "Enter";
const NAME_OF_THE_TAB_KEY: &str = "Tab";
const NAME_OF_THE_BACKSPACE_KEY: &str = "Backspace";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Group {
    Pages,
    Search,
    Jumps,
    Boxes,
    Look,
    Other,
    Cursor,
    Selection,
}

impl Group {
    fn name(self) -> &'static str {
        match self {
            Group::Pages => "Pages",
            Group::Search => "Search",
            Group::Jumps => "Jumps",
            Group::Boxes => "Boxes",
            Group::Look => "Look",
            Group::Other => "Other",
            Group::Cursor => "Cursor",
            Group::Selection => "Selection",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct ListedAs {
    pub(crate) group: Group,
    pub(crate) what_the_keys_do: &'static str,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeysOfABinding {
    pub in_the_square: String,
    pub is_followed_by_the_letter_of_a_mark: bool,
}

pub(crate) struct ListedBinding {
    pub(crate) keys: KeysOfABinding,
    pub(crate) listed_as: ListedAs,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeysBox<'a> {
    pub narrowing: Option<Narrowing<'a>>,
    pub shown_rows: Vec<KeysBoxRow<'a>>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeysBoxRow<'a> {
    GroupName(&'static str),
    Keys {
        keys: &'a [KeysOfABinding],
        what_the_keys_do: &'static str,
    },
}

struct RowOfKeys {
    keys: Vec<KeysOfABinding>,
    listed_as: ListedAs,
}

pub(crate) struct ListedKeys {
    rows: Vec<RowOfKeys>,
    pub(crate) narrowed: NarrowedRows,
    first_shown_row: usize,
}

pub(crate) fn name_of(key: Key) -> String {
    match key {
        Key::Character(character) => character.to_string(),
        Key::Control(character) => format!("{NAME_OF_THE_CONTROL_KEY}{character}"),
        Key::Escape => NAME_OF_THE_ESCAPE_KEY.to_string(),
        Key::Enter => NAME_OF_THE_ENTER_KEY.to_string(),
        Key::Tab => NAME_OF_THE_TAB_KEY.to_string(),
        Key::Backspace => NAME_OF_THE_BACKSPACE_KEY.to_string(),
    }
}

fn text_that_narrowing_looks_in(row: &RowOfKeys) -> String {
    let mut text = String::new();
    for keys in &row.keys {
        text.push_str(&keys.in_the_square);
        text.push(' ');
    }
    text.push_str(row.listed_as.what_the_keys_do);
    text
}

impl ListedKeys {
    pub(crate) fn of(
        bindings: impl Iterator<Item = ListedBinding>,
        rows_that_fit_in_the_box: usize,
    ) -> ListedKeys {
        let mut rows: Vec<RowOfKeys> = Vec::new();
        for binding in bindings {
            match rows
                .iter_mut()
                .find(|row| row.listed_as == binding.listed_as)
            {
                Some(row) => row.keys.push(binding.keys),
                None => rows.push(RowOfKeys {
                    keys: vec![binding.keys],
                    listed_as: binding.listed_as,
                }),
            }
        }
        let narrowed = NarrowedRows::of(
            rows.iter().map(text_that_narrowing_looks_in).collect(),
            IndexInTheWholeList(0),
            rows_that_fit_in_the_box,
        );
        ListedKeys {
            rows,
            narrowed,
            first_shown_row: 0,
        }
    }

    fn rows_left(&self) -> Vec<KeysBoxRow<'_>> {
        let mut rows_left = Vec::new();
        let mut group_of_the_row_before = None;
        for IndexInTheWholeList(index) in self.narrowed.rows_left() {
            let Some(row) = self.rows.get(*index) else {
                continue;
            };
            if group_of_the_row_before != Some(row.listed_as.group) {
                rows_left.push(KeysBoxRow::GroupName(row.listed_as.group.name()));
                group_of_the_row_before = Some(row.listed_as.group);
            }
            rows_left.push(KeysBoxRow::Keys {
                keys: &row.keys,
                what_the_keys_do: row.listed_as.what_the_keys_do,
            });
        }
        rows_left
    }

    pub(crate) fn show_from_the_top(&mut self) {
        self.first_shown_row = 0;
    }

    pub(crate) fn scroll_by(
        &mut self,
        motion: Motion,
        count: Option<usize>,
        rows_that_fit_in_the_box: usize,
    ) {
        let last_first_shown_row = self
            .rows_left()
            .len()
            .saturating_sub(rows_that_fit_in_the_box.max(1));
        let repeats = count.unwrap_or(1);
        let half_a_box = (rows_that_fit_in_the_box / 2).max(1);
        let first_shown_row = self.first_shown_row.min(last_first_shown_row);
        self.first_shown_row = match motion {
            Motion::Down => first_shown_row.saturating_add(repeats),
            Motion::Up => first_shown_row.saturating_sub(repeats),
            Motion::HalfABoxDown => {
                first_shown_row.saturating_add(half_a_box.saturating_mul(repeats))
            }
            Motion::HalfABoxUp => {
                first_shown_row.saturating_sub(half_a_box.saturating_mul(repeats))
            }
            Motion::ToTheFirstRow | Motion::ToTheLastRow if count.is_some() => first_shown_row,
            Motion::ToTheFirstRow => 0,
            Motion::ToTheLastRow => last_first_shown_row,
        }
        .min(last_first_shown_row);
    }

    pub(crate) fn shown(&self, rows_that_fit_in_the_box: usize) -> KeysBox<'_> {
        let rows_left = self.rows_left();
        let rows_that_fit = rows_that_fit_in_the_box.max(1);
        let first_shown_row = self
            .first_shown_row
            .min(rows_left.len().saturating_sub(rows_that_fit));
        KeysBox {
            narrowing: self.narrowed.narrowing(),
            shown_rows: rows_left
                .into_iter()
                .skip(first_shown_row)
                .take(rows_that_fit)
                .collect(),
        }
    }
}
