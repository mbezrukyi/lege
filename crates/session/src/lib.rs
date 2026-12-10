mod command;
mod job;
mod saved_state;
mod typed_command;

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime};

use book::{Book, OpenFailure};
use content::{ChapterIndex, CharacterCount, PictureHref, Place};
use layout::{Page, PageSettings, Pixels};

use command::{Bound, Command, bound_in_normal_mode};
pub use job::{Job, WorkResult};
use job::{Landing, LayoutGeneration, PageCount};
use saved_state::{ForAllBooks, SavedBook, SavedState};
use serde::{Deserialize, Serialize};
use typed_command::{Meaning, TypedCommand};

const DEFAULT_TEXT_SIZE: Pixels = Pixels(18.0);
const SMALLEST_TEXT_SIZE: Pixels = Pixels(10.0);
const LARGEST_TEXT_SIZE: Pixels = Pixels(40.0);
const TEXT_SIZE_STEP: Pixels = Pixels(2.0);
const WAIT_BEFORE_THE_SAVED_STATE_IS_WRITTEN: Duration = Duration::from_secs(1);
const LINE_SPACING: f32 = 1.45;
const COLUMN_WIDTH_IN_CHARACTERS: usize = 66;
const VERTICAL_MARGIN_IN_LINES: f32 = 2.0;
const MOST_DIGITS_OF_A_COUNT: usize = 5;
const NAME_OF_THE_CONTROL_KEY: &str = "Ctrl-";
const TITLE_OF_A_BOOK_WITH_NO_TITLE: &str = "lege";
const TITLE_OF_THE_EMPTY_WINDOW: &str = "lege";
const WORDS_FOR_NO_SUCH_FILE: &str = "no such file";
const WORDS_FOR_A_FILE_THAT_IS_NOT_AN_EPUB: &str = "lege opens only EPUB books";
const WORDS_FOR_A_DAMAGED_BOOK: &str = "the book is damaged";
const WORDS_FOR_A_BOOK_LOCKED_BY_DRM: &str = "the book is locked by DRM";
const WORDS_FOR_A_FILE_THAT_CANNOT_BE_READ: &str = "the file cannot be read";
const HINTS_OF_THE_EMPTY_WINDOW: [KeyHint; 4] = [
    KeyHint {
        key: "o",
        what_the_key_does: "open a file",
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

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Start {
    LastBook,
    Path(PathBuf),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KeyHint {
    pub key: &'static str,
    pub what_the_key_does: &'static str,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CommandBox<'a> {
    Command {
        typed: &'a str,
        rest_of_the_name: &'a str,
    },
    Error {
        typed: Option<&'a str>,
        reason: &'a str,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Key {
    Character(char),
    Control(char),
    Enter,
    Tab,
    Backspace,
    Escape,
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
    pub hints_of_the_empty_window: Option<&'static [KeyHint]>,
    pub command_box: Option<CommandBox<'a>>,
    pub pending_key_and_count: Option<&'a str>,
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

struct OpenBook {
    book: Arc<Book>,
    title: String,
    shown: Option<ShownChapter>,
    place: Place,
    saved_book: SavedBook,
    is_place_unsaved: bool,
}

enum Opening {
    Book(Box<OpenBook>),
    Folder,
    Failure(&'static str),
}

struct ShownError {
    typed: Option<String>,
    reason: &'static str,
}

pub struct Session {
    open_book: Option<OpenBook>,
    error: Option<ShownError>,
    typed_command: Option<TypedCommand>,
    digits_of_the_count: String,
    pending_keys: Vec<Key>,
    pending_key_and_count: String,
    window_size: Option<WindowSize>,
    generation: LayoutGeneration,
    is_layout_running: bool,
    is_text_size_newer_than_the_running_layout: bool,
    text_size: Pixels,
    theme: Theme,
    saved_state: SavedState,
    is_text_size_or_theme_unsaved: bool,
    write_due: Option<Instant>,
}

impl OpenBook {
    fn open(path: &Path, saved_state: &SavedState) -> Opening {
        match std::fs::metadata(path) {
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                eprintln!("lege: no such file: {}", path.display());
                return Opening::Failure(WORDS_FOR_NO_SUCH_FILE);
            }
            Err(error) => {
                eprintln!("lege: {}: {error}", path.display());
                return Opening::Failure(WORDS_FOR_A_FILE_THAT_CANNOT_BE_READ);
            }
            Ok(metadata) if metadata.is_dir() => return Opening::Folder,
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
        let title = book
            .title()
            .unwrap_or_else(|| TITLE_OF_A_BOOK_WITH_NO_TITLE.to_string());
        let saved_book = saved_state.book(&real_path, book.fingerprint(), &title);
        Opening::Book(Box::new(OpenBook {
            title,
            book: Arc::new(book),
            shown: None,
            place: saved_book.place,
            saved_book,
            is_place_unsaved: false,
        }))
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
}

impl Session {
    pub fn start(start: Start, data_folder: &Path, now: Time) -> Session {
        let saved_state = SavedState::in_folder(data_folder);
        let path = match start {
            Start::Path(path) => Some(path),
            Start::LastBook => saved_state.last_book(),
        };
        let (open_book, error) = match path.map(|path| OpenBook::open(&path, &saved_state)) {
            Some(Opening::Book(open_book)) => (Some(*open_book), None),
            Some(Opening::Failure(reason)) => (
                None,
                Some(ShownError {
                    typed: None,
                    reason,
                }),
            ),
            Some(Opening::Folder) | None => (None, None),
        };
        let for_all_books = saved_state.for_all_books();
        let mut session = Session {
            open_book,
            error,
            typed_command: None,
            digits_of_the_count: String::new(),
            pending_keys: Vec::new(),
            pending_key_and_count: String::new(),
            window_size: None,
            generation: LayoutGeneration::default(),
            is_layout_running: false,
            is_text_size_newer_than_the_running_layout: false,
            text_size: Pixels(
                for_all_books
                    .text_size
                    .clamp(SMALLEST_TEXT_SIZE.0, LARGEST_TEXT_SIZE.0),
            ),
            theme: for_all_books.theme,
            saved_state,
            is_text_size_or_theme_unsaved: false,
            write_due: None,
        };
        session.write_saved_state(now);
        session
    }

    pub fn handle(&mut self, event: Event, now: Time) -> Response {
        let is_key = matches!(event, Event::Key(_));
        if is_key {
            self.error = None;
        }
        let mut response = match event {
            Event::Key(key) if self.typed_command.is_some() => self.press_in_command_mode(key),
            Event::Key(key) => self.press_in_normal_mode(key),
            Event::CloseRequested => Response {
                should_quit: true,
                ..Response::default()
            },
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
        let is_place_unsaved = self
            .open_book
            .as_ref()
            .is_some_and(|open_book| open_book.is_place_unsaved);
        let is_unsaved = is_place_unsaved || self.is_text_size_or_theme_unsaved;
        if is_unsaved && (is_key || self.write_due.is_none()) {
            self.write_due = Some(now.monotonic + WAIT_BEFORE_THE_SAVED_STATE_IS_WRITTEN);
        }
        response.wake_at = self.write_due;
        response
    }

    pub fn view(&self) -> View<'_> {
        let shown = self
            .open_book
            .as_ref()
            .and_then(|open_book| open_book.shown.as_ref());
        View {
            title: self
                .open_book
                .as_ref()
                .map_or(TITLE_OF_THE_EMPTY_WINDOW, |open_book| &open_book.title),
            page: shown.and_then(|shown| shown.pages.get(shown.page)),
            theme: self.theme,
            hints_of_the_empty_window: self
                .open_book
                .is_none()
                .then_some(&HINTS_OF_THE_EMPTY_WINDOW),
            command_box: self.command_box(),
            pending_key_and_count: Some(self.pending_key_and_count.as_str())
                .filter(|shown| !shown.is_empty()),
        }
    }

    fn command_box(&self) -> Option<CommandBox<'_>> {
        if let Some(typed_command) = &self.typed_command {
            return Some(CommandBox::Command {
                typed: typed_command.text(),
                rest_of_the_name: typed_command.rest_of_the_name(),
            });
        }
        self.error.as_ref().map(|error| CommandBox::Error {
            typed: error.typed.as_deref(),
            reason: error.reason,
        })
    }

    fn press_in_normal_mode(&mut self, key: Key) -> Response {
        if key == Key::Escape {
            self.drop_the_pending_key_and_the_count();
            return Response::default();
        }
        if let Key::Character(digit) = key
            && self.pending_keys.is_empty()
            && digit.is_ascii_digit()
            && (digit != '0' || !self.digits_of_the_count.is_empty())
        {
            if self.digits_of_the_count.len() < MOST_DIGITS_OF_A_COUNT {
                self.digits_of_the_count.push(digit);
                self.pending_key_and_count.push(digit);
            }
            return Response::default();
        }
        self.pending_keys.push(key);
        match bound_in_normal_mode(&self.pending_keys) {
            Bound::MoreKeysToCome => {
                match key {
                    Key::Character(character) => self.pending_key_and_count.push(character),
                    Key::Control(character) => {
                        self.pending_key_and_count.push_str(NAME_OF_THE_CONTROL_KEY);
                        self.pending_key_and_count.push(character);
                    }
                    Key::Enter | Key::Tab | Key::Backspace | Key::Escape => {}
                }
                Response::default()
            }
            Bound::Nothing => {
                self.drop_the_pending_key_and_the_count();
                Response::default()
            }
            Bound::Command(command) => {
                let count = self.digits_of_the_count.parse().ok();
                self.drop_the_pending_key_and_the_count();
                self.run(command, count)
            }
        }
    }

    fn drop_the_pending_key_and_the_count(&mut self) {
        self.pending_keys.clear();
        self.digits_of_the_count.clear();
        self.pending_key_and_count.clear();
    }

    fn press_in_command_mode(&mut self, key: Key) -> Response {
        let Some(mut typed_command) = self.typed_command.take() else {
            return Response::default();
        };
        match key {
            Key::Escape => {}
            Key::Backspace if typed_command.has_only_its_sign() => {}
            Key::Enter => match typed_command.meaning() {
                Meaning::Nothing => {}
                Meaning::Command(command) => return self.run(command, None),
                Meaning::Mistake(reason) => {
                    self.error = Some(ShownError {
                        typed: Some(typed_command.into_text()),
                        reason,
                    });
                }
            },
            Key::Character(_) | Key::Tab | Key::Backspace | Key::Control(_) => {
                match key {
                    Key::Character(character) => typed_command.type_character(character),
                    Key::Tab => typed_command.walk_to_the_next_match(),
                    Key::Backspace => typed_command.delete_last_character(),
                    Key::Control(_) | Key::Enter | Key::Escape => {}
                }
                self.typed_command = Some(typed_command);
            }
        }
        Response::default()
    }

    fn run(&mut self, command: Command, count: Option<usize>) -> Response {
        let pages = PageCount(count.unwrap_or(1));
        match command {
            Command::NextPage => self.turn_forward(pages),
            Command::PreviousPage => self.turn_back(pages),
            Command::Start => self.go_to(ChapterIndex(0), Landing::FIRST_PAGE),
            Command::End => {
                let last_chapter = self.open_book.as_ref().map(|open_book| {
                    ChapterIndex(open_book.book.chapter_count().saturating_sub(1))
                });
                match last_chapter {
                    Some(last_chapter) => self.go_to(last_chapter, Landing::LAST_PAGE),
                    None => Response::default(),
                }
            }
            Command::Larger => self.change_text_size(self.text_size + TEXT_SIZE_STEP),
            Command::Smaller => self.change_text_size(self.text_size - TEXT_SIZE_STEP),
            Command::SwitchTheme => self.switch_theme(),
            Command::OpenCommandBox => {
                self.typed_command = Some(TypedCommand::new());
                Response::default()
            }
            Command::Quit => Response {
                should_quit: true,
                ..Response::default()
            },
        }
    }

    fn go_to(&mut self, chapter: ChapterIndex, landing: Landing) -> Response {
        let Some(open_book) = &mut self.open_book else {
            return Response::default();
        };
        if !self.is_layout_running
            && let Some(shown) = &mut open_book.shown
            && shown.index == chapter
        {
            shown.page = landing.page_among(&shown.pages);
            open_book.rest_on_the_shown_page();
            return Response::default();
        }
        self.generation = self.generation.next();
        self.is_layout_running = false;
        self.is_text_size_newer_than_the_running_layout = false;
        self.start_layout(chapter, landing)
    }

    pub fn pictures(&self) -> Option<Pictures> {
        self.open_book.as_ref().map(|open_book| Pictures {
            book: open_book.book.clone(),
        })
    }

    fn turn_forward(&mut self, PageCount(pages): PageCount) -> Response {
        let Some(open_book) = &mut self.open_book else {
            return Response::default();
        };
        let Some(shown) = &mut open_book.shown else {
            return Response::default();
        };
        let last_page = shown.pages.len().saturating_sub(1);
        let pages_left_in_the_chapter = last_page.saturating_sub(shown.page);
        if pages <= pages_left_in_the_chapter {
            shown.page += pages;
            open_book.rest_on_the_shown_page();
            return Response::default();
        }
        let next = ChapterIndex(shown.index.0 + 1);
        if next.0 < open_book.book.chapter_count() {
            let pages_into_the_next_chapter = PageCount(pages - pages_left_in_the_chapter - 1);
            return self.start_layout(
                next,
                Landing::PagesAfterTheFirst(pages_into_the_next_chapter),
            );
        }
        if shown.page != last_page {
            shown.page = last_page;
            open_book.rest_on_the_shown_page();
        }
        Response::default()
    }

    fn turn_back(&mut self, PageCount(pages): PageCount) -> Response {
        let Some(open_book) = &mut self.open_book else {
            return Response::default();
        };
        let Some(shown) = &mut open_book.shown else {
            return Response::default();
        };
        if pages <= shown.page {
            shown.page -= pages;
            open_book.rest_on_the_shown_page();
            return Response::default();
        }
        if let Some(previous) = shown.index.0.checked_sub(1) {
            let pages_into_the_previous_chapter = PageCount(pages - shown.page - 1);
            return self.start_layout(
                ChapterIndex(previous),
                Landing::PagesBeforeTheLast(pages_into_the_previous_chapter),
            );
        }
        if shown.page != 0 {
            shown.page = 0;
            open_book.rest_on_the_shown_page();
        }
        Response::default()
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
        let Some(open_book) = &self.open_book else {
            return Response::default();
        };
        let place = open_book.place;
        let last_chapter = ChapterIndex(open_book.book.chapter_count().saturating_sub(1));
        if place.chapter > last_chapter {
            return self.start_layout(last_chapter, Landing::LAST_PAGE);
        }
        self.start_layout(
            place.chapter,
            Landing::PageHolding(place.characters_from_chapter_start),
        )
    }

    fn write_saved_state(&mut self, now: Time) {
        let mut written = Ok(());
        if let Some(open_book) = &mut self.open_book {
            open_book.saved_book.place = open_book.place;
            open_book.saved_book.last_read = now.wall_clock;
            open_book.is_place_unsaved = false;
            written = self.saved_state.write_book(&open_book.saved_book);
        }
        if self.is_text_size_or_theme_unsaved {
            written = written.and(self.saved_state.write_for_all_books(&ForAllBooks {
                text_size: self.text_size.0,
                theme: self.theme,
            }));
        }
        if let Err(error) = written {
            eprintln!("lege: the saved state was not written: {error}");
        }
        self.is_text_size_or_theme_unsaved = false;
        self.write_due = None;
    }

    fn start_layout(&mut self, chapter: ChapterIndex, landing: Landing) -> Response {
        let Some(window_size) = self.window_size else {
            return Response::default();
        };
        let Some(open_book) = &self.open_book else {
            return Response::default();
        };
        if self.is_layout_running {
            return Response::default();
        }
        self.is_layout_running = true;
        Response {
            jobs: vec![Job {
                book: open_book.book.clone(),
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
        let Some(open_book) = &mut self.open_book else {
            return Response::default();
        };
        self.is_layout_running = false;
        let chapter_count = open_book.book.chapter_count();
        if let Some((chapter, landing)) =
            result
                .landing
                .past_the_chapter(result.chapter, result.pages.len(), chapter_count)
        {
            return self.start_layout(chapter, landing);
        }
        let page = result.landing.page_among(&result.pages);
        let is_place_kept = matches!(result.landing, Landing::PageHolding(_));
        open_book.shown = Some(ShownChapter {
            index: result.chapter,
            pages: result.pages,
            page,
        });
        if !is_place_kept {
            open_book.rest_on_the_shown_page();
        }
        if self.is_text_size_newer_than_the_running_layout {
            return self.lay_out_again();
        }
        Response::default()
    }
}

#[cfg(test)]
mod tests;
