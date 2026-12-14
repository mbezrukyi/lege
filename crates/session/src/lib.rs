mod book_strip;
mod chapter_lengths;
mod command;
mod config;
mod file_picker;
mod job;
mod jump_list;
mod keys_box;
mod link_labels;
mod list_box;
mod mark;
mod narrowed_rows;
mod recent_books;
mod saved_state;
mod search;
mod shown_box;
mod shown_text;
mod typed_command;
mod visual_mode;

use std::borrow::Cow;
use std::ops::Range;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime};

use book::{Book, ContentsEntry, ContentsLevel, OpenFailure};
pub use content::WebAddress;
use content::{AnchorName, ChapterIndex, CharacterCount, LinkTarget, PictureHref, Place};
use laid_out_book::{
    Answer, Direction, LaidOutBook, PageCount, PageOfTheBook, SettingsOfTheLayout,
};
pub use laid_out_book::{
    ByHand, FontFamiliesOfThePage, MakerOfMeasurers, PieceOfWork, Signal, Threads,
    WorkOfLaidOutBooks, Workers,
};
use layout::{Page, PageSettings, Pixels, link_at, page_holding};

use book_strip::PiecesOfTheBook;
pub use book_strip::{BookStrip, MarkOnTheStrip, Piece, PieceIndex};
use chapter_lengths::{ChapterLengths, Percent};
use command::{
    Bound, Command, KEY_BEFORE_THE_MARK_TO_JUMP_TO, bound_in_normal_mode,
    listed_bindings_of_normal_mode,
};
use config::Mistake;
pub use config::{
    Colour, ColoursOfATheme, FontFamiliesOfTheSystem, FontFamily, Settings, default_config_file,
};
use file_picker::{FilePicker, folder_to_start_in};
pub use file_picker::{FilePickerBox, FileRow, KindOfFile};
use job::{
    ChapterCount, DragNumber, Finished, LaidOutChapter, Landing, LayoutGeneration, LayoutSettings,
    StopOfSearch, Work,
};
pub use job::{Job, WorkResult};
use jump_list::{JumpList, StepCount};
use keys_box::ListedKeys;
pub use keys_box::{KeysBox, KeysBoxRow, KeysOfABinding};
pub use link_labels::LinkLabel;
use link_labels::{AfterALetter, LinkLabels, LinkNumber};
use list_box::{BoundInBoxMode, BoxAction, KindOfBox, ListBox, RowCounts, bound_in_box_mode};
use narrowed_rows::NarrowedRows;
pub use narrowed_rows::Narrowing;
use recent_books::RecentBooks;
pub use recent_books::{RecentBookRow, RecentBooksBox, StateMark};
use saved_state::{ForAllBooks, SavedBook, SavedState};
pub use search::Match;
use search::{SearchNumber, SearchedText};
use serde::{Deserialize, Serialize};
pub use shown_box::{ContentsRow, PositionBox, ShownBox, TableOfContents};
use shown_box::{MarksOnTheStrip, entry_holding};
use typed_command::{Meaning, Sign, TypedCommand};
pub use visual_mode::PressCount;
use visual_mode::{PressOfTheMouse, VisualMode, listed_bindings_of_visual_mode};

const DEFAULT_TEXT_SIZE: Pixels = Pixels(18.0);
const SMALLEST_TEXT_SIZE: Pixels = Pixels(10.0);
const LARGEST_TEXT_SIZE: Pixels = Pixels(40.0);
const TEXT_SIZE_STEP: Pixels = Pixels(2.0);
const WAIT_BEFORE_THE_SAVED_STATE_IS_WRITTEN: Duration = Duration::from_secs(1);
const SMALLEST_STEP_OF_THE_TIME_LAST_READ: Duration = Duration::from_secs(1);
const MOST_DIGITS_OF_A_COUNT: usize = 5;
const NAME_OF_THE_CONTROL_KEY: &str = "Ctrl-";
const TITLE_OF_THE_EMPTY_WINDOW: &str = "lege";
const WORDS_FOR_NO_SUCH_FILE: &str = "no such file";
const WORDS_FOR_A_FILE_THAT_IS_NOT_AN_EPUB: &str = "lege opens only EPUB books";
const WORDS_FOR_A_DAMAGED_BOOK: &str = "the book is damaged";
const WORDS_FOR_A_BOOK_LOCKED_BY_DRM: &str = "the book is locked by DRM";
const WORDS_FOR_A_FILE_THAT_CANNOT_BE_READ: &str = "the file cannot be read";
const WORDS_FOR_AN_EMPTY_BOOK: &str = "the book is empty";
const WORDS_FOR_NO_RECENT_BOOKS: &str = "there are no recent books";
const WORDS_FOR_REMOVING_THE_OPEN_BOOK: &str = "the open book stays in recent books";
const VARIABLE_OF_THE_HOME_FOLDER: &str = "HOME";
const START_OF_A_PATH_IN_THE_HOME_FOLDER: &str = "~/";
const ROW_OF_THE_BOOK_AFTER_THE_LAST_BOOK: usize = 1;
const WORDS_FOR_A_MARK_THAT_IS_NOT_SET: &str = "mark not set";
const WORDS_FOR_A_BOOK_WITH_NO_TABLE_OF_CONTENTS: &str = "this book has no table of contents";
const WORDS_FOR_A_SEARCH_WITH_NO_MATCH: &str = "not found";
const WORDS_FOR_A_LINK_WITH_NO_TARGET: &str = "the link's target is not in the book";
const WORDS_FOR_A_SEARCH_CONTINUED_FROM_THE_START: &str = "search continued from the start";
const WORDS_FOR_A_SEARCH_CONTINUED_FROM_THE_END: &str = "search continued from the end";
const SHARE_OF_THE_WINDOW_HEIGHT_FOR_THE_ROWS_OF_A_BOX: f32 = 0.6;
const HEIGHT_OF_A_ROW_OF_A_BOX: Pixels = Pixels(28.0);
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

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Folders {
    pub data: PathBuf,
    pub config: PathBuf,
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
    Message {
        words: &'a str,
    },
    Search {
        typed: &'a str,
        number_of_the_current_match: usize,
        match_count: usize,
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

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PointInTheWindow {
    pub left: Pixels,
    pub top: Pixels,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WheelDirection {
    TowardsTheUser,
    AwayFromTheUser,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeyHeldWithTheWheel {
    None,
    Control,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NotchCount(pub usize);

pub enum Event {
    Key(Key),
    WheelTurned {
        direction: WheelDirection,
        notches: NotchCount,
        held_key: KeyHeldWithTheWheel,
    },
    MousePressed {
        point: PointInTheWindow,
        press_count: PressCount,
    },
    MouseMovedWhilePressed(PointInTheWindow),
    MouseReleased(PointInTheWindow),
    Resized(WindowSize),
    WorkFinished(WorkResult),
    LaidOutBookHasSomethingNew,
    Wake,
    CloseRequested,
}

#[derive(Default)]
pub struct Response {
    pub should_quit: bool,
    pub should_toggle_fullscreen: bool,
    pub jobs: Vec<Job>,
    pub wake_at: Option<Instant>,
    pub web_address_to_open: Option<WebAddress>,
    pub text_to_copy: Option<String>,
}

pub struct View<'a> {
    pub title: &'a str,
    pub page: Option<&'a Page>,
    pub matches_on_the_page: &'a [Match],
    pub current_match: Option<&'a Match>,
    pub link_labels: Option<&'a [LinkLabel]>,
    pub cursor: Option<Range<CharacterCount>>,
    pub selection: Option<Range<CharacterCount>>,
    pub theme: Theme,
    pub settings: &'a Settings,
    pub hints_of_the_empty_window: Option<&'static [KeyHint]>,
    pub command_box: Option<CommandBox<'a>>,
    pub shown_box: Option<ShownBox<'a>>,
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

    pub fn are_of_the_same_book_as(&self, other: &Pictures) -> bool {
        Arc::ptr_eq(&self.book, &other.book)
    }
}

#[derive(Default)]
struct BehindTheOpenBook {
    book: Option<OpenBook>,
    recent_books: Option<RecentBooks>,
    file_picker: Option<FilePicker>,
    typed_text_that_opened_the_book: Option<String>,
    is_the_open_book_the_last_book_at_the_start: bool,
}

struct ShownChapter {
    index: ChapterIndex,
    pages: Arc<[Page]>,
    page: usize,
}

struct OpenBook {
    book: Arc<Book>,
    laid_out_book: LaidOutBook,
    title: String,
    contents: Vec<ContentsEntry>,
    pieces: PiecesOfTheBook,
    shown: Option<ShownChapter>,
    place: Place,
    jump_list: JumpList,
    search: Option<Search>,
    measured: Option<MeasuredBook>,
    saved_book: SavedBook,
    saved_book_before_it_opened: Option<SavedBook>,
    newest_time_another_book_was_read: Option<SystemTime>,
    is_place_or_a_mark_unsaved: bool,
}

struct Search {
    typed: String,
    text: SearchedText,
    number: SearchNumber,
    matches: Vec<Match>,
    current: Option<usize>,
    are_matches_marked: bool,
    started_from: Place,
    is_first_match_awaited: bool,
    next_chapter: ChapterIndex,
    chapters_left: usize,
}

struct ShownPage {
    chapter: ChapterIndex,
    characters: Range<CharacterCount>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Question {
    PageHolding(Place),
    PageSomePagesAway {
        from: Place,
        pages: PageCount,
        direction: Direction,
    },
}

struct MeasuredBook {
    settings: LayoutSettings,
    chapter_lengths: ChapterLengths,
}

enum Opening {
    Book(Box<OpenBook>),
    Folder(PathBuf),
    Failure(&'static str),
}

struct ShownError {
    typed: Option<String>,
    reason: Cow<'static, str>,
}

pub struct Session {
    now: Time,
    open_book: Option<OpenBook>,
    behind_the_open_book_until_it_has_a_page: Option<BehindTheOpenBook>,
    recent_books: Option<RecentBooks>,
    file_picker: Option<FilePicker>,
    is_started_on_recent_books: bool,
    error: Option<ShownError>,
    message: Option<&'static str>,
    typed_command: Option<TypedCommand>,
    contents_box: Option<ListBox>,
    keys_box: Option<ListedKeys>,
    link_labels: Option<LinkLabels>,
    visual_mode: Option<VisualMode>,
    press_of_the_mouse: Option<PressOfTheMouse>,
    latest_drag: DragNumber,
    latest_drag_shown: Option<DragNumber>,
    latest_link: LinkNumber,
    link_whose_anchor_is_awaited: Option<LinkNumber>,
    is_position_box_shown: bool,
    is_match_count_shown: bool,
    latest_search: SearchNumber,
    digits_of_the_count: String,
    pending_keys: Vec<Key>,
    pending_key_and_count: String,
    window_size: Option<WindowSize>,
    work_of_laid_out_books: WorkOfLaidOutBooks,
    awaited_question: Option<Question>,
    generation: LayoutGeneration,
    is_layout_running: bool,
    is_text_size_newer_than_the_running_layout: bool,
    is_measuring_running: bool,
    percent_waiting_for_the_chapter_lengths: Option<Percent>,
    text_size: Pixels,
    theme: Theme,
    settings: Settings,
    config_folder: PathBuf,
    font_families: FontFamiliesOfTheSystem,
    saved_state: SavedState,
    is_text_size_or_theme_unsaved: bool,
    write_due: Option<Instant>,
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
        let (saved_book, saved_book_before_it_opened) = match moved_book_whose_place_it_takes {
            Some(moved_book) => (
                saved_state.book_taking_the_place_of(
                    moved_book.clone(),
                    &real_path,
                    book.fingerprint(),
                    &title,
                ),
                Some(moved_book),
            ),
            None => {
                let saved_book = saved_state.book(&real_path, book.fingerprint(), &title);
                let saved_book_before_it_opened =
                    saved_state.holds(&saved_book).then(|| saved_book.clone());
                (saved_book, saved_book_before_it_opened)
            }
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
            measured: None,
            newest_time_another_book_was_read: None,
            saved_book,
            saved_book_before_it_opened,
            is_place_or_a_mark_unsaved: false,
        }))
    }

    fn chapter_lengths(&self) -> Option<&ChapterLengths> {
        self.measured
            .as_ref()
            .map(|measured| &measured.chapter_lengths)
    }

    fn shown_page(&self) -> Option<ShownPage> {
        let shown = self.shown.as_ref()?;
        let page = shown.pages.get(shown.page)?;
        let end = shown
            .pages
            .get(shown.page + 1)
            .map_or(CharacterCount(usize::MAX), |next_page| next_page.start);
        Some(ShownPage {
            chapter: shown.index,
            characters: page.start..end,
        })
    }

    fn marked_matches(&self) -> (&[Match], Option<&Match>) {
        let Some(search) = self
            .search
            .as_ref()
            .filter(|search| search.are_matches_marked)
        else {
            return (&[], None);
        };
        let Some(page) = self.shown_page() else {
            return (&[], None);
        };
        let first = search.matches.partition_point(|found| {
            (found.chapter, found.characters.end) <= (page.chapter, page.characters.start)
        });
        let after_the_last = search.matches.partition_point(|found| {
            (found.chapter, found.characters.start) < (page.chapter, page.characters.end)
        });
        let current = search
            .current
            .filter(|current| (first..after_the_last).contains(current))
            .and_then(|current| search.matches.get(current));
        (&search.matches[first..after_the_last.max(first)], current)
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
        self.is_place_or_a_mark_unsaved = true;
    }
}

impl Session {
    pub fn start(
        start: Start,
        folders: &Folders,
        font_families: FontFamiliesOfTheSystem,
        work_of_laid_out_books: WorkOfLaidOutBooks,
        now: Time,
    ) -> Session {
        let saved_state = SavedState::in_folder(&folders.data);
        let read_config = config::read_in(&folders.config, &font_families);
        let for_all_books = saved_state.for_all_books();
        let mut session = Session {
            now,
            open_book: None,
            behind_the_open_book_until_it_has_a_page: None,
            recent_books: None,
            file_picker: None,
            is_started_on_recent_books: false,
            error: None,
            message: None,
            typed_command: None,
            contents_box: None,
            keys_box: None,
            link_labels: None,
            visual_mode: None,
            press_of_the_mouse: None,
            latest_drag: DragNumber::default(),
            latest_drag_shown: None,
            latest_link: LinkNumber::default(),
            link_whose_anchor_is_awaited: None,
            is_position_box_shown: false,
            is_match_count_shown: false,
            latest_search: SearchNumber::default(),
            digits_of_the_count: String::new(),
            pending_keys: Vec::new(),
            pending_key_and_count: String::new(),
            window_size: None,
            work_of_laid_out_books,
            awaited_question: None,
            generation: LayoutGeneration::default(),
            is_layout_running: false,
            is_text_size_newer_than_the_running_layout: false,
            is_measuring_running: false,
            percent_waiting_for_the_chapter_lengths: None,
            text_size: Pixels(
                for_all_books
                    .text_size
                    .clamp(SMALLEST_TEXT_SIZE.0, LARGEST_TEXT_SIZE.0),
            ),
            theme: for_all_books.theme,
            settings: read_config.settings,
            config_folder: folders.config.clone(),
            font_families,
            saved_state,
            is_text_size_or_theme_unsaved: false,
            write_due: None,
        };
        match start {
            Start::Path(path) => session.start_with(&path),
            Start::LastBook => session.start_with_the_last_book(),
        }
        if let Some(mistake) = read_config.first_mistake {
            session.show_mistake_of_the_config_file(&mistake);
        }
        session.read_the_open_book_after_every_other_book();
        session.write_saved_state(now);
        session
    }

    fn start_with(&mut self, path: &Path) {
        match OpenBook::open(path, &self.saved_state, None, &self.work_of_laid_out_books) {
            Opening::Book(open_book) => {
                self.open_book = Some(*open_book);
                self.behind_the_open_book_until_it_has_a_page = Some(BehindTheOpenBook::default());
            }
            Opening::Folder(folder) => {
                self.file_picker = Some(FilePicker::in_folder(
                    &folder,
                    self.rows_that_fit_in_a_box(),
                ));
            }
            Opening::Failure(reason) => self.show_error(reason),
        }
    }

    fn start_with_the_last_book(&mut self) {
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
                    self.behind_the_open_book_until_it_has_a_page = Some(BehindTheOpenBook {
                        is_the_open_book_the_last_book_at_the_start: true,
                        ..BehindTheOpenBook::default()
                    });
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

    fn read_the_open_book_after_every_other_book(&mut self) {
        if let Some(open_book) = &mut self.open_book {
            open_book.newest_time_another_book_was_read = self
                .saved_state
                .newest_time_another_book_was_read(&open_book.saved_book);
        }
    }

    fn show_error(&mut self, reason: impl Into<Cow<'static, str>>) {
        self.error = Some(ShownError {
            typed: None,
            reason: reason.into(),
        });
    }

    fn show_mistake_of_the_config_file(&mut self, mistake: &Mistake) {
        eprintln!("lege: {mistake}");
        if self.error.is_none() {
            self.show_error(mistake.to_string());
        }
    }

    fn reload_the_config_file(&mut self) -> Response {
        let read_config = config::read_in(&self.config_folder, &self.font_families);
        let does_a_page_stay_as_laid_out = read_config.settings.lay_out_a_page_as(&self.settings);
        self.settings = read_config.settings;
        if let Some(mistake) = read_config.first_mistake {
            self.show_mistake_of_the_config_file(&mistake);
        }
        if does_a_page_stay_as_laid_out {
            return Response::default();
        }
        if let Some(open_book) = &mut self.open_book {
            open_book.measured = None;
        }
        self.lay_out_again()
    }

    pub fn handle(&mut self, event: Event, now: Time) -> Response {
        self.now = now;
        let is_key = matches!(event, Event::Key(_));
        if is_key {
            self.error = None;
            self.message = None;
            self.is_position_box_shown = false;
            self.is_match_count_shown = false;
            self.link_whose_anchor_is_awaited = None;
        }
        let mut response = match event {
            Event::Key(key) if self.typed_command.is_some() => self.press_in_command_mode(key),
            Event::Key(key) if self.kind_of_the_open_box().is_some() => self.press_in_box_mode(key),
            Event::Key(key) if self.link_labels.is_some() => self.press_in_link_mode(key),
            Event::Key(key) if self.visual_mode.is_some() => self.press_in_visual_mode(key),
            Event::Key(key) => self.press_in_normal_mode(key),
            Event::MousePressed { point, press_count } => self.press_the_mouse(point, press_count),
            Event::MouseMovedWhilePressed(point) => self.move_the_pressed_mouse(point),
            Event::MouseReleased(point) => self.release_the_mouse(point),
            Event::WheelTurned {
                direction,
                notches,
                held_key,
            } => self.turn_the_wheel(direction, notches, held_key),
            Event::CloseRequested => Response {
                should_quit: true,
                ..Response::default()
            },
            Event::Resized(window_size) => self.resize(window_size),
            Event::WorkFinished(result) => self.take(result),
            Event::LaidOutBookHasSomethingNew => match self.awaited_question.take() {
                Some(question) => self.ask(question),
                None => Response::default(),
            },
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
        let is_book_unsaved = self
            .open_book
            .as_ref()
            .is_some_and(|open_book| open_book.is_place_or_a_mark_unsaved);
        let is_unsaved = is_book_unsaved || self.is_text_size_or_theme_unsaved;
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
        let (matches_on_the_page, current_match) = self
            .open_book
            .as_ref()
            .map_or((&[][..], None), OpenBook::marked_matches);
        View {
            matches_on_the_page,
            current_match,
            link_labels: self.link_labels.as_ref().map(LinkLabels::that_still_fit),
            cursor: self
                .visual_mode
                .as_ref()
                .zip(shown)
                .and_then(|(visual_mode, shown)| visual_mode.shown_cursor(shown.index)),
            selection: self
                .visual_mode
                .as_ref()
                .zip(shown)
                .and_then(|(visual_mode, shown)| visual_mode.selected_in(shown.index)),
            title: self
                .open_book
                .as_ref()
                .map_or(TITLE_OF_THE_EMPTY_WINDOW, |open_book| &open_book.title),
            page: shown
                .or(self
                    .behind_the_open_book_until_it_has_a_page
                    .as_ref()
                    .and_then(|behind| behind.book.as_ref())
                    .and_then(|book_behind| book_behind.shown.as_ref()))
                .and_then(|shown| shown.pages.get(shown.page)),
            theme: self.theme,
            settings: &self.settings,
            hints_of_the_empty_window: self
                .open_book
                .is_none()
                .then_some(&HINTS_OF_THE_EMPTY_WINDOW),
            command_box: self.command_box(),
            shown_box: self.shown_box(),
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
        if let Some(error) = &self.error {
            return Some(CommandBox::Error {
                typed: error.typed.as_deref(),
                reason: &error.reason,
            });
        }
        if let Some(words) = self.message {
            return Some(CommandBox::Message { words });
        }
        let search = self.open_book.as_ref()?.search.as_ref()?;
        let current = search.current.filter(|_| self.is_match_count_shown)?;
        Some(CommandBox::Search {
            typed: &search.typed,
            number_of_the_current_match: current + 1,
            match_count: search.matches.len(),
        })
    }

    fn shown_box(&self) -> Option<ShownBox<'_>> {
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

    fn rows_that_fit_in_a_box(&self) -> usize {
        let height_for_the_rows = self.window_size.map_or(0.0, |window_size| {
            window_size.height.0 * SHARE_OF_THE_WINDOW_HEIGHT_FOR_THE_ROWS_OF_A_BOX
        });
        ((height_for_the_rows / HEIGHT_OF_A_ROW_OF_A_BOX.0) as usize).max(1)
    }

    fn rows_of_the_contents_box(&self) -> RowCounts {
        RowCounts {
            in_the_list: self
                .open_book
                .as_ref()
                .map_or(0, |open_book| open_book.contents.len()),
            that_fit_in_the_box: self.rows_that_fit_in_a_box(),
        }
    }

    fn open_the_contents_box(&mut self) {
        let Some(open_book) = &self.open_book else {
            return;
        };
        if open_book.contents.is_empty() {
            self.message = Some(WORDS_FOR_A_BOOK_WITH_NO_TABLE_OF_CONTENTS);
            return;
        }
        let entry_of_the_place =
            entry_holding(&open_book.contents, open_book.place.chapter).unwrap_or(0);
        self.contents_box = Some(ListBox::open_on(
            entry_of_the_place,
            self.rows_of_the_contents_box(),
        ));
    }

    fn open_the_keys_box(&mut self) {
        let rows_that_fit = self.rows_that_fit_in_a_box();
        self.keys_box = Some(if self.visual_mode.is_some() {
            ListedKeys::of(listed_bindings_of_visual_mode(), rows_that_fit)
        } else {
            ListedKeys::of(listed_bindings_of_normal_mode(), rows_that_fit)
        });
    }

    fn kind_of_the_open_box(&self) -> Option<KindOfBox> {
        if self.keys_box.is_some() {
            Some(KindOfBox::Keys)
        } else if self.file_picker.is_some() {
            Some(KindOfBox::FilePicker)
        } else if self.recent_books.is_some() {
            Some(KindOfBox::RecentBooks)
        } else if self.contents_box.is_some() {
            Some(KindOfBox::TableOfContents)
        } else {
            None
        }
    }

    fn narrowed_rows_of_the_open_box(&mut self) -> Option<&mut NarrowedRows> {
        match (
            &mut self.keys_box,
            &mut self.file_picker,
            &mut self.recent_books,
        ) {
            (Some(keys_box), _, _) => Some(&mut keys_box.narrowed),
            (None, Some(file_picker), _) => Some(&mut file_picker.rows),
            (None, None, Some(recent_books)) => Some(&mut recent_books.rows),
            (None, None, None) => None,
        }
    }

    fn is_nothing_behind_recent_books(&self) -> bool {
        self.is_started_on_recent_books && self.open_book.is_none()
    }

    fn close_the_open_box(&mut self, kind: KindOfBox) {
        match kind {
            KindOfBox::FilePicker => self.file_picker = None,
            KindOfBox::RecentBooks if self.is_nothing_behind_recent_books() => {}
            KindOfBox::RecentBooks => self.recent_books = None,
            KindOfBox::TableOfContents => self.contents_box = None,
            KindOfBox::Keys => self.keys_box = None,
        }
    }

    fn press_in_box_mode(&mut self, key: Key) -> Response {
        let Some(kind) = self.kind_of_the_open_box() else {
            return Response::default();
        };
        let rows_that_fit = self.rows_that_fit_in_a_box();
        if let Some(rows) = self
            .narrowed_rows_of_the_open_box()
            .filter(|rows| rows.is_narrowing_being_typed())
        {
            rows.press_while_narrowing(key, rows_that_fit);
            if let Some(keys_box) = &mut self.keys_box {
                keys_box.show_from_the_top();
            }
            return Response::default();
        }
        if key == Key::Escape {
            self.close_the_open_box(kind);
            self.drop_the_pending_key_and_the_count();
            return Response::default();
        }
        if self.takes_as_a_digit_of_the_count(key) {
            return Response::default();
        }
        self.add_to_the_pending_keys(key);
        let count = self.digits_of_the_count.parse().ok();
        match bound_in_box_mode(&self.pending_keys, kind) {
            BoundInBoxMode::MoreKeysToCome => Response::default(),
            BoundInBoxMode::Nothing => {
                self.drop_the_pending_key_and_the_count();
                Response::default()
            }
            BoundInBoxMode::Action(action) => {
                self.drop_the_pending_key_and_the_count();
                match kind {
                    KindOfBox::TableOfContents => self.act_in_the_contents_box(action, count),
                    KindOfBox::RecentBooks => self.act_in_recent_books(action, count),
                    KindOfBox::FilePicker => self.act_in_the_file_picker(action, count),
                    KindOfBox::Keys => {
                        self.act_in_the_keys_box(action, count);
                        Response::default()
                    }
                }
            }
        }
    }

    fn open_recent_books(&mut self) {
        self.write_saved_state(self.now);
        let books = self.saved_state.books_most_recent_first();
        if books.is_empty() {
            self.message = Some(WORDS_FOR_NO_RECENT_BOOKS);
            return;
        }
        self.recent_books = Some(RecentBooks::of(books, 0, self.rows_that_fit_in_a_box()));
    }

    fn open_the_file_picker(&mut self) {
        let path_of_the_open_book = self
            .open_book
            .as_ref()
            .map(|open_book| open_book.saved_book.path.as_path());
        self.file_picker = Some(FilePicker::in_folder(
            &folder_to_start_in(path_of_the_open_book),
            self.rows_that_fit_in_a_box(),
        ));
    }

    fn act_in_the_keys_box(&mut self, action: BoxAction, count: Option<usize>) {
        let rows_that_fit = self.rows_that_fit_in_a_box();
        let Some(keys_box) = &mut self.keys_box else {
            return;
        };
        match action {
            BoxAction::Move(motion) => keys_box.scroll_by(motion, count, rows_that_fit),
            BoxAction::Narrow => {
                keys_box.narrowed.start_narrowing(rows_that_fit);
                keys_box.show_from_the_top();
            }
            BoxAction::ChooseTheSelectedRow
            | BoxAction::RemoveTheSelectedRow
            | BoxAction::GoUpAFolder
            | BoxAction::Quit => {}
        }
    }

    fn act_in_recent_books(&mut self, action: BoxAction, count: Option<usize>) -> Response {
        let rows_that_fit = self.rows_that_fit_in_a_box();
        let is_nothing_behind = self.is_nothing_behind_recent_books();
        let Some(recent_books) = &mut self.recent_books else {
            return Response::default();
        };
        match action {
            BoxAction::Move(motion) => recent_books.rows.move_by(motion, count, rows_that_fit),
            BoxAction::Narrow => recent_books.rows.start_narrowing(rows_that_fit),
            BoxAction::GoUpAFolder => {}
            BoxAction::Quit => {
                return Response {
                    should_quit: is_nothing_behind,
                    ..Response::default()
                };
            }
            BoxAction::RemoveTheSelectedRow => {
                let Some(selected) = recent_books.selected() else {
                    return Response::default();
                };
                let is_the_open_book = self
                    .open_book
                    .as_ref()
                    .is_some_and(|open_book| open_book.saved_book.path == selected.path);
                if is_the_open_book {
                    self.show_error(WORDS_FOR_REMOVING_THE_OPEN_BOOK);
                    return Response::default();
                }
                if let Err(error) = self.saved_state.remove_book(selected) {
                    eprintln!("lege: a book was not removed from the saved state: {error}");
                }
                recent_books.remove_the_selected(rows_that_fit);
                if recent_books.is_empty() {
                    self.recent_books = None;
                }
            }
            BoxAction::ChooseTheSelectedRow => {
                let Some(selected) = recent_books.selected().cloned() else {
                    return Response::default();
                };
                let is_the_open_book = self
                    .open_book
                    .as_ref()
                    .is_some_and(|open_book| open_book.saved_book.path == selected.path);
                if is_the_open_book {
                    self.recent_books = None;
                } else if selected.is_moved() {
                    self.file_picker =
                        Some(FilePicker::for_the_moved_book(selected, rows_that_fit));
                } else {
                    return self.open_from_a_box(&selected.path, None);
                }
            }
        }
        Response::default()
    }

    fn act_in_the_file_picker(&mut self, action: BoxAction, count: Option<usize>) -> Response {
        let rows_that_fit = self.rows_that_fit_in_a_box();
        let Some(file_picker) = &mut self.file_picker else {
            return Response::default();
        };
        match action {
            BoxAction::Move(motion) => file_picker.rows.move_by(motion, count, rows_that_fit),
            BoxAction::Narrow => file_picker.rows.start_narrowing(rows_that_fit),
            BoxAction::GoUpAFolder => file_picker.go_up_a_folder(rows_that_fit),
            BoxAction::RemoveTheSelectedRow | BoxAction::Quit => {}
            BoxAction::ChooseTheSelectedRow => {
                let Some(chosen) = file_picker.selected() else {
                    return Response::default();
                };
                match chosen.kind {
                    KindOfFile::Folder => file_picker.go_into(&chosen.path, rows_that_fit),
                    KindOfFile::Book => {
                        let moved_book = file_picker.moved_book_to_point_to.clone();
                        return self.open_from_a_box(&chosen.path, moved_book);
                    }
                }
            }
        }
        Response::default()
    }

    fn open_from_a_box(
        &mut self,
        path: &Path,
        moved_book_whose_place_it_takes: Option<SavedBook>,
    ) -> Response {
        match OpenBook::open(
            path,
            &self.saved_state,
            moved_book_whose_place_it_takes,
            &self.work_of_laid_out_books,
        ) {
            Opening::Book(open_book) => self.show_in_place_of_the_open_book(*open_book, None),
            Opening::Folder(_) => {
                self.show_error(WORDS_FOR_A_FILE_THAT_IS_NOT_AN_EPUB);
                Response::default()
            }
            Opening::Failure(reason) => {
                self.show_error(reason);
                Response::default()
            }
        }
    }

    fn open_the_typed_path(
        &mut self,
        typed_path: &str,
        typed_text: &str,
    ) -> Result<Response, &'static str> {
        let path = match typed_path.strip_prefix(START_OF_A_PATH_IN_THE_HOME_FOLDER) {
            Some(inside_the_home_folder) => std::env::var_os(VARIABLE_OF_THE_HOME_FOLDER)
                .map_or(PathBuf::from(typed_path), |home_folder| {
                    PathBuf::from(home_folder).join(inside_the_home_folder)
                }),
            None => PathBuf::from(typed_path),
        };
        match OpenBook::open(&path, &self.saved_state, None, &self.work_of_laid_out_books) {
            Opening::Book(open_book) => {
                Ok(self.show_in_place_of_the_open_book(*open_book, Some(typed_text.to_string())))
            }
            Opening::Folder(folder) => {
                self.file_picker = Some(FilePicker::in_folder(
                    &folder,
                    self.rows_that_fit_in_a_box(),
                ));
                Ok(Response::default())
            }
            Opening::Failure(reason) => Err(reason),
        }
    }

    fn show_in_place_of_the_open_book(
        &mut self,
        new_book: OpenBook,
        typed_text_that_opened_the_book: Option<String>,
    ) -> Response {
        self.write_saved_state(self.now);
        let book_before = self.open_book.take();
        let behind_the_book_before = self.behind_the_open_book_until_it_has_a_page.take();
        let recent_books = self.recent_books.take();
        let file_picker = self.file_picker.take();
        self.behind_the_open_book_until_it_has_a_page = Some(match behind_the_book_before {
            Some(behind_the_book_before) => BehindTheOpenBook {
                recent_books: recent_books.or(behind_the_book_before.recent_books),
                file_picker: file_picker.or(behind_the_book_before.file_picker),
                typed_text_that_opened_the_book,
                is_the_open_book_the_last_book_at_the_start: false,
                ..behind_the_book_before
            },
            None => BehindTheOpenBook {
                book: book_before,
                recent_books,
                file_picker,
                typed_text_that_opened_the_book,
                is_the_open_book_the_last_book_at_the_start: false,
            },
        });
        self.open_book = Some(new_book);
        self.read_the_open_book_after_every_other_book();
        self.contents_box = None;
        self.keys_box = None;
        self.link_labels = None;
        self.visual_mode = None;
        self.press_of_the_mouse = None;
        self.link_whose_anchor_is_awaited = None;
        self.percent_waiting_for_the_chapter_lengths = None;
        self.is_position_box_shown = false;
        self.is_measuring_running = false;
        self.write_saved_state(self.now);
        self.lay_out_again()
    }

    fn leave_the_empty_book(&mut self) -> Response {
        let Some(behind) = self.behind_the_open_book_until_it_has_a_page.take() else {
            return Response::default();
        };
        let Some(empty_book) = self.open_book.take() else {
            return Response::default();
        };
        eprintln!(
            "lege: {}: every chapter is empty",
            empty_book.saved_book.path.display()
        );
        let saved_state_as_before = match &empty_book.saved_book_before_it_opened {
            Some(saved_book) => self.saved_state.write_book(saved_book),
            None => self.saved_state.remove_book(&empty_book.saved_book),
        };
        if let Err(error) = saved_state_as_before {
            eprintln!("lege: the saved state still holds the empty book: {error}");
        }
        self.open_book = behind.book;
        self.recent_books = behind.recent_books;
        self.file_picker = behind.file_picker;
        self.error = Some(ShownError {
            typed: behind.typed_text_that_opened_the_book,
            reason: WORDS_FOR_AN_EMPTY_BOOK.into(),
        });
        if behind.is_the_open_book_the_last_book_at_the_start {
            self.start_on_recent_books();
        }
        self.read_the_open_book_after_every_other_book();
        self.is_measuring_running = false;
        self.lay_out_again()
    }

    fn act_in_the_contents_box(&mut self, action: BoxAction, count: Option<usize>) -> Response {
        let rows = self.rows_of_the_contents_box();
        let Some(list_box) = &mut self.contents_box else {
            return Response::default();
        };
        match action {
            BoxAction::Move(motion) => {
                list_box.move_by(motion, count, rows);
                Response::default()
            }
            BoxAction::ChooseTheSelectedRow => {
                let selected = list_box.selected();
                self.contents_box = None;
                let chapter = self
                    .open_book
                    .as_ref()
                    .and_then(|open_book| open_book.contents.get(selected))
                    .map(|entry| entry.chapter);
                match chapter {
                    Some(chapter) => self.jump_to(chapter, Landing::FIRST_PAGE),
                    None => Response::default(),
                }
            }
            BoxAction::RemoveTheSelectedRow
            | BoxAction::GoUpAFolder
            | BoxAction::Narrow
            | BoxAction::Quit => Response::default(),
        }
    }

    fn takes_as_a_digit_of_the_count(&mut self, key: Key) -> bool {
        let Key::Character(digit) = key else {
            return false;
        };
        let starts_or_continues_a_count =
            digit.is_ascii_digit() && (digit != '0' || !self.digits_of_the_count.is_empty());
        if !self.pending_keys.is_empty() || !starts_or_continues_a_count {
            return false;
        }
        if self.digits_of_the_count.len() < MOST_DIGITS_OF_A_COUNT {
            self.digits_of_the_count.push(digit);
            self.pending_key_and_count.push(digit);
        }
        true
    }

    fn add_to_the_pending_keys(&mut self, key: Key) {
        self.pending_keys.push(key);
        match key {
            Key::Character(character) => self.pending_key_and_count.push(character),
            Key::Control(character) => {
                self.pending_key_and_count.push_str(NAME_OF_THE_CONTROL_KEY);
                self.pending_key_and_count.push(character);
            }
            Key::Enter | Key::Tab | Key::Backspace | Key::Escape => {}
        }
    }

    fn press_in_link_mode(&mut self, key: Key) -> Response {
        let Some(mut link_labels) = self.link_labels.take() else {
            return Response::default();
        };
        let Key::Character(letter) = key else {
            return Response::default();
        };
        match link_labels.type_letter(letter) {
            AfterALetter::Follow(target) => self.follow(target),
            AfterALetter::MoreLettersToCome => {
                self.link_labels = Some(link_labels);
                Response::default()
            }
            AfterALetter::NoLabelFits => Response::default(),
        }
    }

    fn show_link_labels(&mut self) {
        let links_of_the_shown_page = self
            .open_book
            .as_ref()
            .and_then(|open_book| open_book.shown.as_ref())
            .and_then(|shown| shown.pages.get(shown.page))
            .map_or(&[][..], |page| &page.links);
        self.link_labels = LinkLabels::of(links_of_the_shown_page);
    }

    fn click(&mut self, point: PointInTheWindow) -> Response {
        let is_the_page_under_a_box =
            self.typed_command.is_some() || self.kind_of_the_open_box().is_some();
        if is_the_page_under_a_box {
            return Response::default();
        }
        if self.visual_mode.is_some() {
            self.click_in_visual_mode(point);
            return Response::default();
        }
        let target = self
            .open_book
            .as_ref()
            .and_then(|open_book| open_book.shown.as_ref())
            .and_then(|shown| shown.pages.get(shown.page))
            .and_then(|page| link_at(page, point.left, point.top))
            .map(|link| link.target.clone());
        let Some(target) = target else {
            return Response::default();
        };
        self.error = None;
        self.message = None;
        self.link_labels = None;
        self.drop_the_pending_key_and_the_count();
        self.follow(target)
    }

    fn follow(&mut self, target: LinkTarget) -> Response {
        self.link_whose_anchor_is_awaited = None;
        match target {
            LinkTarget::Web(web_address) => Response {
                web_address_to_open: Some(web_address),
                ..Response::default()
            },
            LinkTarget::InBook {
                chapter,
                anchor: None,
            } => self.jump_to(chapter, Landing::FIRST_PAGE),
            LinkTarget::InBook {
                chapter,
                anchor: Some(anchor),
            } => self.look_for_the_anchor(chapter, anchor),
            LinkTarget::Missing => {
                self.show_that_the_link_has_no_target();
                Response::default()
            }
        }
    }

    fn show_that_the_link_has_no_target(&mut self) {
        self.error = Some(ShownError {
            typed: None,
            reason: WORDS_FOR_A_LINK_WITH_NO_TARGET.into(),
        });
    }

    fn look_for_the_anchor(&mut self, chapter: ChapterIndex, anchor: AnchorName) -> Response {
        let Some(settings) = self.layout_settings() else {
            return Response::default();
        };
        let Some(open_book) = &self.open_book else {
            return Response::default();
        };
        self.latest_link = self.latest_link.next();
        self.link_whose_anchor_is_awaited = Some(self.latest_link);
        Response {
            jobs: vec![Job {
                book: open_book.book.clone(),
                settings,
                work: Work::FindAnchor {
                    number: self.latest_link,
                    chapter,
                    anchor,
                },
            }],
            ..Response::default()
        }
    }

    fn take_the_place_of_an_anchor(
        &mut self,
        number: LinkNumber,
        place: Option<Place>,
    ) -> Response {
        if self.link_whose_anchor_is_awaited != Some(number) {
            return Response::default();
        }
        self.link_whose_anchor_is_awaited = None;
        match place {
            Some(place) => self.jump_to_place(place),
            None => {
                self.show_that_the_link_has_no_target();
                Response::default()
            }
        }
    }

    fn press_in_normal_mode(&mut self, key: Key) -> Response {
        if key == Key::Escape {
            self.drop_the_pending_key_and_the_count();
        }
        if self.takes_as_a_digit_of_the_count(key) {
            return Response::default();
        }
        self.add_to_the_pending_keys(key);
        let count = self.digits_of_the_count.parse().ok();
        match bound_in_normal_mode(&self.pending_keys, count) {
            Bound::MoreKeysToCome => Response::default(),
            Bound::Nothing => {
                self.drop_the_pending_key_and_the_count();
                Response::default()
            }
            Bound::Command(command) => {
                let typed_keys = std::mem::take(&mut self.pending_key_and_count);
                self.drop_the_pending_key_and_the_count();
                self.run_or_show_the_mistake(command, count, typed_keys)
            }
        }
    }

    fn run_or_show_the_mistake(
        &mut self,
        command: Command,
        count: Option<usize>,
        typed: String,
    ) -> Response {
        match self.run(command, count, &typed) {
            Ok(response) => response,
            Err(reason) => {
                self.error = Some(ShownError {
                    typed: Some(typed),
                    reason: reason.into(),
                });
                Response::default()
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
                Meaning::Command(command) => {
                    return self.run_or_show_the_mistake(command, None, typed_command.into_text());
                }
                Meaning::Mistake(reason) => {
                    self.error = Some(ShownError {
                        typed: Some(typed_command.into_text()),
                        reason: reason.into(),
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

    fn run(
        &mut self,
        command: Command,
        count: Option<usize>,
        typed: &str,
    ) -> Result<Response, &'static str> {
        self.percent_waiting_for_the_chapter_lengths = None;
        let repeats = count.unwrap_or(1);
        Ok(match command {
            Command::NextPage => self.turn(Direction::Forward, PageCount(repeats)),
            Command::PreviousPage => self.turn(Direction::Back, PageCount(repeats)),
            Command::Start | Command::End if count.is_some() => Response::default(),
            Command::Start => self.jump_to(ChapterIndex(0), Landing::FIRST_PAGE),
            Command::End => match self.last_chapter() {
                Some(last_chapter) => self.jump_to(last_chapter, Landing::LAST_PAGE),
                None => Response::default(),
            },
            Command::NextChapter => {
                self.jump_to_another_chapter(Direction::Forward, ChapterCount(repeats))
            }
            Command::PreviousChapter => {
                self.jump_to_another_chapter(Direction::Back, ChapterCount(repeats))
            }
            Command::Percent(percent) => self.jump_to_percent(percent),
            Command::Back => self.go_through_the_jump_list(JumpList::go_back, StepCount(repeats)),
            Command::Forward => {
                self.go_through_the_jump_list(JumpList::go_forward, StepCount(repeats))
            }
            Command::Return => {
                let place_before_the_last_jump = self
                    .open_book
                    .as_ref()
                    .and_then(|open_book| open_book.jump_list.place_before_the_last_jump());
                match place_before_the_last_jump {
                    Some(place) => self.jump_to_place(place),
                    None => Response::default(),
                }
            }
            Command::SetMark(letter) => {
                if let Some(open_book) = &mut self.open_book {
                    open_book.saved_book.marks.insert(letter, open_book.place);
                    open_book.is_place_or_a_mark_unsaved = true;
                }
                Response::default()
            }
            Command::JumpToMark(letter) => {
                let Some(open_book) = &self.open_book else {
                    return Ok(Response::default());
                };
                let place = *open_book
                    .saved_book
                    .marks
                    .get(&letter)
                    .ok_or(WORDS_FOR_A_MARK_THAT_IS_NOT_SET)?;
                self.jump_to_place(place)
            }
            Command::DeleteMarks(letters) => {
                if let Some(open_book) = &mut self.open_book {
                    open_book
                        .saved_book
                        .marks
                        .retain(|letter, _| !letters.contains(*letter));
                    open_book.is_place_or_a_mark_unsaved = true;
                }
                Response::default()
            }
            Command::OpenContents => {
                self.open_the_contents_box();
                Response::default()
            }
            Command::OpenRecentBooks => {
                self.open_recent_books();
                Response::default()
            }
            Command::OpenFilePicker => {
                self.open_the_file_picker();
                Response::default()
            }
            Command::OpenKeysBox => {
                self.open_the_keys_box();
                Response::default()
            }
            Command::Clear => {
                if let Some(search) = self
                    .open_book
                    .as_mut()
                    .and_then(|open_book| open_book.search.as_mut())
                {
                    search.are_matches_marked = false;
                }
                Response::default()
            }
            Command::Open(typed_path) => self.open_the_typed_path(&typed_path, typed)?,
            Command::ShowLinkLabels => {
                self.show_link_labels();
                Response::default()
            }
            Command::ShowPosition => {
                self.is_position_box_shown = self.open_book.is_some();
                Response::default()
            }
            Command::Larger => self.change_text_size(self.text_size + TEXT_SIZE_STEP),
            Command::Smaller => self.change_text_size(self.text_size - TEXT_SIZE_STEP),
            Command::SwitchTheme => self.switch_theme(),
            Command::ToggleFullscreen => Response {
                should_toggle_fullscreen: true,
                ..Response::default()
            },
            Command::Reload => self.reload_the_config_file(),
            Command::Visual => {
                self.enter_visual_mode();
                Response::default()
            }
            Command::OpenCommandBox => {
                self.typed_command = Some(TypedCommand::new(Sign::Command));
                Response::default()
            }
            Command::OpenSearchBox => {
                self.typed_command = Some(TypedCommand::new(Sign::Search));
                Response::default()
            }
            Command::Search(text) => self.start_search(&text, typed),
            Command::NextMatch => self.move_to_a_match(Direction::Forward, repeats),
            Command::PreviousMatch => self.move_to_a_match(Direction::Back, repeats),
            Command::Quit => Response {
                should_quit: true,
                ..Response::default()
            },
        })
    }

    fn start_search(&mut self, text: &str, typed: &str) -> Response {
        let Some(text) = SearchedText::of(text) else {
            return Response::default();
        };
        let Some(settings) = self.layout_settings() else {
            return Response::default();
        };
        let Some(open_book) = &mut self.open_book else {
            return Response::default();
        };
        self.latest_search = self.latest_search.next();
        let chapter_count = open_book.book.chapter_count();
        let place = self
            .visual_mode
            .as_ref()
            .map_or(open_book.place, VisualMode::cursor);
        open_book.search = Some(Search {
            typed: typed.to_string(),
            text: text.clone(),
            number: self.latest_search,
            matches: Vec::new(),
            current: None,
            are_matches_marked: true,
            started_from: place,
            is_first_match_awaited: true,
            next_chapter: place.chapter,
            chapters_left: chapter_count,
        });
        Response {
            jobs: vec![Job {
                book: open_book.book.clone(),
                settings,
                work: Work::Search {
                    number: self.latest_search,
                    text,
                    first_chapter: place.chapter,
                    chapters_to_search: chapter_count,
                    stop: StopOfSearch::AfterTheChapterWithAMatchFrom(place),
                },
            }],
            ..Response::default()
        }
    }

    fn take_matches(
        &mut self,
        number: SearchNumber,
        matches: Vec<Match>,
        searched_chapters: usize,
    ) -> Response {
        let settings = self.layout_settings();
        let Some(open_book) = &mut self.open_book else {
            return Response::default();
        };
        let Some(search) = open_book
            .search
            .as_mut()
            .filter(|search| search.number == number)
        else {
            return Response::default();
        };
        let chapter_count = open_book.book.chapter_count();
        let current = search
            .current
            .and_then(|current| search.matches.get(current).cloned());
        search.matches.extend(matches);
        search.matches.sort_by_key(Match::place);
        search.current =
            current.and_then(|current| search.matches.iter().position(|found| *found == current));
        search.chapters_left = search.chapters_left.saturating_sub(searched_chapters);
        search.next_chapter =
            ChapterIndex((search.next_chapter.0 + searched_chapters) % chapter_count.max(1));
        let is_whole_book_searched = search.chapters_left == 0 || searched_chapters == 0;
        let job_for_the_rest = match settings {
            Some(settings) if !is_whole_book_searched => Some(Job {
                book: open_book.book.clone(),
                settings,
                work: Work::Search {
                    number,
                    text: search.text.clone(),
                    first_chapter: search.next_chapter,
                    chapters_to_search: search.chapters_left,
                    stop: StopOfSearch::AfterTheLastChapter,
                },
            }),
            _ => None,
        };
        let mut match_to_show = None;
        if search.is_first_match_awaited {
            let started_from = search.started_from;
            match_to_show = search
                .matches
                .iter()
                .position(|found| found.place() >= started_from)
                .or((is_whole_book_searched && !search.matches.is_empty()).then_some(0));
            if is_whole_book_searched && search.matches.is_empty() {
                search.is_first_match_awaited = false;
                self.error = Some(ShownError {
                    typed: Some(search.typed.clone()),
                    reason: WORDS_FOR_A_SEARCH_WITH_NO_MATCH.into(),
                });
            }
        }
        let mut response = match match_to_show {
            Some(index) => self.show_match(index),
            None => Response::default(),
        };
        response.jobs.extend(job_for_the_rest);
        response
    }

    fn show_match(&mut self, index: usize) -> Response {
        let Some(search) = self
            .open_book
            .as_mut()
            .and_then(|open_book| open_book.search.as_mut())
        else {
            return Response::default();
        };
        let Some(place) = search.matches.get(index).map(Match::place) else {
            return Response::default();
        };
        search.current = Some(index);
        search.are_matches_marked = true;
        search.is_first_match_awaited = false;
        self.is_match_count_shown = true;
        if let Some(visual_mode) = &mut self.visual_mode {
            visual_mode.jump_to(place);
        }
        self.jump_to_place(place)
    }

    fn move_to_a_match(&mut self, direction: Direction, repeats: usize) -> Response {
        let Some(open_book) = &self.open_book else {
            return Response::default();
        };
        let Some(search) = open_book
            .search
            .as_ref()
            .filter(|search| !search.matches.is_empty())
        else {
            return Response::default();
        };
        let shown_page = open_book.shown_page().filter(|_| !self.is_a_page_awaited());
        let current_on_the_page = search.current.filter(|current| {
            let found = &search.matches[*current];
            match &shown_page {
                Some(page) => {
                    found.chapter == page.chapter
                        && page.characters.contains(&found.characters.start)
                }
                None => found.place() == open_book.place,
            }
        });
        let start_of_the_page = shown_page.map_or(open_book.place, |page| Place {
            chapter: page.chapter,
            characters_from_chapter_start: page.characters.start,
        });
        let first_match_from_the_page = search
            .matches
            .partition_point(|found| found.place() < start_of_the_page);
        let match_count = search.matches.len() as i64;
        let further_steps = repeats.saturating_sub(1) as i64;
        let cursor = self.visual_mode.as_ref().map(VisualMode::cursor);
        let steps_from_the_first_match = match (direction, cursor) {
            (Direction::Forward, Some(cursor)) => {
                search
                    .matches
                    .partition_point(|found| found.place() <= cursor) as i64
                    + further_steps
            }
            (Direction::Back, Some(cursor)) => {
                search
                    .matches
                    .partition_point(|found| found.place() < cursor) as i64
                    - 1
                    - further_steps
            }
            (Direction::Forward, None) => {
                current_on_the_page.map_or(first_match_from_the_page, |current| current + 1) as i64
                    + further_steps
            }
            (Direction::Back, None) => {
                current_on_the_page.unwrap_or(first_match_from_the_page) as i64 - 1 - further_steps
            }
        };
        let has_passed_an_end_of_the_book = !(0..match_count).contains(&steps_from_the_first_match);
        let index = steps_from_the_first_match.rem_euclid(match_count) as usize;
        let response = self.show_match(index);
        if has_passed_an_end_of_the_book {
            self.message = Some(match direction {
                Direction::Forward => WORDS_FOR_A_SEARCH_CONTINUED_FROM_THE_START,
                Direction::Back => WORDS_FOR_A_SEARCH_CONTINUED_FROM_THE_END,
            });
        }
        response
    }

    fn last_chapter(&self) -> Option<ChapterIndex> {
        self.open_book
            .as_ref()
            .map(|open_book| ChapterIndex(open_book.book.chapter_count().saturating_sub(1)))
    }

    fn leave_the_place_by_a_jump(&mut self) {
        if let Some(open_book) = &mut self.open_book {
            open_book.jump_list.leave(open_book.place);
        }
    }

    fn jump_to(&mut self, chapter: ChapterIndex, landing: Landing) -> Response {
        self.leave_the_place_by_a_jump();
        self.go_to(chapter, landing)
    }

    fn jump_to_place(&mut self, place: Place) -> Response {
        self.leave_the_place_by_a_jump();
        self.go_to_place(place)
    }

    fn jump_to_another_chapter(
        &mut self,
        direction: Direction,
        ChapterCount(chapters): ChapterCount,
    ) -> Response {
        let (Some(open_book), Some(last_chapter)) = (&self.open_book, self.last_chapter()) else {
            return Response::default();
        };
        let chapter = open_book
            .shown
            .as_ref()
            .map_or(open_book.place.chapter, |shown| shown.index);
        let chapters_to_pass = ChapterCount(chapters.saturating_sub(1));
        match direction {
            Direction::Forward if chapter < last_chapter => self.go_to(
                ChapterIndex(chapter.0 + 1),
                Landing::FirstPageChaptersFurther(chapters_to_pass),
            ),
            Direction::Back if chapter > ChapterIndex(0) => self.go_to(
                ChapterIndex(chapter.0 - 1),
                Landing::FirstPageChaptersBack(chapters_to_pass),
            ),
            Direction::Forward | Direction::Back => Response::default(),
        }
    }

    fn jump_to_percent(&mut self, percent: Percent) -> Response {
        let Some(open_book) = &self.open_book else {
            return Response::default();
        };
        match &open_book.measured {
            Some(measured) => {
                let place = measured.chapter_lengths.place_at(percent);
                self.jump_to_place(place)
            }
            None => {
                self.percent_waiting_for_the_chapter_lengths = Some(percent);
                Response::default()
            }
        }
    }

    fn go_through_the_jump_list(
        &mut self,
        go: fn(&mut JumpList, Place, StepCount) -> Option<Place>,
        steps: StepCount,
    ) -> Response {
        let Some(open_book) = &mut self.open_book else {
            return Response::default();
        };
        match go(&mut open_book.jump_list, open_book.place, steps) {
            Some(place) => self.go_to_place(place),
            None => Response::default(),
        }
    }

    fn go_to_place(&mut self, place: Place) -> Response {
        let Some(last_chapter) = self.last_chapter() else {
            return Response::default();
        };
        let Some(open_book) = &mut self.open_book else {
            return Response::default();
        };
        if place.chapter > last_chapter {
            return self.go_to(last_chapter, Landing::LAST_PAGE);
        }
        open_book.place = place;
        open_book.is_place_or_a_mark_unsaved = true;
        self.go_to(
            place.chapter,
            Landing::PageHolding(place.characters_from_chapter_start),
        )
    }

    fn go_to(&mut self, chapter: ChapterIndex, landing: Landing) -> Response {
        let Some(open_book) = &mut self.open_book else {
            return Response::default();
        };
        let is_a_page_awaited = self.is_layout_running || self.awaited_question.is_some();
        if !is_a_page_awaited
            && let Some(shown) = &mut open_book.shown
            && shown.index == chapter
        {
            shown.page = landing.page_among(&shown.pages);
            if let Some(visual_mode) = &mut self.visual_mode {
                visual_mode.rest_in(shown);
            }
            open_book.rest_on_the_shown_page();
            return Response::default();
        }
        self.generation = self.generation.next();
        self.is_layout_running = false;
        self.is_text_size_newer_than_the_running_layout = false;
        self.awaited_question = None;
        self.start_layout(chapter, landing)
    }

    pub fn pictures(&self) -> Option<Pictures> {
        let book_behind = self
            .behind_the_open_book_until_it_has_a_page
            .as_ref()
            .and_then(|behind| behind.book.as_ref());
        let book_of_the_shown_page = book_behind.or(self.open_book.as_ref())?;
        Some(Pictures {
            book: book_of_the_shown_page.book.clone(),
        })
    }

    fn turn_the_wheel(
        &mut self,
        direction: WheelDirection,
        NotchCount(notches): NotchCount,
        held_key: KeyHeldWithTheWheel,
    ) -> Response {
        let is_normal_mode = self.typed_command.is_none()
            && self.kind_of_the_open_box().is_none()
            && self.link_labels.is_none()
            && self.visual_mode.is_none();
        if !is_normal_mode {
            return Response::default();
        }
        let change_of_the_text_size = TEXT_SIZE_STEP.0 * notches as f32;
        match (held_key, direction) {
            (KeyHeldWithTheWheel::None, WheelDirection::TowardsTheUser) => {
                self.turn(Direction::Forward, PageCount(notches))
            }
            (KeyHeldWithTheWheel::None, WheelDirection::AwayFromTheUser) => {
                self.turn(Direction::Back, PageCount(notches))
            }
            (KeyHeldWithTheWheel::Control, WheelDirection::AwayFromTheUser) => {
                self.change_text_size(Pixels(self.text_size.0 + change_of_the_text_size))
            }
            (KeyHeldWithTheWheel::Control, WheelDirection::TowardsTheUser) => {
                self.change_text_size(Pixels(self.text_size.0 - change_of_the_text_size))
            }
        }
    }

    fn is_a_page_awaited(&self) -> bool {
        self.is_layout_running || self.awaited_question.is_some()
    }

    fn turn(&mut self, direction: Direction, pages: PageCount) -> Response {
        if self.is_a_page_awaited() {
            return Response::default();
        }
        let start_of_the_shown_page =
            self.open_book
                .as_ref()
                .and_then(OpenBook::shown_page)
                .map(|page| Place {
                    chapter: page.chapter,
                    characters_from_chapter_start: page.characters.start,
                });
        match start_of_the_shown_page {
            Some(from) => self.ask(Question::PageSomePagesAway {
                from,
                pages,
                direction,
            }),
            None => Response::default(),
        }
    }

    fn ask(&mut self, question: Question) -> Response {
        let Some(open_book) = &self.open_book else {
            return Response::default();
        };
        let laid_out_book = &open_book.laid_out_book;
        let place = match question {
            Question::PageHolding(place) => Answer::Ready(place),
            Question::PageSomePagesAway {
                from,
                pages,
                direction,
            } => match laid_out_book.place_pages_away(from, pages, direction) {
                Answer::Ready(place) if place == from => return Response::default(),
                answer => answer,
            },
        };
        let page = match place {
            Answer::Ready(place) => laid_out_book.page_holding(place),
            Answer::NotYet => Answer::NotYet,
        };
        let page_and_the_pages_of_its_chapter = match page {
            Answer::Ready(Some(page)) => match laid_out_book.pages_of(page.chapter) {
                Answer::Ready(pages_of_its_chapter) => {
                    Answer::Ready(Some((page, pages_of_its_chapter)))
                }
                Answer::NotYet => Answer::NotYet,
            },
            Answer::Ready(None) => Answer::Ready(None),
            Answer::NotYet => Answer::NotYet,
        };
        match page_and_the_pages_of_its_chapter {
            Answer::NotYet => {
                self.awaited_question = Some(question);
                Response::default()
            }
            Answer::Ready(None) => self.leave_the_empty_book(),
            Answer::Ready(Some((page, pages_of_its_chapter))) => {
                self.show(&page, pages_of_its_chapter, question);
                Response::default()
            }
        }
    }

    fn show(&mut self, page: &PageOfTheBook, pages_of_its_chapter: Arc<[Page]>, asked: Question) {
        let Some(open_book) = &mut self.open_book else {
            return;
        };
        self.link_labels = None;
        self.behind_the_open_book_until_it_has_a_page = None;
        let index_of_the_page = page_holding(&pages_of_its_chapter, page.characters.start);
        let shown = open_book.shown.insert(ShownChapter {
            index: page.chapter,
            pages: pages_of_its_chapter,
            page: index_of_the_page,
        });
        if let Some(visual_mode) = &mut self.visual_mode {
            visual_mode.rest_in(shown);
        }
        let has_the_cursor_chosen_another_page = shown.page != index_of_the_page;
        let is_the_place_on_the_page = match asked {
            Question::PageHolding(place) => place.chapter == page.chapter,
            Question::PageSomePagesAway { .. } => false,
        };
        if !is_the_place_on_the_page || has_the_cursor_chosen_another_page {
            open_book.rest_on_the_shown_page();
        }
    }

    fn resize(&mut self, window_size: WindowSize) -> Response {
        if self.window_size == Some(window_size) {
            return Response::default();
        }
        let is_first_size = self.window_size.is_none();
        self.window_size = Some(window_size);
        let rows = self.rows_of_the_contents_box();
        if let Some(list_box) = &mut self.contents_box {
            list_box.keep_the_selection_shown(rows);
        }
        let narrowed_rows_of_each_box = [
            self.recent_books
                .as_mut()
                .map(|recent_books| &mut recent_books.rows),
            self.file_picker
                .as_mut()
                .map(|file_picker| &mut file_picker.rows),
        ];
        for narrowed_rows in narrowed_rows_of_each_box.into_iter().flatten() {
            if is_first_size {
                narrowed_rows.show_the_rows_around_the_selection(rows.that_fit_in_the_box);
            } else {
                narrowed_rows.keep_the_selection_shown(rows.that_fit_in_the_box);
            }
        }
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
        if let Some(visual_mode) = &mut self.visual_mode {
            visual_mode.stay_in_the_shown_chapter();
        }
        self.awaited_question = None;
        let Some(settings) = self.settings_of_the_layout() else {
            return Response::default();
        };
        let Some(open_book) = &self.open_book else {
            return Response::default();
        };
        open_book.laid_out_book.lay_out_for(settings);
        let mut response = self.ask(Question::PageHolding(open_book.place));
        response.jobs.extend(self.start_measuring());
        response
    }

    fn layout_settings(&self) -> Option<LayoutSettings> {
        let window_size = self.window_size?;
        Some(LayoutSettings {
            page: PageSettings {
                window_width: window_size.width,
                window_height: window_size.height,
                line_spacing: self.settings.line_spacing,
                vertical_margin_in_lines: self.settings.vertical_margin_in_lines,
            },
            text_size: self.text_size,
            column_width_in_characters: self.settings.column_width_in_characters,
        })
    }

    fn settings_of_the_layout(&self) -> Option<SettingsOfTheLayout> {
        let settings = self.layout_settings()?;
        Some(SettingsOfTheLayout {
            page: settings.page,
            text_size: settings.text_size,
            column_width_in_characters: settings.column_width_in_characters,
            fonts: FontFamiliesOfThePage {
                reading: self.settings.reading_font.0.clone(),
                code: self.settings.code_font.0.clone(),
            },
        })
    }

    fn start_measuring(&mut self) -> Option<Job> {
        let settings = self.layout_settings()?;
        let open_book = self.open_book.as_ref()?;
        let is_measured = open_book
            .measured
            .as_ref()
            .is_some_and(|measured| measured.settings == settings);
        if is_measured || self.is_measuring_running {
            return None;
        }
        self.is_measuring_running = true;
        Some(Job {
            book: open_book.book.clone(),
            settings,
            work: Work::MeasureEveryChapter,
        })
    }

    fn take_chapter_lengths(
        &mut self,
        measured_book: &Arc<Book>,
        settings: LayoutSettings,
        chapter_lengths: ChapterLengths,
    ) -> Response {
        let Some(open_book) = self
            .open_book
            .as_mut()
            .filter(|open_book| Arc::ptr_eq(&open_book.book, measured_book))
        else {
            return Response::default();
        };
        self.is_measuring_running = false;
        open_book.measured = Some(MeasuredBook {
            settings,
            chapter_lengths,
        });
        let mut response = match self.percent_waiting_for_the_chapter_lengths.take() {
            Some(percent) => self.jump_to_percent(percent),
            None => Response::default(),
        };
        response.jobs.extend(self.start_measuring());
        response
    }

    fn write_saved_state(&mut self, now: Time) {
        let mut written = Ok(());
        if let Some(open_book) = &mut self.open_book {
            open_book.saved_book.place = open_book.place;
            let earliest_time_that_makes_it_the_last_book = open_book
                .newest_time_another_book_was_read
                .map_or(SystemTime::UNIX_EPOCH, |newest| {
                    newest + SMALLEST_STEP_OF_THE_TIME_LAST_READ
                });
            open_book.saved_book.last_read = now
                .wall_clock
                .max(earliest_time_that_makes_it_the_last_book);
            if let Some(chapter_lengths) = open_book.chapter_lengths() {
                open_book.saved_book.progress_in_percent =
                    chapter_lengths.percent_at(open_book.end_of_the_shown_page());
            }
            open_book.is_place_or_a_mark_unsaved = false;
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
        let Some(settings) = self.layout_settings() else {
            return Response::default();
        };
        let Some(open_book) = &self.open_book else {
            return Response::default();
        };
        if self.is_a_page_awaited() {
            return Response::default();
        }
        self.is_layout_running = true;
        Response {
            jobs: vec![Job {
                book: open_book.book.clone(),
                settings,
                work: Work::LayOutChapter {
                    chapter,
                    landing,
                    generation: self.generation,
                },
            }],
            ..Response::default()
        }
    }

    fn take(&mut self, result: WorkResult) -> Response {
        match result.finished {
            Finished::LaidOutChapter(laid_out_chapter) => self.take_chapter(laid_out_chapter),
            Finished::FoundThatEveryChapterIsEmpty { generation } => {
                if generation != self.generation {
                    return Response::default();
                }
                self.is_layout_running = false;
                self.leave_the_empty_book()
            }
            Finished::MeasuredEveryChapter {
                book,
                settings,
                lengths,
            } => self.take_chapter_lengths(&book, settings, lengths),
            Finished::Searched {
                number,
                matches,
                searched_chapters,
            } => self.take_matches(number, matches, searched_chapters),
            Finished::LookedForAnchor { number, place } => {
                self.take_the_place_of_an_anchor(number, place)
            }
            Finished::CopiedText(text) => Response {
                text_to_copy: Some(text).filter(|text| !text.is_empty()),
                ..Response::default()
            },
            Finished::FoundTheEndsOfADrag {
                number,
                chapter,
                character_of_the_press_and_character_dragged_to,
            } => self.take_the_ends_of_a_drag(
                number,
                chapter,
                character_of_the_press_and_character_dragged_to,
            ),
        }
    }

    fn take_chapter(&mut self, result: LaidOutChapter) -> Response {
        if result.generation != self.generation {
            return Response::default();
        }
        let Some(open_book) = &mut self.open_book else {
            return Response::default();
        };
        self.is_layout_running = false;
        let is_the_chapter_shown = open_book
            .shown
            .as_ref()
            .is_some_and(|shown| shown.index == result.chapter);
        let is_the_cursor_to_land_in_another_chapter = self
            .visual_mode
            .as_ref()
            .is_some_and(VisualMode::is_to_land_in_another_chapter);
        let is_a_jump_to_another_chapter = result.landing.is_a_jump_to_another_chapter();
        let is_no_other_chapter_found = is_the_chapter_shown
            && (is_a_jump_to_another_chapter || is_the_cursor_to_land_in_another_chapter);
        if is_no_other_chapter_found {
            if let Some(visual_mode) = &mut self.visual_mode {
                visual_mode.stay_in_the_shown_chapter();
            }
            if self.is_text_size_newer_than_the_running_layout {
                return self.lay_out_again();
            }
            return Response::default();
        }
        if is_a_jump_to_another_chapter {
            open_book.jump_list.leave(open_book.place);
        }
        self.link_labels = None;
        self.behind_the_open_book_until_it_has_a_page = None;
        let page = result.landing.page_among(&result.pages);
        let shown = open_book.shown.insert(ShownChapter {
            index: result.chapter,
            pages: result.pages.into(),
            page,
        });
        if let Some(visual_mode) = &mut self.visual_mode {
            visual_mode.rest_in(shown);
        }
        open_book.rest_on_the_shown_page();
        if self.is_text_size_newer_than_the_running_layout {
            return self.lay_out_again();
        }
        Response::default()
    }
}

#[cfg(test)]
mod tests;
