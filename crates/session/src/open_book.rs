use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::SystemTime;

use book::{Book, ContentsEntry, ContentsLevel, OpenFailure};
use content::{ChapterIndex, CharacterCount, Place};
use laid_out_book::{EveryChapterIsEmpty, LaidOutBook, Match, PageOfTheBook, WorkOfLaidOutBooks};
use layout::Page;

use crate::book_strip::PiecesOfTheBook;
use crate::chapter_lengths::ChapterLengths;
use crate::file_picker::FilePicker;
use crate::jump_list::JumpList;
use crate::recent_books::RecentBooks;
use crate::saved_state::{SavedBook, SavedState};
use crate::visual_mode::VisualMode;
use crate::{AskedPage, RequestsToTheWindow, Search, Session};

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
    pub(crate) saved_book: SavedBook,
    pub(crate) newest_time_another_book_was_read: Option<SystemTime>,
    pub(crate) is_place_or_a_mark_unsaved: bool,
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
                    OpenFailure::NotAnEpub => WORDS_FOR_A_FILE_THAT_IS_NOT_AN_EPUB,
                    OpenFailure::Damaged => WORDS_FOR_A_DAMAGED_BOOK,
                    OpenFailure::LockedByDrm => WORDS_FOR_A_BOOK_LOCKED_BY_DRM,
                    OpenFailure::FileCannotBeRead => WORDS_FOR_A_FILE_THAT_CANNOT_BE_READ,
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
            newest_time_another_book_was_read: None,
            saved_book,
            is_place_or_a_mark_unsaved: false,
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
            characters_from_chapter_start: start,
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

    pub(crate) fn marked_matches(&self) -> (&[Match], Option<&Match>) {
        let Some(search) = self
            .search
            .as_ref()
            .filter(|search| search.are_matches_marked)
        else {
            return (&[], None);
        };
        let Some(page) = &self.shown else {
            return (&[], None);
        };
        let of_the_chapter = search.matches.of_chapter(page.chapter);
        let first =
            of_the_chapter.partition_point(|found| found.characters.end <= page.characters.start);
        let after_the_last =
            of_the_chapter.partition_point(|found| found.characters.start < page.characters.end);
        let on_the_page = &of_the_chapter[first..after_the_last.max(first)];
        let current = search
            .current
            .as_ref()
            .filter(|current| on_the_page.contains(current));
        (on_the_page, current)
    }

    pub(crate) fn rest_on_the_shown_page(&mut self) {
        let Some(shown) = &self.shown else {
            return;
        };
        self.place = shown.start();
        self.is_place_or_a_mark_unsaved = true;
    }
}

impl Session {
    pub(crate) fn start_with(&mut self, path: &Path) {
        match OpenBook::open(path, &self.saved_state, None, &self.work_of_laid_out_books) {
            Opening::Book(open_book) => self.open_book = Some(*open_book),
            Opening::Folder(folder) => self.open_file_picker_in(&folder),
            Opening::Failure(reason) => self.show_error(reason),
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
                Opening::Folder(_) => self.show_error(WORDS_FOR_A_FILE_THAT_IS_NOT_AN_EPUB),
                Opening::Failure(reason) => self.show_error(reason),
            }
        }
        self.start_on_recent_books();
    }

    fn start_on_recent_books(&mut self) {
        self.is_started_on_recent_books = true;
        self.recent_books = Some(RecentBooks::of(
            self.saved_state.books_most_recent_first(),
            ROW_OF_THE_BOOK_AFTER_THE_LAST_BOOK,
            self.rows_that_fit_in_a_box(),
        ));
    }

    pub(crate) fn leave_empty_book(&mut self, reason: &'static str) {
        self.open_book = None;
        self.show_error(reason);
        if std::mem::take(&mut self.is_last_book_awaiting_page) {
            self.start_on_recent_books();
        }
    }

    pub(crate) fn open_from_a_box(
        &mut self,
        path: &Path,
        moved_book_whose_place_it_takes: Option<SavedBook>,
    ) -> RequestsToTheWindow {
        let opened = match self.open(path, moved_book_whose_place_it_takes) {
            Opening::Book(new_book) => self.show_in_place_of_open_book(*new_book),
            Opening::Folder(_) => Err(WORDS_FOR_A_FILE_THAT_IS_NOT_AN_EPUB),
            Opening::Failure(reason) => Err(reason),
        };
        if let Err(reason) = opened {
            self.show_error(reason);
        }
        RequestsToTheWindow::default()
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
            Opening::Folder(folder) => self.open_file_picker_in(&folder),
            Opening::Failure(reason) => return Err(reason),
        }
        Ok(RequestsToTheWindow::default())
    }

    fn open_file_picker_in(&mut self, folder: &Path) {
        self.file_picker = Some(FilePicker::in_folder(folder, self.rows_that_fit_in_a_box()));
    }

    fn open(&mut self, path: &Path, moved_book_whose_place_it_takes: Option<SavedBook>) -> Opening {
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
        self.write_saved_state(self.now);
        self.open_book = Some(new_book);
        self.is_last_book_awaiting_page = false;
        self.recent_books = None;
        self.file_picker = None;
        self.contents_box = None;
        self.keys_box = None;
        self.link_labels = None;
        self.visual_mode = None;
        self.press_of_the_mouse = None;
        self.is_position_box_shown = false;
        if let Some(first_page) = first_page {
            self.show(first_page, AskedPage::OfThePlace);
        }
        Ok(())
    }

    pub(crate) fn write_newly_shown_book(&mut self) {
        self.is_last_book_awaiting_page = false;
        if let Some(open_book) = &mut self.open_book {
            self.saved_state
                .remove_other_books_of_same_file(&open_book.saved_book);
            open_book.newest_time_another_book_was_read = self
                .saved_state
                .newest_time_another_book_was_read(&open_book.saved_book);
        }
        self.write_saved_state(self.now);
    }
}

#[cfg(test)]
mod tests;
