use crate::Key;
use crate::list_box::{self, Motion, RowCounts};
use crate::narrowed_rows::{NarrowedRows, Narrowing, WholeListIndex};

const CONTROL_KEY_NAME: &str = "Ctrl-";
const ESCAPE_KEY_NAME: &str = "Esc";
const ENTER_KEY_NAME: &str = "Enter";
const TAB_KEY_NAME: &str = "Tab";
const BACKSPACE_KEY_NAME: &str = "Backspace";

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
    pub(crate) effect: &'static str,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BindingKeys {
    pub square_text: String,
    pub is_followed_by_mark_letter: bool,
}

pub(crate) struct ListedBinding {
    pub(crate) keys: BindingKeys,
    pub(crate) listed_as: ListedAs,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct View {
    pub narrowing: Option<Narrowing>,
    pub shown_rows: Vec<Row>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Row {
    GroupName(&'static str),
    Keys {
        keys: Vec<BindingKeys>,
        effect: &'static str,
    },
}

struct ListedRow {
    keys: Vec<BindingKeys>,
    listed_as: ListedAs,
}

pub(crate) struct KeysBox {
    rows: Vec<ListedRow>,
    pub(crate) narrowed: NarrowedRows,
    first_shown_row: usize,
}

pub(crate) fn name_of(key: Key) -> String {
    match key {
        Key::Character(character) => character.to_string(),
        Key::Control(character) => format!("{CONTROL_KEY_NAME}{character}"),
        Key::Escape => ESCAPE_KEY_NAME.to_string(),
        Key::Enter => ENTER_KEY_NAME.to_string(),
        Key::Tab => TAB_KEY_NAME.to_string(),
        Key::Backspace => BACKSPACE_KEY_NAME.to_string(),
    }
}

fn text_that_narrowing_looks_in(row: &ListedRow) -> String {
    let mut text = String::new();
    for keys in &row.keys {
        text.push_str(&keys.square_text);
        text.push(' ');
    }
    text.push_str(row.listed_as.effect);
    text
}

impl KeysBox {
    pub(crate) fn of(
        bindings: impl Iterator<Item = ListedBinding>,
        rows_that_fit: usize,
    ) -> KeysBox {
        let mut rows: Vec<ListedRow> = Vec::new();
        for binding in bindings {
            match rows
                .iter_mut()
                .find(|row| row.listed_as == binding.listed_as)
            {
                Some(row) => row.keys.push(binding.keys),
                None => rows.push(ListedRow {
                    keys: vec![binding.keys],
                    listed_as: binding.listed_as,
                }),
            }
        }
        let narrowed = NarrowedRows::of(
            rows.iter().map(text_that_narrowing_looks_in).collect(),
            WholeListIndex(0),
            rows_that_fit,
        );
        KeysBox {
            rows,
            narrowed,
            first_shown_row: 0,
        }
    }

    fn rows_left(&self) -> Vec<Row> {
        let mut rows_left = Vec::new();
        let mut previous_group = None;
        for WholeListIndex(index) in self.narrowed.rows_left() {
            let Some(row) = self.rows.get(*index) else {
                continue;
            };
            if previous_group != Some(row.listed_as.group) {
                rows_left.push(Row::GroupName(row.listed_as.group.name()));
                previous_group = Some(row.listed_as.group);
            }
            rows_left.push(Row::Keys {
                keys: row.keys.clone(),
                effect: row.listed_as.effect,
            });
        }
        rows_left
    }

    pub(crate) fn show_from_top(&mut self) {
        self.first_shown_row = 0;
    }

    pub(crate) fn scroll_by(&mut self, motion: Motion, count: Option<usize>, rows_that_fit: usize) {
        let rows = RowCounts {
            in_list: self.rows_left().len(),
            that_fit: rows_that_fit,
        };
        self.first_shown_row = list_box::scrolled(self.first_shown_row, motion, count, rows);
    }

    pub(crate) fn view(&self, rows_that_fit: usize) -> View {
        let rows_left = self.rows_left();
        let rows_that_fit = rows_that_fit.max(1);
        let first_shown_row = self
            .first_shown_row
            .min(rows_left.len().saturating_sub(rows_that_fit));
        View {
            narrowing: self.narrowed.narrowing(),
            shown_rows: rows_left
                .into_iter()
                .skip(first_shown_row)
                .take(rows_that_fit)
                .collect(),
        }
    }
}
