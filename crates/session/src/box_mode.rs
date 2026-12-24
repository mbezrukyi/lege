use std::path::PathBuf;

use book::{ContentsTarget, TableOfContents};
use laid_out_book::Direction;

use crate::boxes::Request;
use crate::command::listed_normal_mode_bindings;
use crate::file_picker::folder_to_start_in;
use crate::list_box::Motion;
use crate::{Key, Session, boxes, pending_keys, visual_mode};

const NO_RECENT_BOOKS: &str = "there are no recent books";
const NO_TABLE_OF_CONTENTS: &str = "this book has no table of contents";
const DAMAGED_TABLE_OF_CONTENTS: &str = "the table of contents is damaged";
const LAST_BOOK_ROW: usize = 0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Action {
    Move(Motion),
    ChooseSelectedRow,
    RemoveSelectedRow,
    GoUpFolder,
    Narrow,
    StepSelectedSetting(Direction),
    ResetSelectedSetting,
    OpenNextTab,
}

pub(crate) struct Binding {
    keys: &'static [Key],
    action: Action,
    boxes: &'static [boxes::Kind],
}

const BOXES_WITH_ROWS: &[boxes::Kind] = &[
    boxes::Kind::TableOfContents,
    boxes::Kind::RecentBooks,
    boxes::Kind::FilePicker,
    boxes::Kind::Keys,
    boxes::Kind::Settings,
];
const BOXES_WITH_ROWS_TO_CHOOSE: &[boxes::Kind] = &[
    boxes::Kind::TableOfContents,
    boxes::Kind::RecentBooks,
    boxes::Kind::FilePicker,
];
const BOXES_THAT_NARROW: &[boxes::Kind] = &[
    boxes::Kind::RecentBooks,
    boxes::Kind::FilePicker,
    boxes::Kind::Keys,
    boxes::Kind::Settings,
];

static BINDINGS: [Binding; 15] = [
    Binding {
        keys: &[Key::Character('j')],
        action: Action::Move(Motion::Down),
        boxes: BOXES_WITH_ROWS,
    },
    Binding {
        keys: &[Key::Character('k')],
        action: Action::Move(Motion::Up),
        boxes: BOXES_WITH_ROWS,
    },
    Binding {
        keys: &[Key::Character('g'), Key::Character('g')],
        action: Action::Move(Motion::ToFirstRow),
        boxes: BOXES_WITH_ROWS,
    },
    Binding {
        keys: &[Key::Character('G')],
        action: Action::Move(Motion::ToLastRow),
        boxes: BOXES_WITH_ROWS,
    },
    Binding {
        keys: &[Key::Control('d')],
        action: Action::Move(Motion::HalfBoxDown),
        boxes: BOXES_WITH_ROWS,
    },
    Binding {
        keys: &[Key::Control('u')],
        action: Action::Move(Motion::HalfBoxUp),
        boxes: BOXES_WITH_ROWS,
    },
    Binding {
        keys: &[Key::Enter],
        action: Action::ChooseSelectedRow,
        boxes: BOXES_WITH_ROWS_TO_CHOOSE,
    },
    Binding {
        keys: &[Key::Character('/')],
        action: Action::Narrow,
        boxes: BOXES_THAT_NARROW,
    },
    Binding {
        keys: &[Key::Character('d'), Key::Character('d')],
        action: Action::RemoveSelectedRow,
        boxes: &[boxes::Kind::RecentBooks],
    },
    Binding {
        keys: &[Key::Character('l')],
        action: Action::ChooseSelectedRow,
        boxes: &[boxes::Kind::FilePicker],
    },
    Binding {
        keys: &[Key::Character('h')],
        action: Action::GoUpFolder,
        boxes: &[boxes::Kind::FilePicker],
    },
    Binding {
        keys: &[Key::Character('l')],
        action: Action::StepSelectedSetting(Direction::Forward),
        boxes: &[boxes::Kind::Settings],
    },
    Binding {
        keys: &[Key::Character('h')],
        action: Action::StepSelectedSetting(Direction::Back),
        boxes: &[boxes::Kind::Settings],
    },
    Binding {
        keys: &[Key::Character('d'), Key::Character('d')],
        action: Action::ResetSelectedSetting,
        boxes: &[boxes::Kind::Settings],
    },
    Binding {
        keys: &[Key::Tab],
        action: Action::OpenNextTab,
        boxes: &[boxes::Kind::Settings],
    },
];

impl pending_keys::Binding for Binding {
    type Action = Action;

    fn key_count(&self) -> usize {
        self.keys.len()
    }

    fn starts_with(&self, keys: &[Key]) -> bool {
        self.keys.starts_with(keys)
    }

    fn action(&self, _: &[Key], _: Option<usize>) -> Option<Action> {
        Some(self.action)
    }
}

pub(crate) fn bindings_of(kind: boxes::Kind) -> impl Iterator<Item = &'static Binding> {
    BINDINGS
        .iter()
        .filter(move |binding| binding.boxes.contains(&kind))
}

impl Session {
    pub(crate) fn open_contents_box(&mut self) {
        let Some(open_book) = &self.open_book else {
            return;
        };
        match &open_book.table_of_contents {
            TableOfContents::Entries(entries) => {
                let selected = open_book.entry_holding_shown_page().unwrap_or(0);
                self.boxes.open_contents_box(entries, selected);
            }
            TableOfContents::Damaged { reason } => {
                eprintln!(
                    "lege: {}: the table of contents is damaged: {reason}",
                    open_book.saved_book.path.display()
                );
                self.command_box.show_error(DAMAGED_TABLE_OF_CONTENTS, None);
            }
            TableOfContents::Absent => self.command_box.show_message(NO_TABLE_OF_CONTENTS),
        }
    }

    pub(crate) fn open_recent_books(&mut self) {
        self.write_saved_state();
        let books = self.saved_state.books_most_recent_first();
        if books.is_empty() {
            self.command_box.show_message(NO_RECENT_BOOKS);
            return;
        }
        let open_book_path = self.open_book_path();
        self.boxes
            .open_recent_books(books, LAST_BOOK_ROW, open_book_path);
    }

    pub(crate) fn open_file_picker(&mut self) {
        let folder = folder_to_start_in(self.open_book_path().as_deref());
        self.boxes.open_file_picker(&folder);
    }

    pub(crate) fn open_keys_box(&mut self) {
        if self.visual_mode.is_some() {
            self.boxes.open_keys_box(visual_mode::listed_bindings());
        } else {
            self.boxes.open_keys_box(listed_normal_mode_bindings());
        }
    }

    fn open_book_path(&self) -> Option<PathBuf> {
        self.open_book
            .as_ref()
            .map(|open_book| open_book.saved_book.path.clone())
    }

    pub(crate) fn press_in_box_mode(&mut self, key: Key) {
        let Some((request, typed)) = self.boxes.press(key, &mut self.pending_keys) else {
            return;
        };
        let done = match request {
            Request::OpenBook { path, moved_book } => self.open_from_box(&path, moved_book),
            Request::ForgetBook(book) => {
                if let Err(error) = self.saved_state.remove_book(&book) {
                    eprintln!("lege: a book was not removed from the saved state: {error}");
                }
                Ok(())
            }
            Request::JumpToContentsTarget(target) => {
                self.jump_to_contents_target(target);
                Ok(())
            }
            Request::StepSetting(setting, step) => {
                self.step_setting(setting, step);
                Ok(())
            }
            Request::ResetSetting(setting) => {
                self.reset_setting(setting);
                Ok(())
            }
            Request::ShowError(reason) => Err(reason),
        };
        if let Err(reason) = done {
            self.show_mistake(reason, typed);
        }
    }

    fn jump_to_contents_target(&mut self, target: ContentsTarget) {
        let Some(open_book) = &self.open_book else {
            return;
        };
        let place = open_book.contents_target_place(&target);
        self.jump_to_place(place);
    }
}

#[cfg(test)]
mod tests;
