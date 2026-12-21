use std::borrow::Cow;
use std::cell::OnceCell;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use book::{Book, TableOfContents, open_error};
use content::{CharacterCount, Place};
use laid_out_book::{BookPage, EveryChapterIsEmpty, LaidOutBook, SharedPage};
use layout::pages::Page;
use layout::wide_tables::{Positions, Scroll};

use crate::book_edge::{EntryPlace, Pieces};
use crate::chapter_lengths::ChapterLengths;
use crate::jump_list::JumpList;
use crate::mark::Marks;
use crate::moving::AskedPage;
use crate::saved_state::{CurrentBook, SavedBook, SavedState};
use crate::search::{HighlightedMatches, Search};
use crate::shown_text::ShownText;
use crate::visual_mode::VisualMode;
use crate::{Session, WindowRequests};

const WORDS_FOR_NO_SUCH_FILE: &str = "no such file";
const WORDS_FOR_NOT_EPUB: &str = "lege opens only EPUB books";
const WORDS_FOR_DAMAGED_BOOK: &str = "the book is damaged";
const WORDS_FOR_BOOK_LOCKED_BY_DRM: &str = "the book is locked by DRM";
const WORDS_FOR_UNREADABLE_FILE: &str = "the file cannot be read";
const WORDS_FOR_EMPTY_BOOK: &str = "the book is empty";
const HOME_FOLDER_VARIABLE: &str = "HOME";
const HOME_FOLDER_PREFIX: &str = "~/";
const ROW_AFTER_LAST_BOOK: usize = 1;

pub(crate) struct OpenBook {
    pub(crate) book: Arc<Book>,
    pub(crate) laid_out_book: LaidOutBook,
    pub(crate) title: String,
    pub(crate) table_of_contents: TableOfContents,
    pieces: OnceCell<Pieces>,
    pub(crate) shown: Option<BookPage>,
    wide_table_positions: Positions,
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
        moved_book: Option<SavedBook>,
        laid_out_book_resources: &laid_out_book::Resources,
    ) -> Opening {
        match std::fs::metadata(path) {
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                eprintln!("lege: no such file: {}", path.display());
                return Opening::Failure(WORDS_FOR_NO_SUCH_FILE);
            }
            Err(error) => {
                eprintln!("lege: {}: {error}", path.display());
                return Opening::Failure(WORDS_FOR_UNREADABLE_FILE);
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
                    open_error::Failure::NotEpub => WORDS_FOR_NOT_EPUB,
                    open_error::Failure::Damaged => WORDS_FOR_DAMAGED_BOOK,
                    open_error::Failure::LockedByDrm => WORDS_FOR_BOOK_LOCKED_BY_DRM,
                    open_error::Failure::FileCannotBeRead => WORDS_FOR_UNREADABLE_FILE,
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
        let saved_book = match moved_book {
            Some(moved_book) => moved_book.found_at(&real_path, book.fingerprint(), &title),
            None => saved_state.book(&real_path, book.fingerprint(), &title),
        };
        let table_of_contents = book.table_of_contents();
        let book = Arc::new(book);
        Opening::Book(Box::new(OpenBook {
            title,
            table_of_contents,
            pieces: OnceCell::new(),
            laid_out_book: LaidOutBook::of(book.clone(), laid_out_book_resources),
            book,
            shown: None,
            wide_table_positions: Positions::default(),
            place: saved_book.place,
            jump_list: JumpList::default(),
            search: None,
            marks: saved_book.marks.clone(),
            saved_book,
        }))
    }

    pub(crate) fn page_holding(&self, place: Place) -> Result<BookPage, &'static str> {
        self.laid_out_book
            .page_holding(place)
            .map_err(|EveryChapterIsEmpty| {
                eprintln!(
                    "lege: {}: every chapter is empty",
                    self.saved_book.path.display()
                );
                WORDS_FOR_EMPTY_BOOK
            })
    }

    pub(crate) fn chapter_lengths(&self) -> ChapterLengths {
        ChapterLengths(self.laid_out_book.chapter_lengths())
    }

    pub(crate) fn pieces(&self) -> &Pieces {
        self.pieces.get_or_init(|| {
            let entry_places: Vec<EntryPlace> = self
                .table_of_contents
                .entries()
                .iter()
                .map(|entry| EntryPlace {
                    level: entry.level,
                    place: entry
                        .target
                        .as_ref()
                        .map(|target| self.contents_target_place(target)),
                })
                .collect();
            Pieces::of(&entry_places, &self.chapter_lengths())
        })
    }

    pub(crate) fn shown_chapter_pages(&self) -> Option<Arc<[Page]>> {
        self.laid_out_book
            .pages_of(self.shown.as_ref()?.chapter)
            .ok()
    }

    pub(crate) fn shown_text(&self) -> Option<ShownText> {
        let laid_out_pages = self.shown_chapter_pages()?;
        let shown_pages: Vec<Cow<'_, Page>> = laid_out_pages
            .iter()
            .map(|page| {
                self.wide_table_positions
                    .scrolled(page)
                    .map_or(Cow::Borrowed(page), Cow::Owned)
            })
            .collect();
        Some(ShownText::of(shown_pages.iter().map(Cow::as_ref)))
    }

    pub(crate) fn show(&mut self, laid_out: BookPage) {
        let is_in_shown_chapter = self
            .shown
            .as_ref()
            .is_some_and(|shown| shown.chapter == laid_out.chapter);
        if is_in_shown_chapter {
            self.wide_table_positions
                .keep_those_on(&laid_out.characters);
        } else {
            self.wide_table_positions = Positions::default();
        }
        self.shown = Some(match self.wide_table_positions.scrolled(&laid_out.page) {
            Some(scrolled) => BookPage {
                page: SharedPage::from(scrolled),
                ..laid_out
            },
            None => laid_out,
        });
    }

    pub(crate) fn scroll_wide_tables(&mut self, scroll: &Scroll) {
        let Some(shown) = &self.shown else {
            return;
        };
        let Ok(laid_out) = self.laid_out_book.page_holding(shown.start()) else {
            return;
        };
        let positions_before = self.wide_table_positions.clone();
        self.wide_table_positions.scroll(&laid_out.page, scroll);
        if self.wide_table_positions != positions_before {
            self.show(laid_out);
        }
    }

    pub(crate) fn scroll_wide_table_to_cursor_of(&mut self, visual_mode: &VisualMode) {
        let cursor = self
            .shown
            .as_ref()
            .and_then(|shown| visual_mode.shown_cursor(shown.chapter));
        if let Some(cursor) = cursor {
            self.scroll_wide_tables(&Scroll::ToShow(cursor));
        }
    }

    pub(crate) fn show_page_starting_at(&mut self, start: CharacterCount) {
        let Some(shown) = self
            .shown
            .as_ref()
            .filter(|shown| shown.characters.start != start)
        else {
            return;
        };
        let page_start = Place {
            chapter: shown.chapter,
            distance_from_chapter_start: start,
        };
        if let Ok(page) = self.laid_out_book.page_holding(page_start) {
            self.show(page);
            self.rest_on_shown_page();
        }
    }

    pub(crate) fn rest_cursor_of(&mut self, visual_mode: &mut VisualMode) {
        let (Some(shown), Some(text)) = (&self.shown, self.shown_text()) else {
            return;
        };
        if let Some(page_start) = visual_mode.rest_on(shown, &text) {
            self.show_page_starting_at(page_start);
        }
    }

    pub(crate) fn highlighted_matches(&self) -> HighlightedMatches<'_> {
        match (&self.search, &self.shown) {
            (Some(search), Some(page)) => search.highlighted_on(page),
            _ => HighlightedMatches::default(),
        }
    }

    pub(crate) fn rest_on_shown_page(&mut self) {
        let Some(shown) = &self.shown else {
            return;
        };
        self.place = shown.start();
    }

    pub(crate) fn shown_page_end(&self) -> Place {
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

    pub(crate) fn page_end_at(&self, place: Place) -> Place {
        match self.laid_out_book.page_holding(place) {
            Ok(page) => Place {
                chapter: page.chapter,
                distance_from_chapter_start: page.characters.end,
            },
            Err(EveryChapterIsEmpty) => place,
        }
    }

    pub(crate) fn to_save(&self) -> Option<CurrentBook<'_>> {
        self.shown.as_ref()?;
        Some(CurrentBook {
            found: &self.saved_book,
            place: self.place,
            marks: &self.marks,
            count_percent: Box::new(|| self.chapter_lengths().percent_at(self.shown_page_end())),
        })
    }
}

impl Session {
    pub(crate) fn start_with(&mut self, path: &Path) {
        match OpenBook::open(path, &self.saved_state, None, &self.laid_out_book_resources) {
            Opening::Book(open_book) => self.open_book = Some(*open_book),
            Opening::Folder(folder) => self.boxes.open_file_picker(&folder),
            Opening::Failure(reason) => self.command_box.show_error(reason, None),
        }
    }

    pub(crate) fn start_with_last_book(&mut self) {
        let Some(last_book) = self.saved_state.last_book() else {
            return;
        };
        if !last_book.is_moved() {
            match OpenBook::open(
                &last_book.path,
                &self.saved_state,
                None,
                &self.laid_out_book_resources,
            ) {
                Opening::Book(open_book) => {
                    self.open_book = Some(*open_book);
                    self.is_last_book_awaiting_page = true;
                    return;
                }
                Opening::Folder(_) => self.command_box.show_error(WORDS_FOR_NOT_EPUB, None),
                Opening::Failure(reason) => self.command_box.show_error(reason, None),
            }
        }
        self.start_on_recent_books();
    }

    fn start_on_recent_books(&mut self) {
        self.boxes.open_recent_books(
            self.saved_state.books_most_recent_first(),
            ROW_AFTER_LAST_BOOK,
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

    pub(crate) fn open_from_box(
        &mut self,
        path: &Path,
        moved_book: Option<SavedBook>,
    ) -> Result<WindowRequests, &'static str> {
        match self.open(path, moved_book) {
            Opening::Book(new_book) => self.replace_open_book(*new_book)?,
            Opening::Folder(_) => return Err(WORDS_FOR_NOT_EPUB),
            Opening::Failure(reason) => return Err(reason),
        }
        Ok(WindowRequests::default())
    }

    pub(crate) fn open_typed_path(
        &mut self,
        typed_path: &str,
    ) -> Result<WindowRequests, &'static str> {
        let path = match typed_path.strip_prefix(HOME_FOLDER_PREFIX) {
            Some(inside_home_folder) => std::env::var_os(HOME_FOLDER_VARIABLE)
                .map_or(PathBuf::from(typed_path), |home_folder| {
                    PathBuf::from(home_folder).join(inside_home_folder)
                }),
            None => PathBuf::from(typed_path),
        };
        match self.open(&path, None) {
            Opening::Book(new_book) => self.replace_open_book(*new_book)?,
            Opening::Folder(folder) => self.boxes.open_file_picker(&folder),
            Opening::Failure(reason) => return Err(reason),
        }
        Ok(WindowRequests::default())
    }

    fn open(&mut self, path: &Path, moved_book: Option<SavedBook>) -> Opening {
        self.write_saved_state();
        OpenBook::open(
            path,
            &self.saved_state,
            moved_book,
            &self.laid_out_book_resources,
        )
    }

    fn replace_open_book(&mut self, new_book: OpenBook) -> Result<(), &'static str> {
        let first_page = match self.page_setup() {
            Some(page_setup) => {
                new_book.laid_out_book.lay_out_for(page_setup);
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
            self.show(first_page, AskedPage::AtPlace);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests;
