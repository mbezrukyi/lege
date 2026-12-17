use std::ops::Range;
use std::sync::Arc;

use book::Book;
use content::{CharacterCount, PictureHref};
use laid_out_book::{Match, SharedPage};

use crate::config::Settings;
use crate::link_labels::LinkLabel;
use crate::open_book::OpenBook;
use crate::search::MarkedMatches;
use crate::shown_box::{MarksOnTheStrip, ShownBox};
use crate::{
    HINTS_OF_THE_EMPTY_WINDOW, KeyHint, Session, TITLE_OF_THE_EMPTY_WINDOW, Theme, command_box,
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
    pub command_box: Option<command_box::View>,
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
        let marked_matches = self
            .open_book
            .as_ref()
            .map_or(MarkedMatches::default(), OpenBook::marked_matches);
        View {
            title: self
                .open_book
                .as_ref()
                .map_or(TITLE_OF_THE_EMPTY_WINDOW, |open_book| &open_book.title)
                .to_string(),
            page: shown.map(|shown| shown.page.clone()),
            pictures: self
                .open_book
                .as_ref()
                .filter(|open_book| open_book.shown.is_some())
                .map(|open_book| Pictures {
                    book: open_book.book.clone(),
                }),
            matches_on_the_page: marked_matches.on_page.to_vec(),
            current_match: marked_matches.current.cloned(),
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
            settings: self.config.settings().clone(),
            hints_of_the_empty_window: self
                .open_book
                .is_none()
                .then_some(&HINTS_OF_THE_EMPTY_WINDOW),
            command_box: self.command_box.view(),
            shown_box: self.shown_box(),
            pending_key_and_count: Some(self.pending_keys.text()).filter(|text| !text.is_empty()),
        }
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
        if self.pending_keys.is_awaiting_mark_to_jump_to() {
            return Some(ShownBox::Position(
                open_book.position_box(MarksOnTheStrip::Shown),
            ));
        }
        self.is_position_box_shown
            .then(|| ShownBox::Position(open_book.position_box(MarksOnTheStrip::Hidden)))
    }
}
