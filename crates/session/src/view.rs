use std::ops::Range;
use std::sync::Arc;

use book::Book;
use content::{CharacterCount, PictureHref};
use laid_out_book::SharedPage;
use laid_out_book::search::Match;

use crate::config::Settings;
use crate::link_labels::LinkLabel;
use crate::open_book::OpenBook;
use crate::position_box::MarksOnTheStrip;
use crate::search::MarkedMatches;
use crate::{KeyHint, Session, Theme, boxes, command_box};

const TITLE_OF_THE_EMPTY_WINDOW: &str = "lege";
const HINTS_OF_THE_EMPTY_WINDOW: [KeyHint; 4] = [
    KeyHint {
        key: "o",
        what_the_key_does: "open a book",
    },
    KeyHint {
        key: ":",
        what_the_key_does: "type a command",
    },
    KeyHint {
        key: "q",
        what_the_key_does: "quit",
    },
    KeyHint {
        key: "?",
        what_the_key_does: "show the keys",
    },
];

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
    pub shown_box: Option<boxes::View>,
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
        let marks = if self.pending_keys.is_awaiting_mark_to_jump_to() {
            MarksOnTheStrip::Shown
        } else {
            MarksOnTheStrip::Hidden
        };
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
            shown_box: self.boxes.view(self.open_book.as_ref(), marks),
            pending_key_and_count: Some(self.pending_keys.text()).filter(|text| !text.is_empty()),
        }
    }
}

#[cfg(test)]
mod tests;
