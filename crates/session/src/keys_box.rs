use crate::Key;
use crate::list_box::Motion;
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
        let last_first_shown_row = self.rows_left().len().saturating_sub(rows_that_fit.max(1));
        let repeats = count.unwrap_or(1);
        let half_box = (rows_that_fit / 2).max(1);
        let first_shown_row = self.first_shown_row.min(last_first_shown_row);
        self.first_shown_row = match motion {
            Motion::Down => first_shown_row.saturating_add(repeats),
            Motion::Up => first_shown_row.saturating_sub(repeats),
            Motion::HalfBoxDown => first_shown_row.saturating_add(half_box.saturating_mul(repeats)),
            Motion::HalfBoxUp => first_shown_row.saturating_sub(half_box.saturating_mul(repeats)),
            Motion::ToFirstRow | Motion::ToLastRow if count.is_some() => first_shown_row,
            Motion::ToFirstRow => 0,
            Motion::ToLastRow => last_first_shown_row,
        }
        .min(last_first_shown_row);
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
