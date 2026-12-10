mod job;
mod saved_state;

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime};

use book::Book;
pub use book::OpenError;
use content::{ChapterIndex, CharacterCount, PictureHref, Place};
use layout::{Page, PageSettings, Pixels, page_holding};

pub use job::{Job, WorkResult};
use job::{Landing, LayoutGeneration};
use saved_state::{ForAllBooks, SavedBook, SavedState};
use serde::{Deserialize, Serialize};

const DEFAULT_TEXT_SIZE: Pixels = Pixels(18.0);
const SMALLEST_TEXT_SIZE: Pixels = Pixels(10.0);
const LARGEST_TEXT_SIZE: Pixels = Pixels(40.0);
const TEXT_SIZE_STEP: Pixels = Pixels(2.0);
const WAIT_BEFORE_THE_SAVED_STATE_IS_WRITTEN: Duration = Duration::from_secs(1);
const LINE_SPACING: f32 = 1.45;
const COLUMN_WIDTH_IN_CHARACTERS: usize = 66;
const VERTICAL_MARGIN_IN_LINES: f32 = 2.0;
const TITLE_OF_A_BOOK_WITH_NO_TITLE: &str = "lege";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Key {
    Character(char),
    Control(char),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Time {
    pub monotonic: Instant,
    pub wall_clock: SystemTime,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Theme {
    #[default]
    Dark,
    Light,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WindowSize {
    pub width: Pixels,
    pub height: Pixels,
}

pub enum Event {
    Key(Key),
    Resized(WindowSize),
    WorkFinished(WorkResult),
    Wake,
    CloseRequested,
}

#[derive(Default)]
pub struct Response {
    pub should_quit: bool,
    pub jobs: Vec<Job>,
    pub wake_at: Option<Instant>,
}

pub struct View<'a> {
    pub title: &'a str,
    pub page: Option<&'a Page>,
    pub theme: Theme,
}

pub fn last_book(data_folder: &Path) -> Option<PathBuf> {
    SavedState::in_folder(data_folder).last_book()
}

#[derive(Clone)]
pub struct Pictures {
    book: Arc<Book>,
}

impl Pictures {
    pub fn bytes_of(&self, href: &PictureHref) -> Option<Vec<u8>> {
        self.book.picture(href)
    }
}

struct ShownChapter {
    index: ChapterIndex,
    pages: Vec<Page>,
    page: usize,
}

pub struct Session {
    book: Arc<Book>,
    title: String,
    window_size: Option<WindowSize>,
    shown: Option<ShownChapter>,
    generation: LayoutGeneration,
    is_layout_running: bool,
    is_text_size_newer_than_the_running_layout: bool,
    place: Place,
    text_size: Pixels,
    theme: Theme,
    saved_state: SavedState,
    saved_book: SavedBook,
    is_place_unsaved: bool,
    is_text_size_or_theme_unsaved: bool,
    write_due: Option<Instant>,
}

impl Session {
    pub fn open(book_path: &Path, data_folder: &Path, now: Time) -> Result<Session, OpenError> {
        let real_path =
            std::fs::canonicalize(book_path).unwrap_or_else(|_| book_path.to_path_buf());
        let book = Book::open(&real_path)?;
        let title = book
            .title()
            .unwrap_or_else(|| TITLE_OF_A_BOOK_WITH_NO_TITLE.to_string());
        let saved_state = SavedState::in_folder(data_folder);
        let saved_book = saved_state.book(&real_path, book.fingerprint(), &title);
        let for_all_books = saved_state.for_all_books();
        let mut session = Session {
            title,
            book: Arc::new(book),
            window_size: None,
            shown: None,
            generation: LayoutGeneration::default(),
            is_layout_running: false,
            is_text_size_newer_than_the_running_layout: false,
            place: saved_book.place,
            text_size: Pixels(
                for_all_books
                    .text_size
                    .clamp(SMALLEST_TEXT_SIZE.0, LARGEST_TEXT_SIZE.0),
            ),
            theme: for_all_books.theme,
            saved_state,
            saved_book,
            is_place_unsaved: false,
            is_text_size_or_theme_unsaved: false,
            write_due: None,
        };
        session.write_saved_state(now);
        Ok(session)
    }

    pub fn handle(&mut self, event: Event, now: Time) -> Response {
        let is_key = matches!(event, Event::Key(_));
        let mut response = match event {
            Event::Key(Key::Character('j')) => self.turn_forward(),
            Event::Key(Key::Character('k')) => self.turn_back(),
            Event::Key(Key::Character('+')) => {
                self.change_text_size(self.text_size + TEXT_SIZE_STEP)
            }
            Event::Key(Key::Character('-')) => {
                self.change_text_size(self.text_size - TEXT_SIZE_STEP)
            }
            Event::Key(Key::Control('r')) => self.switch_theme(),
            Event::Key(Key::Character('q')) | Event::CloseRequested => Response {
                should_quit: true,
                ..Response::default()
            },
            Event::Key(Key::Character(_) | Key::Control(_)) => Response::default(),
            Event::Resized(window_size) => self.resize(window_size),
            Event::WorkFinished(result) => self.take(result),
            Event::Wake => {
                if self.write_due.is_some_and(|due| due <= now.monotonic) {
                    self.write_saved_state(now);
                }
                Response::default()
            }
        };
        if response.should_quit {
            self.write_saved_state(now);
            return response;
        }
        let is_unsaved = self.is_place_unsaved || self.is_text_size_or_theme_unsaved;
        if is_unsaved && (is_key || self.write_due.is_none()) {
            self.write_due = Some(now.monotonic + WAIT_BEFORE_THE_SAVED_STATE_IS_WRITTEN);
        }
        response.wake_at = self.write_due;
        response
    }

    pub fn view(&self) -> View<'_> {
        View {
            title: &self.title,
            page: self
                .shown
                .as_ref()
                .and_then(|shown| shown.pages.get(shown.page)),
            theme: self.theme,
        }
    }

    pub fn pictures(&self) -> Pictures {
        Pictures {
            book: self.book.clone(),
        }
    }

    fn turn_forward(&mut self) -> Response {
        let Some(shown) = &mut self.shown else {
            return Response::default();
        };
        if shown.page + 1 < shown.pages.len() {
            shown.page += 1;
            self.rest_on_the_shown_page();
            return Response::default();
        }
        let next = ChapterIndex(shown.index.0 + 1);
        if next.0 < self.book.chapter_count() {
            return self.start_layout(next, Landing::FirstPage);
        }
        Response::default()
    }

    fn turn_back(&mut self) -> Response {
        let Some(shown) = &mut self.shown else {
            return Response::default();
        };
        if shown.page > 0 {
            shown.page -= 1;
            self.rest_on_the_shown_page();
            return Response::default();
        }
        match shown.index.0.checked_sub(1) {
            Some(previous) => self.start_layout(ChapterIndex(previous), Landing::LastPage),
            None => Response::default(),
        }
    }

    fn resize(&mut self, window_size: WindowSize) -> Response {
        if self.window_size == Some(window_size) {
            return Response::default();
        }
        self.window_size = Some(window_size);
        self.lay_out_again()
    }

    fn change_text_size(&mut self, text_size: Pixels) -> Response {
        let text_size = Pixels(text_size.0.clamp(SMALLEST_TEXT_SIZE.0, LARGEST_TEXT_SIZE.0));
        if text_size == self.text_size {
            return Response::default();
        }
        self.text_size = text_size;
        self.is_text_size_or_theme_unsaved = true;
        if self.is_layout_running {
            self.is_text_size_newer_than_the_running_layout = true;
            return Response::default();
        }
        self.lay_out_again()
    }

    fn switch_theme(&mut self) -> Response {
        self.theme = match self.theme {
            Theme::Dark => Theme::Light,
            Theme::Light => Theme::Dark,
        };
        self.is_text_size_or_theme_unsaved = true;
        Response::default()
    }

    fn lay_out_again(&mut self) -> Response {
        self.generation = self.generation.next();
        self.is_layout_running = false;
        self.is_text_size_newer_than_the_running_layout = false;
        let last_chapter = ChapterIndex(self.book.chapter_count().saturating_sub(1));
        if self.place.chapter > last_chapter {
            return self.start_layout(last_chapter, Landing::LastPage);
        }
        self.start_layout(
            self.place.chapter,
            Landing::PageHolding(self.place.characters_from_chapter_start),
        )
    }

    fn rest_on_the_shown_page(&mut self) {
        let Some(shown) = &self.shown else {
            return;
        };
        self.place = Place {
            chapter: shown.index,
            characters_from_chapter_start: shown
                .pages
                .get(shown.page)
                .map_or(CharacterCount(0), |page| page.start),
        };
        self.is_place_unsaved = true;
    }

    fn write_saved_state(&mut self, now: Time) {
        self.saved_book.place = self.place;
        self.saved_book.last_read = now.wall_clock;
        let mut written = self.saved_state.write_book(&self.saved_book);
        if self.is_text_size_or_theme_unsaved {
            written = written.and(self.saved_state.write_for_all_books(&ForAllBooks {
                text_size: self.text_size.0,
                theme: self.theme,
            }));
        }
        if let Err(error) = written {
            eprintln!("lege: the saved state was not written: {error}");
        }
        self.is_place_unsaved = false;
        self.is_text_size_or_theme_unsaved = false;
        self.write_due = None;
    }

    fn start_layout(&mut self, chapter: ChapterIndex, landing: Landing) -> Response {
        let Some(window_size) = self.window_size else {
            return Response::default();
        };
        if self.is_layout_running {
            return Response::default();
        }
        self.is_layout_running = true;
        Response {
            jobs: vec![Job {
                book: self.book.clone(),
                chapter,
                landing,
                generation: self.generation,
                settings: PageSettings {
                    window_width: window_size.width,
                    window_height: window_size.height,
                    text_size: self.text_size,
                    line_spacing: LINE_SPACING,
                    column_width_in_characters: COLUMN_WIDTH_IN_CHARACTERS,
                    vertical_margin_in_lines: VERTICAL_MARGIN_IN_LINES,
                },
            }],
            ..Response::default()
        }
    }

    fn take(&mut self, result: WorkResult) -> Response {
        if result.generation != self.generation {
            return Response::default();
        }
        self.is_layout_running = false;
        let page = match result.landing {
            Landing::FirstPage => 0,
            Landing::LastPage => result.pages.len().saturating_sub(1),
            Landing::PageHolding(characters) => page_holding(&result.pages, characters),
        };
        let is_place_kept = matches!(result.landing, Landing::PageHolding(_));
        self.shown = Some(ShownChapter {
            index: result.chapter,
            pages: result.pages,
            page,
        });
        if !is_place_kept {
            self.rest_on_the_shown_page();
        }
        if self.is_text_size_newer_than_the_running_layout {
            return self.lay_out_again();
        }
        Response::default()
    }
}

#[cfg(test)]
mod tests;
