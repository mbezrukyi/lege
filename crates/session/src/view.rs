use std::ops::Range;
use std::sync::Arc;

use book::Book;
use content::{CharacterCount, PictureHref};
use laid_out_book::{Match, SharedPage};

use crate::command::KEY_BEFORE_THE_MARK_TO_JUMP_TO;
use crate::config::Settings;
use crate::link_labels::LinkLabel;
use crate::shown_box::{MarksOnTheStrip, ShownBox};
use crate::{
    CommandBox, HINTS_OF_THE_EMPTY_WINDOW, KeyHint, OpenBook, Session, TITLE_OF_THE_EMPTY_WINDOW,
    Theme,
};

#[derive(Clone, PartialEq)]
pub struct View {
    pub title: String,
    pub page: Option<SharedPage>,
    pub pictures: Option<Pictures>,
    pub matches_on_the_page: Vec<Match>,
    pub current_match: Option<Match>,
    pub link_labels: Option<Vec<LinkLabel>>,
    pub cursor: Option<Range<CharacterCount>>,
    pub selection: Option<Range<CharacterCount>>,
    pub theme: Theme,
    pub settings: Settings,
    pub hints_of_the_empty_window: Option<&'static [KeyHint]>,
    pub command_box: Option<CommandBox>,
    pub shown_box: Option<ShownBox>,
    pub pending_key_and_count: Option<String>,
}

#[derive(Clone)]
pub struct Pictures {
    book: Arc<Book>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ViewChange {
    Changed,
    Unchanged,
}

impl Pictures {
    pub fn bytes_of(&self, href: &PictureHref) -> Option<Vec<u8>> {
        self.book.picture(href)
    }
}

impl PartialEq for Pictures {
    fn eq(&self, other: &Pictures) -> bool {
        Arc::ptr_eq(&self.book, &other.book)
    }
}

impl Session {
    pub fn view(&self) -> View {
        let shown = self
            .open_book
            .as_ref()
            .and_then(|open_book| open_book.shown.as_ref());
        let book_behind = self
            .behind_the_open_book_until_it_has_a_page
            .as_ref()
            .and_then(|behind| behind.book.as_ref());
        let (page, pictures) = [self.open_book.as_ref(), book_behind]
            .into_iter()
            .flatten()
            .find_map(|book| {
                let pictures = Pictures {
                    book: book.book.clone(),
                };
                Some((book.shown.as_ref()?.page.clone(), pictures))
            })
            .unzip();
        let (matches_on_the_page, current_match) = self
            .open_book
            .as_ref()
            .map_or((&[][..], None), OpenBook::marked_matches);
        View {
            title: self
                .open_book
                .as_ref()
                .map_or(TITLE_OF_THE_EMPTY_WINDOW, |open_book| &open_book.title)
                .to_string(),
            page,
            pictures,
            matches_on_the_page: matches_on_the_page.to_vec(),
            current_match: current_match.cloned(),
            link_labels: self
                .link_labels
                .as_ref()
                .map(|link_labels| link_labels.that_still_fit().to_vec()),
            cursor: self
                .visual_mode
                .as_ref()
                .zip(shown)
                .and_then(|(visual_mode, shown)| visual_mode.shown_cursor(shown.chapter)),
            selection: self
                .visual_mode
                .as_ref()
                .zip(shown)
                .and_then(|(visual_mode, shown)| visual_mode.selected_in(shown.chapter)),
            theme: self.theme,
            settings: self.settings.clone(),
            hints_of_the_empty_window: self
                .open_book
                .is_none()
                .then_some(&HINTS_OF_THE_EMPTY_WINDOW),
            command_box: self.command_box(),
            shown_box: self.shown_box(),
            pending_key_and_count: Some(&self.pending_key_and_count)
                .filter(|shown| !shown.is_empty())
                .cloned(),
        }
    }

    fn command_box(&self) -> Option<CommandBox> {
        if let Some(typed_command) = &self.typed_command {
            return Some(CommandBox::Command {
                typed: typed_command.text().to_string(),
                rest_of_the_name: typed_command.rest_of_the_name(),
            });
        }
        if let Some(error) = &self.error {
            return Some(CommandBox::Error {
                typed: error.typed.clone(),
                reason: error.reason.to_string(),
            });
        }
        if let Some(words) = self.message {
            return Some(CommandBox::Message { words });
        }
        let search = self.open_book.as_ref()?.search.as_ref()?;
        let current = search
            .current
            .as_ref()
            .filter(|_| self.is_match_count_shown)?;
        Some(CommandBox::Search {
            typed: search.typed.clone(),
            number_of_the_current_match: search.matches.index_of(current)? + 1,
            match_count: search.matches.count(),
        })
    }

    fn shown_box(&self) -> Option<ShownBox> {
        if let Some(keys_box) = &self.keys_box {
            return Some(ShownBox::Keys(
                keys_box.shown(self.rows_that_fit_in_a_box()),
            ));
        }
        if let Some(file_picker) = &self.file_picker {
            return Some(ShownBox::FilePicker(
                file_picker.shown(self.rows_that_fit_in_a_box()),
            ));
        }
        if let Some(recent_books) = &self.recent_books {
            return Some(ShownBox::RecentBooks(
                recent_books.shown(self.rows_that_fit_in_a_box()),
            ));
        }
        let open_book = self.open_book.as_ref()?;
        if let Some(list_box) = &self.contents_box {
            return Some(ShownBox::TableOfContents(
                open_book.table_of_contents(list_box, self.rows_that_fit_in_a_box()),
            ));
        }
        let is_a_mark_to_jump_to_awaited = self.pending_keys == [KEY_BEFORE_THE_MARK_TO_JUMP_TO];
        if is_a_mark_to_jump_to_awaited {
            return Some(ShownBox::Position(
                open_book.position_box(MarksOnTheStrip::Shown),
            ));
        }
        self.is_position_box_shown
            .then(|| ShownBox::Position(open_book.position_box(MarksOnTheStrip::Hidden)))
    }
}
