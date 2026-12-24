use std::path::{Path, PathBuf};

use book::{ContentsEntry, ContentsTarget};
use layout::Pixels;

use crate::box_mode::{self, Action};
use crate::config::Settings;
use crate::contents_box::{self, ContentsBox};
use crate::file_picker::{self, FileKind, FilePicker};
use crate::jump_list::StepCount;
use crate::keys_box::{self, KeysBox, ListedBinding};
use crate::mark_list::MarkList;
use crate::open_book::OpenBook;
use crate::pending_keys::{PendingKeys, Pressed};
use crate::position_box;
use crate::recent_books::{self, RecentBooks};
use crate::saved_state::SavedBook;
use crate::search::Step;
use crate::setting::Setting;
use crate::settings_box::{self, SettingsBox};
use crate::{InterfaceScale, Key};

const NARROWEST_WIDTH: Pixels = Pixels(372.0);
const LEAST_WINDOW_GAP: Pixels = Pixels(24.0);
const WINDOW_SHARE_FOR_ROWS: f32 = 0.6;
const ROW_HEIGHT: Pixels = Pixels(28.0);
const FEWEST_ROWS: usize = 1;
const OPEN_BOOK_STAYS: &str = "the open book stays in recent books";
const CHAPTER_NOT_IN_BOOK: &str = "the chapter is not in the book";

#[derive(Debug, Clone, PartialEq)]
pub enum View {
    TableOfContents(contents_box::View),
    Position(position_box::View),
    RecentBooks(recent_books::View),
    FilePicker(file_picker::View),
    Keys(keys_box::View),
    Settings(settings_box::View),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Kind {
    TableOfContents,
    RecentBooks,
    FilePicker,
    Keys,
    Settings,
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Request {
    OpenBook {
        path: PathBuf,
        moved_book: Option<SavedBook>,
    },
    ForgetBook(SavedBook),
    JumpToContentsTarget(ContentsTarget),
    StepSetting(Setting, Step),
    ResetSetting(Setting),
    ShowError(&'static str),
}

enum OpenBox {
    TableOfContents(ContentsBox),
    RecentBooks(RecentBooks),
    FilePicker(FilePicker),
    Keys(KeysBox),
    Settings(Box<SettingsBox>),
}

#[derive(Default)]
pub(crate) struct Boxes {
    stack: Vec<OpenBox>,
    is_position_box_shown: bool,
    rows_that_fit: Option<usize>,
}

pub fn room_in_window(window_length: Pixels) -> Pixels {
    (window_length - LEAST_WINDOW_GAP * 2.0).max(Pixels::ZERO)
}

pub fn width_in_window(
    widest: Pixels,
    window_width: Pixels,
    interface_scale: InterfaceScale,
) -> Pixels {
    room_in_window(window_width)
        .max(NARROWEST_WIDTH * interface_scale)
        .min(widest * interface_scale)
}

impl OpenBox {
    fn kind(&self) -> Kind {
        match self {
            OpenBox::TableOfContents(_) => Kind::TableOfContents,
            OpenBox::RecentBooks(_) => Kind::RecentBooks,
            OpenBox::FilePicker(_) => Kind::FilePicker,
            OpenBox::Keys(_) => Kind::Keys,
            OpenBox::Settings(_) => Kind::Settings,
        }
    }

    fn takes_key_into_narrowing(&mut self, key: Key, rows_that_fit: usize) -> bool {
        let rows = match self {
            OpenBox::TableOfContents(_) => return false,
            OpenBox::Settings(settings_box) => return settings_box.takes_key_into_narrowing(key),
            OpenBox::RecentBooks(recent_books) => &mut recent_books.rows,
            OpenBox::FilePicker(file_picker) => &mut file_picker.rows,
            OpenBox::Keys(keys_box) => &mut keys_box.narrowed,
        };
        if !rows.is_narrowing_being_typed() {
            return false;
        }
        rows.press_while_narrowing(key, rows_that_fit);
        if let OpenBox::Keys(keys_box) = self {
            keys_box.show_from_top();
        }
        true
    }
}

impl Boxes {
    pub(crate) fn fit_into(&mut self, window_height: Pixels, interface_scale: InterfaceScale) {
        let height_for_rows = window_height * WINDOW_SHARE_FOR_ROWS;
        let row_height = ROW_HEIGHT * interface_scale;
        let rows_that_fit = ((height_for_rows / row_height) as usize).max(FEWEST_ROWS);
        let is_first_size = self.rows_that_fit.replace(rows_that_fit).is_none();
        for open_box in &mut self.stack {
            let rows = match open_box {
                OpenBox::TableOfContents(contents_box) => {
                    contents_box.keep_selection_shown(rows_that_fit);
                    continue;
                }
                OpenBox::RecentBooks(recent_books) => &mut recent_books.rows,
                OpenBox::FilePicker(file_picker) => &mut file_picker.rows,
                OpenBox::Settings(settings_box) => {
                    settings_box.fit_to(interface_scale);
                    continue;
                }
                OpenBox::Keys(_) => continue,
            };
            if is_first_size {
                rows.show_rows_around_selection(rows_that_fit);
            } else {
                rows.keep_selection_shown(rows_that_fit);
            }
        }
    }

    pub(crate) fn open_contents_box(&mut self, contents: &[ContentsEntry], selected: usize) {
        let contents_box = ContentsBox::open_on(contents, selected, self.rows_that_fit());
        self.stack.push(OpenBox::TableOfContents(contents_box));
    }

    pub(crate) fn open_recent_books(
        &mut self,
        books_most_recent_first: Vec<SavedBook>,
        selected_row: usize,
        open_book_path: Option<PathBuf>,
    ) {
        let recent_books = RecentBooks::of(
            books_most_recent_first,
            selected_row,
            open_book_path,
            self.rows_that_fit(),
        );
        self.stack.push(OpenBox::RecentBooks(recent_books));
    }

    pub(crate) fn open_file_picker(&mut self, folder: &Path) {
        let file_picker = FilePicker::in_folder(folder, self.rows_that_fit());
        self.stack.push(OpenBox::FilePicker(file_picker));
    }

    pub(crate) fn open_keys_box(&mut self, bindings: impl Iterator<Item = ListedBinding>) {
        let keys_box = KeysBox::of(bindings, self.rows_that_fit());
        self.stack.push(OpenBox::Keys(keys_box));
    }

    pub(crate) fn open_settings_box(&mut self, settings_box: SettingsBox) {
        self.stack.push(OpenBox::Settings(Box::new(settings_box)));
    }

    pub(crate) fn settings_box(&mut self) -> Option<&mut SettingsBox> {
        match self.stack.last_mut() {
            Some(OpenBox::Settings(settings_box)) => Some(settings_box),
            _ => None,
        }
    }

    pub(crate) fn show_position_box(&mut self) {
        self.is_position_box_shown = true;
    }

    pub(crate) fn hide_position_box(&mut self) {
        self.is_position_box_shown = false;
    }

    pub(crate) fn close_all(&mut self) {
        self.stack.clear();
        self.hide_position_box();
    }

    pub(crate) fn is_taking_keys(&self) -> bool {
        !self.stack.is_empty()
    }

    pub(crate) fn press(
        &mut self,
        key: Key,
        pending_keys: &mut PendingKeys,
    ) -> Option<(Request, String)> {
        let rows_that_fit = self.rows_that_fit();
        let open_box = self.stack.last_mut()?;
        if open_box.takes_key_into_narrowing(key, rows_that_fit) {
            return None;
        }
        if key == Key::Escape {
            self.stack.pop();
            pending_keys.drop();
            return None;
        }
        match pending_keys.press(key, box_mode::bindings_of(open_box.kind())) {
            Pressed::Action {
                action,
                count,
                typed,
            } => Some((self.act(action, count)?, typed)),
            Pressed::MoreKeysToCome | Pressed::Nothing => None,
        }
    }

    pub(crate) fn view(
        &self,
        open_book: Option<&OpenBook>,
        mark_list: Option<&MarkList>,
        settings: &Settings,
    ) -> Option<View> {
        let rows_that_fit = self.rows_that_fit();
        Some(match self.stack.last() {
            Some(OpenBox::TableOfContents(contents_box)) => {
                View::TableOfContents(contents_box.view(open_book?, rows_that_fit))
            }
            Some(OpenBox::RecentBooks(recent_books)) => {
                View::RecentBooks(recent_books.view(rows_that_fit))
            }
            Some(OpenBox::FilePicker(file_picker)) => {
                View::FilePicker(file_picker.view(rows_that_fit))
            }
            Some(OpenBox::Keys(keys_box)) => View::Keys(keys_box.view(rows_that_fit)),
            Some(OpenBox::Settings(settings_box)) => View::Settings(settings_box.view(settings)),
            None if self.is_position_box_shown || mark_list.is_some() => {
                View::Position(open_book?.position_box(mark_list, rows_that_fit))
            }
            None => return None,
        })
    }

    pub(crate) fn rows_that_fit(&self) -> usize {
        self.rows_that_fit.unwrap_or(FEWEST_ROWS)
    }

    fn act(&mut self, action: Action, count: Option<usize>) -> Option<Request> {
        let rows_that_fit = self.rows_that_fit();
        match self.stack.last_mut()? {
            OpenBox::TableOfContents(contents_box) => match action {
                Action::Move(motion) => contents_box.move_by(motion, count, rows_that_fit),
                Action::ChooseSelectedRow => {
                    let Some(target) = contents_box.selected_target() else {
                        return Some(Request::ShowError(CHAPTER_NOT_IN_BOOK));
                    };
                    self.stack.pop();
                    return Some(Request::JumpToContentsTarget(target));
                }
                Action::RemoveSelectedRow
                | Action::GoUpFolder
                | Action::Narrow
                | Action::StepSelectedSetting(_)
                | Action::ResetSelectedSetting
                | Action::OpenNextTab => {}
            },
            OpenBox::RecentBooks(recent_books) => match action {
                Action::Move(motion) => recent_books.rows.move_by(motion, count, rows_that_fit),
                Action::Narrow => recent_books.rows.start_narrowing(rows_that_fit),
                Action::RemoveSelectedRow if recent_books.is_open_book_selected() => {
                    return Some(Request::ShowError(OPEN_BOOK_STAYS));
                }
                Action::RemoveSelectedRow => {
                    let removed = recent_books.remove_selected(rows_that_fit)?;
                    if recent_books.is_empty() {
                        self.stack.pop();
                    }
                    return Some(Request::ForgetBook(removed));
                }
                Action::ChooseSelectedRow if recent_books.is_open_book_selected() => {
                    self.stack.pop();
                }
                Action::ChooseSelectedRow => {
                    let chosen = recent_books.selected()?.clone();
                    if !chosen.is_moved() {
                        return Some(Request::OpenBook {
                            path: chosen.path,
                            moved_book: None,
                        });
                    }
                    let file_picker = FilePicker::for_moved_book(chosen, rows_that_fit);
                    self.stack.push(OpenBox::FilePicker(file_picker));
                }
                Action::GoUpFolder
                | Action::StepSelectedSetting(_)
                | Action::ResetSelectedSetting
                | Action::OpenNextTab => {}
            },
            OpenBox::FilePicker(file_picker) => match action {
                Action::Move(motion) => file_picker.rows.move_by(motion, count, rows_that_fit),
                Action::Narrow => file_picker.rows.start_narrowing(rows_that_fit),
                Action::GoUpFolder => file_picker.go_up_folder(rows_that_fit),
                Action::ChooseSelectedRow => {
                    let chosen = file_picker.selected()?;
                    match chosen.kind {
                        FileKind::Folder => file_picker.go_into(&chosen.path, rows_that_fit),
                        FileKind::Book => {
                            return Some(Request::OpenBook {
                                path: chosen.path,
                                moved_book: file_picker.moved_book_to_point_to.clone(),
                            });
                        }
                    }
                }
                Action::RemoveSelectedRow
                | Action::StepSelectedSetting(_)
                | Action::ResetSelectedSetting
                | Action::OpenNextTab => {}
            },
            OpenBox::Keys(keys_box) => match action {
                Action::Move(motion) => keys_box.scroll_by(motion, count, rows_that_fit),
                Action::Narrow => {
                    keys_box.narrowed.start_narrowing(rows_that_fit);
                    keys_box.show_from_top();
                }
                Action::ChooseSelectedRow
                | Action::RemoveSelectedRow
                | Action::GoUpFolder
                | Action::StepSelectedSetting(_)
                | Action::ResetSelectedSetting
                | Action::OpenNextTab => {}
            },
            OpenBox::Settings(settings_box) => match action {
                Action::Move(motion) => settings_box.move_by(motion, count),
                Action::OpenNextTab => settings_box.open_next_tab(count),
                Action::Narrow => settings_box.start_narrowing(),
                Action::StepSelectedSetting(direction) => {
                    let step = Step {
                        direction,
                        count: StepCount(count.unwrap_or(1)),
                    };
                    return Some(Request::StepSetting(settings_box.selected_setting(), step));
                }
                Action::ResetSelectedSetting => {
                    return Some(Request::ResetSetting(settings_box.selected_setting()));
                }
                Action::ChooseSelectedRow | Action::RemoveSelectedRow | Action::GoUpFolder => {}
            },
        }
        None
    }
}

#[cfg(test)]
mod tests;
