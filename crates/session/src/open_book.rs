use std::path::{Path, PathBuf};
use std::sync::Arc;

use book::{Book, ContentsEntry, ContentsLevel, open_error};
use content::{ChapterIndex, CharacterCount, Place};
use laid_out_book::{EveryChapterIsEmpty, LaidOutBook, PageOfTheBook, WorkOfLaidOutBooks};
use layout::pages::Page;

use crate::book_strip::PiecesOfTheBook;
use crate::chapter_lengths::ChapterLengths;
use crate::jump_list::JumpList;
use crate::mark::Marks;
use crate::moving::AskedPage;
use crate::saved_state::{CurrentBook, SavedBook, SavedState};
use crate::search::{MarkedMatches, Search};
use crate::visual_mode::VisualMode;
use crate::{RequestsToTheWindow, Session};

const WORDS_FOR_NO_SUCH_FILE: &str = "no such file";
const WORDS_FOR_A_FILE_THAT_IS_NOT_AN_EPUB: &str = "lege opens only EPUB books";
const WORDS_FOR_A_DAMAGED_BOOK: &str = "the book is damaged";
const WORDS_FOR_A_BOOK_LOCKED_BY_DRM: &str = "the book is locked by DRM";
const WORDS_FOR_A_FILE_THAT_CANNOT_BE_READ: &str = "the file cannot be read";
const WORDS_FOR_AN_EMPTY_BOOK: &str = "the book is empty";
const VARIABLE_OF_THE_HOME_FOLDER: &str = "HOME";
const START_OF_A_PATH_IN_THE_HOME_FOLDER: &str = "~/";
const ROW_OF_THE_BOOK_AFTER_THE_LAST_BOOK: usize = 1;

pub(crate) struct OpenBook {
    pub(crate) book: Arc<Book>,
    pub(crate) laid_out_book: LaidOutBook,
    pub(crate) title: String,
    pub(crate) contents: Vec<ContentsEntry>,
    pub(crate) pieces: PiecesOfTheBook,
    pub(crate) shown: Option<PageOfTheBook>,
    pub(crate) place: Place,
    pub(crate) jump_list: JumpList,
    pub(crate) search: Option<Search>,
    pub(crate) marks: Marks,
    pub(crate) saved_book: SavedBook,
}

enum Opening {
    Book(Box<OpenBook>),
    Folder(PathBuf),
    Failure(&'static str),
}

impl OpenBook {
    fn open(
        path: &Path,
        saved_state: &SavedState,
        moved_book_whose_place_it_takes: Option<SavedBook>,
        work_of_laid_out_books: &WorkOfLaidOutBooks,
    ) -> Opening {
        match std::fs::metadata(path) {
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                eprintln!("lege: no such file: {}", path.display());
                return Opening::Failure(WORDS_FOR_NO_SUCH_FILE);
            }
            Err(error) => {
                eprintln!("lege: {}: {error}", path.display());
                return Opening::Failure(WORDS_FOR_A_FILE_THAT_CANNOT_BE_READ);
            }
            Ok(metadata) if metadata.is_dir() => return Opening::Folder(path.to_path_buf()),
            Ok(_) => {}
        }
        let real_path = std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
        let book = match Book::open(&real_path) {
            Ok(book) => book,
            Err(error) => {
                eprintln!("lege: {}: {error}", path.display());
                return Opening::Failure(match error.failure {
                    open_error::Failure::NotEpub => WORDS_FOR_A_FILE_THAT_IS_NOT_AN_EPUB,
                    open_error::Failure::Damaged => WORDS_FOR_A_DAMAGED_BOOK,
                    open_error::Failure::LockedByDrm => WORDS_FOR_A_BOOK_LOCKED_BY_DRM,
                    open_error::Failure::FileCannotBeRead => WORDS_FOR_A_FILE_THAT_CANNOT_BE_READ,
                });
            }
        };
        let title = book.title().unwrap_or_else(|| {
            real_path
                .file_name()
                .unwrap_or(real_path.as_os_str())
                .to_string_lossy()
                .into_owned()
        });
        let saved_book = match moved_book_whose_place_it_takes {
            Some(moved_book) => moved_book.found_at(&real_path, book.fingerprint(), &title),
            None => saved_state.book(&real_path, book.fingerprint(), &title),
        };
        let contents = book.table_of_contents();
        let first_chapter_of_each_top_level_entry: Vec<ChapterIndex> = contents
            .iter()
            .filter(|entry| entry.level == ContentsLevel::TOP)
            .map(|entry| entry.chapter)
            .collect();
        let pieces = if first_chapter_of_each_top_level_entry.is_empty() {
            PiecesOfTheBook::one_for_each_chapter(book.chapter_count())
        } else {
            PiecesOfTheBook::starting_at(
                &first_chapter_of_each_top_level_entry,
                book.chapter_count(),
            )
        };
        let book = Arc::new(book);
        Opening::Book(Box::new(OpenBook {
            title,
            contents,
            pieces,
            laid_out_book: LaidOutBook::of(book.clone(), work_of_laid_out_books),
            book,
            shown: None,
            place: saved_book.place,
            jump_list: JumpList::default(),
            search: None,
            marks: saved_book.marks.clone(),
            saved_book,
        }))
    }

    pub(crate) fn page_holding(&self, place: Place) -> Result<PageOfTheBook, &'static str> {
        self.laid_out_book
            .page_holding(place)
            .map_err(|EveryChapterIsEmpty| {
                eprintln!(
                    "lege: {}: every chapter is empty",
                    self.saved_book.path.display()
                );
                WORDS_FOR_AN_EMPTY_BOOK
            })
    }

    pub(crate) fn chapter_lengths(&self) -> ChapterLengths {
        ChapterLengths(self.laid_out_book.chapter_lengths())
    }

    pub(crate) fn pages_of_the_shown_chapter(&self) -> Option<Arc<[Page]>> {
        self.laid_out_book
            .pages_of(self.shown.as_ref()?.chapter)
            .ok()
    }

    pub(crate) fn show_the_page_of_the_chapter_starting_at(&mut self, start: CharacterCount) {
        let Some(shown) = self
            .shown
            .as_ref()
            .filter(|shown| shown.characters.start != start)
        else {
            return;
        };
        let start_of_the_page = Place {
            chapter: shown.chapter,
            distance_from_chapter_start: start,
        };
        if let Ok(page) = self.laid_out_book.page_holding(start_of_the_page) {
            self.shown = Some(page);
            self.rest_on_the_shown_page();
        }
    }

    pub(crate) fn rest_the_cursor_of(&mut self, visual_mode: &mut VisualMode) {
        let (Some(shown), Some(pages)) = (&self.shown, self.pages_of_the_shown_chapter()) else {
            return;
        };
        if let Some(start_of_the_page) = visual_mode.rest_on(shown, &pages) {
            self.show_the_page_of_the_chapter_starting_at(start_of_the_page);
        }
    }

    pub(crate) fn marked_matches(&self) -> MarkedMatches<'_> {
        match (&self.search, &self.shown) {
            (Some(search), Some(page)) => search.marked_on(page),
            _ => MarkedMatches::default(),
        }
    }

    pub(crate) fn rest_on_the_shown_page(&mut self) {
        let Some(shown) = &self.shown else {
            return;
        };
        self.place = shown.start();
    }

    pub(crate) fn end_of_the_shown_page(&self) -> Place {
        let Some(shown) = self.shown.as_ref().filter(|shown| {
            shown.chapter == self.place.chapter
                && shown
                    .characters
                    .contains(&self.place.distance_from_chapter_start)
        }) else {
            return self.place;
        };
        Place {
            chapter: shown.chapter,
            distance_from_chapter_start: shown.characters.end,
        }
    }

    pub(crate) fn to_save(&self) -> Option<CurrentBook<'_>> {
        self.shown.as_ref()?;
        Some(CurrentBook {
            found: &self.saved_book,
            place: self.place,
            marks: &self.marks,
            count_percent: Box::new(|| {
                self.chapter_lengths()
                    .percent_at(self.end_of_the_shown_page())
            }),
        })
    }
}

impl Session {
    pub(crate) fn start_with(&mut self, path: &Path) {
        match OpenBook::open(path, &self.saved_state, None, &self.work_of_laid_out_books) {
            Opening::Book(open_book) => self.open_book = Some(*open_book),
            Opening::Folder(folder) => self.boxes.open_file_picker(&folder),
            Opening::Failure(reason) => self.command_box.show_error(reason, None),
        }
    }

    pub(crate) fn start_with_the_last_book(&mut self) {
        let Some(last_book) = self.saved_state.last_book() else {
            return;
        };
        if !last_book.is_moved() {
            match OpenBook::open(
                &last_book.path,
                &self.saved_state,
                None,
                &self.work_of_laid_out_books,
            ) {
                Opening::Book(open_book) => {
                    self.open_book = Some(*open_book);
                    self.is_last_book_awaiting_page = true;
                    return;
                }
                Opening::Folder(_) => self
                    .command_box
                    .show_error(WORDS_FOR_A_FILE_THAT_IS_NOT_AN_EPUB, None),
                Opening::Failure(reason) => self.command_box.show_error(reason, None),
            }
        }
        self.start_on_recent_books();
    }

    fn start_on_recent_books(&mut self) {
        self.boxes.open_recent_books(
            self.saved_state.books_most_recent_first(),
            ROW_OF_THE_BOOK_AFTER_THE_LAST_BOOK,
            None,
        );
    }

    pub(crate) fn leave_empty_book(&mut self, reason: &'static str) {
        self.open_book = None;
        self.boxes.close_all();
        self.command_box.show_error(reason, None);
        if std::mem::take(&mut self.is_last_book_awaiting_page) {
            self.start_on_recent_books();
        }
    }

    pub(crate) fn open_from_a_box(
        &mut self,
        path: &Path,
        moved_book_whose_place_it_takes: Option<SavedBook>,
    ) -> Result<RequestsToTheWindow, &'static str> {
        match self.open(path, moved_book_whose_place_it_takes) {
            Opening::Book(new_book) => self.show_in_place_of_open_book(*new_book)?,
            Opening::Folder(_) => return Err(WORDS_FOR_A_FILE_THAT_IS_NOT_AN_EPUB),
            Opening::Failure(reason) => return Err(reason),
        }
        Ok(RequestsToTheWindow::default())
    }

    pub(crate) fn open_the_typed_path(
        &mut self,
        typed_path: &str,
    ) -> Result<RequestsToTheWindow, &'static str> {
        let path = match typed_path.strip_prefix(START_OF_A_PATH_IN_THE_HOME_FOLDER) {
            Some(inside_the_home_folder) => std::env::var_os(VARIABLE_OF_THE_HOME_FOLDER)
                .map_or(PathBuf::from(typed_path), |home_folder| {
                    PathBuf::from(home_folder).join(inside_the_home_folder)
                }),
            None => PathBuf::from(typed_path),
        };
        match self.open(&path, None) {
            Opening::Book(new_book) => self.show_in_place_of_open_book(*new_book)?,
            Opening::Folder(folder) => self.boxes.open_file_picker(&folder),
            Opening::Failure(reason) => return Err(reason),
        }
        Ok(RequestsToTheWindow::default())
    }

    fn open(&mut self, path: &Path, moved_book_whose_place_it_takes: Option<SavedBook>) -> Opening {
        self.write_saved_state();
        OpenBook::open(
            path,
            &self.saved_state,
            moved_book_whose_place_it_takes,
            &self.work_of_laid_out_books,
        )
    }

    fn show_in_place_of_open_book(&mut self, new_book: OpenBook) -> Result<(), &'static str> {
        let first_page = match self.settings_of_the_layout() {
            Some(settings) => {
                new_book.laid_out_book.lay_out_for(settings);
                Some(new_book.page_holding(new_book.place)?)
            }
            None => None,
        };
        self.open_book = Some(new_book);
        self.is_last_book_awaiting_page = false;
        self.boxes.close_all();
        self.link_labels = None;
        self.visual_mode = None;
        if let Some(first_page) = first_page {
            self.show(first_page, AskedPage::OfThePlace);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests;
