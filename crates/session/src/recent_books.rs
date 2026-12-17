use std::path::PathBuf;

use content::Place;

use crate::narrowed_rows::{IndexInTheWholeList, NarrowedRows, Narrowing};
use crate::saved_state::SavedBook;

const PERCENT_OF_A_FINISHED_BOOK: usize = 100;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StateMark {
    NotStarted,
    ReadTo { percent: usize },
    Finished,
    Moved,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecentBooksBox {
    pub narrowing: Option<Narrowing>,
    pub shown_rows: Vec<RecentBookRow>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecentBookRow {
    pub name: String,
    pub state_mark: StateMark,
    pub is_selected: bool,
}

struct RecentBook {
    saved_book: SavedBook,
    state_mark: StateMark,
}

pub(crate) struct RecentBooks {
    books: Vec<RecentBook>,
    open_book_path: Option<PathBuf>,
    pub(crate) rows: NarrowedRows,
}

fn state_mark_of(saved_book: &SavedBook) -> StateMark {
    if saved_book.is_moved() {
        StateMark::Moved
    } else if saved_book.place == Place::default() {
        StateMark::NotStarted
    } else if saved_book.progress_in_percent >= PERCENT_OF_A_FINISHED_BOOK {
        StateMark::Finished
    } else {
        StateMark::ReadTo {
            percent: saved_book.progress_in_percent,
        }
    }
}

impl RecentBooks {
    pub(crate) fn of(
        books_most_recent_first: Vec<SavedBook>,
        selected: usize,
        open_book_path: Option<PathBuf>,
        rows_that_fit_in_the_box: usize,
    ) -> RecentBooks {
        let books: Vec<RecentBook> = books_most_recent_first
            .into_iter()
            .map(|saved_book| RecentBook {
                state_mark: state_mark_of(&saved_book),
                saved_book,
            })
            .collect();
        let names = books
            .iter()
            .map(|book| book.saved_book.title.clone())
            .collect();
        let last_book = books.len().saturating_sub(1);
        RecentBooks {
            books,
            open_book_path,
            rows: NarrowedRows::of(
                names,
                IndexInTheWholeList(selected.min(last_book)),
                rows_that_fit_in_the_box,
            ),
        }
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.books.is_empty()
    }

    pub(crate) fn selected(&self) -> Option<&SavedBook> {
        let IndexInTheWholeList(selected) = self.rows.selected()?;
        self.books.get(selected).map(|book| &book.saved_book)
    }

    pub(crate) fn is_open_book_selected(&self) -> bool {
        self.selected()
            .is_some_and(|selected| self.open_book_path.as_ref() == Some(&selected.path))
    }

    pub(crate) fn remove_the_selected(
        &mut self,
        rows_that_fit_in_the_box: usize,
    ) -> Option<SavedBook> {
        let IndexInTheWholeList(selected) = self.rows.selected()?;
        let removed = self.books.remove(selected);
        self.rows.remove_the_selected(rows_that_fit_in_the_box);
        Some(removed.saved_book)
    }

    pub(crate) fn shown(&self, rows_that_fit_in_the_box: usize) -> RecentBooksBox {
        RecentBooksBox {
            narrowing: self.rows.narrowing(),
            shown_rows: self
                .rows
                .shown(rows_that_fit_in_the_box)
                .filter_map(|row| {
                    let book = self.books.get(row.index.0)?;
                    Some(RecentBookRow {
                        name: book.saved_book.title.clone(),
                        state_mark: book.state_mark,
                        is_selected: row.is_selected,
                    })
                })
                .collect(),
        }
    }
}
