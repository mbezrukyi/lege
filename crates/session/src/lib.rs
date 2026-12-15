mod book_strip;
mod chapter_lengths;
mod command;
mod config;
mod file_picker;
mod jump_list;
mod keys_box;
mod link_labels;
mod list_box;
mod mark;
mod narrowed_rows;
mod recent_books;
mod saved_state;
mod shown_box;
mod shown_text;
mod typed_command;
mod view_change;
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
    Answer, ChapterCount, Direction, EveryChapterIsEmpty, LaidOutBook, MatchesSoFar, PageCount,
    PageOfTheBook, SearchedText, SettingsOfTheLayout,
};
pub use laid_out_book::{
    ByHand, FontFamiliesOfThePage, Match, PieceOfWork, SharedPage, Signal, Threads,
    WorkOfLaidOutBooks, Workers,
};
use layout::{Page, PageSettings, Pixels, link_at};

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
use jump_list::{JumpList, StepCount};
use keys_box::ListedKeys;
pub use keys_box::{KeysBox, KeysBoxRow, KeysOfABinding};
pub use link_labels::LinkLabel;
use link_labels::{AfterALetter, LinkLabels};
use list_box::{BoundInBoxMode, BoxAction, KindOfBox, ListBox, RowCounts, bound_in_box_mode};
use narrowed_rows::NarrowedRows;
pub use narrowed_rows::Narrowing;
use recent_books::RecentBooks;
pub use recent_books::{RecentBookRow, RecentBooksBox, StateMark};
use saved_state::{ForAllBooks, SavedBook, SavedState};
use serde::{Deserialize, Serialize};
pub use shown_box::{ContentsRow, PositionBox, ShownBox, TableOfContents};
use shown_box::{MarksOnTheStrip, entry_holding};
use typed_command::{Meaning, Sign, TypedCommand};
pub use view_change::ViewChange;
use view_change::ViewToCompare;
pub use visual_mode::PressCount;
use visual_mode::{Drag, PressOfTheMouse, VisualMode, listed_bindings_of_visual_mode};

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
    LaidOutBookHasSomethingNew,
    Wake,
    CloseRequested,
}

pub struct Response {
    pub should_quit: bool,
    pub should_toggle_fullscreen: bool,
    pub wake_at: Option<Instant>,
    pub web_address_to_open: Option<WebAddress>,
    pub text_to_copy: Option<String>,
    pub view_change: ViewChange,
}

#[derive(Default)]
pub(crate) struct RequestsToTheWindow {
    pub(crate) should_quit: bool,
    pub(crate) should_toggle_fullscreen: bool,
    pub(crate) wake_at: Option<Instant>,
    pub(crate) web_address_to_open: Option<WebAddress>,
    pub(crate) text_to_copy: Option<String>,
}

impl RequestsToTheWindow {
    fn and(self, other: RequestsToTheWindow) -> RequestsToTheWindow {
        RequestsToTheWindow {
            should_quit: self.should_quit || other.should_quit,
            should_toggle_fullscreen: self.should_toggle_fullscreen
                != other.should_toggle_fullscreen,
            wake_at: self.wake_at.or(other.wake_at),
            web_address_to_open: self.web_address_to_open.or(other.web_address_to_open),
            text_to_copy: self.text_to_copy.or(other.text_to_copy),
        }
    }
}

pub struct View<'a> {
    pub title: &'a str,
    pub page: Option<&'a SharedPage>,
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

struct OpenBook {
    book: Arc<Book>,
    laid_out_book: LaidOutBook,
    title: String,
    contents: Vec<ContentsEntry>,
    pieces: PiecesOfTheBook,
    shown: Option<PageOfTheBook>,
    awaited_text_to_copy: Option<Range<Place>>,
    place: Place,
    jump_list: JumpList,
    search: Option<Search>,
    chapter_lengths: Option<ChapterLengths>,
    saved_book: SavedBook,
    saved_book_before_it_opened: Option<SavedBook>,
    newest_time_another_book_was_read: Option<SystemTime>,
    is_place_or_a_mark_unsaved: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SettingsOfTheMatches {
    Current,
    Before,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct StepThroughTheMatches {
    direction: Direction,
    steps: StepCount,
}

struct Search {
    typed: String,
    text: SearchedText,
    started_from: Place,
    so_far: MatchesSoFar,
    settings_of_the_matches: SettingsOfTheMatches,
    current: Option<Match>,
    are_matches_marked: bool,
    is_first_match_awaited: bool,
    remembered_step: Option<StepThroughTheMatches>,
}

impl Search {
    fn has_every_match_of_the_current_settings(&self) -> bool {
        self.settings_of_the_matches == SettingsOfTheMatches::Current
            && self.so_far.is_the_whole_book_searched
    }

    fn keep_the_matches_until_the_book_is_searched_again(&mut self) {
        if self.is_first_match_awaited {
            self.so_far = MatchesSoFar::none_yet();
        } else {
            self.settings_of_the_matches = SettingsOfTheMatches::Before;
        }
    }

    fn take(&mut self, so_far: MatchesSoFar) {
        let are_the_matches_before_kept = self.settings_of_the_matches
            == SettingsOfTheMatches::Before
            && !so_far.is_the_whole_book_searched;
        if are_the_matches_before_kept {
            return;
        }
        self.so_far = so_far;
        self.settings_of_the_matches = SettingsOfTheMatches::Current;
        self.current = self
            .current
            .take()
            .filter(|current| self.so_far.matches.index_of(current).is_some());
    }

    fn are_chapters_not_searched_between(&self, one: Place, other: Place) -> bool {
        let is_searched_after_the_end_of_the_book =
            |place: Place| place.chapter < self.started_from.chapter;
        !self.so_far.is_the_whole_book_searched
            && is_searched_after_the_end_of_the_book(one)
                != is_searched_after_the_end_of_the_book(other)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Question {
    PageOfThePlace,
    PageHolding(Place),
    PageSomePagesAway {
        from: Place,
        pages: PageCount,
        direction: Direction,
    },
    FirstPageSomeChaptersAway {
        from: Place,
        chapters: ChapterCount,
        direction: Direction,
    },
    PlaceOfAnAnchor {
        chapter: ChapterIndex,
        anchor: AnchorName,
    },
    PlaceAt(Percent),
}

impl Question {
    fn is_dropped_by_a_key(&self) -> bool {
        matches!(
            self,
            Question::PlaceOfAnAnchor { .. } | Question::PlaceAt(_)
        )
    }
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
    drag: Option<Drag>,
    is_position_box_shown: bool,
    is_match_count_shown: bool,
    digits_of_the_count: String,
    pending_keys: Vec<Key>,
    pending_key_and_count: String,
    window_size: Option<WindowSize>,
    work_of_laid_out_books: WorkOfLaidOutBooks,
    awaited_question: Option<Question>,
    is_the_page_of_the_place_owed: bool,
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
            awaited_text_to_copy: None,
            place: saved_book.place,
            jump_list: JumpList::default(),
            search: None,
            chapter_lengths: None,
            newest_time_another_book_was_read: None,
            saved_book,
            saved_book_before_it_opened,
            is_place_or_a_mark_unsaved: false,
        }))
    }

    fn chapter_lengths(&self) -> Option<&ChapterLengths> {
        self.chapter_lengths.as_ref()
    }

    fn pages_of_the_shown_chapter(&self) -> Option<Arc<[Page]>> {
        match self.laid_out_book.pages_of(self.shown.as_ref()?.chapter) {
            Answer::Ready(pages) => pages.ok(),
            Answer::NotYet => None,
        }
    }

    fn show_the_page_of_the_chapter_starting_at(&mut self, start: CharacterCount) {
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
        if let Answer::Ready(Ok(page)) = self.laid_out_book.page_holding(start_of_the_page) {
            self.shown = Some(page);
            self.rest_on_the_shown_page();
        }
    }

    fn rest_the_cursor_of(&mut self, visual_mode: &mut VisualMode) {
        let (Some(shown), Some(pages)) = (&self.shown, self.pages_of_the_shown_chapter()) else {
            return;
        };
        if let Some(start_of_the_page) = visual_mode.rest_on(shown, &pages) {
            self.show_the_page_of_the_chapter_starting_at(start_of_the_page);
        }
    }

    fn marked_matches(&self) -> (&[Match], Option<&Match>) {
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
        let of_the_chapter = search.so_far.matches.of_chapter(page.chapter);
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

    fn rest_on_the_shown_page(&mut self) {
        let Some(shown) = &self.shown else {
            return;
        };
        self.place = shown.start();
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
            drag: None,
            is_position_box_shown: false,
            is_match_count_shown: false,
            digits_of_the_count: String::new(),
            pending_keys: Vec::new(),
            pending_key_and_count: String::new(),
            window_size: None,
            work_of_laid_out_books,
            awaited_question: None,
            is_the_page_of_the_place_owed: false,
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

    fn reload_the_config_file(&mut self) -> RequestsToTheWindow {
        let read_config = config::read_in(&self.config_folder, &self.font_families);
        let does_a_page_stay_as_laid_out = read_config.settings.lay_out_a_page_as(&self.settings);
        self.settings = read_config.settings;
        if let Some(mistake) = read_config.first_mistake {
            self.show_mistake_of_the_config_file(&mistake);
        }
        if does_a_page_stay_as_laid_out {
            return RequestsToTheWindow::default();
        }
        self.lay_out_again()
    }

    pub fn handle(&mut self, event: Event, now: Time) -> Response {
        let view_before = ViewToCompare::of(&self.view());
        let requests = self.respond_to(event, now);
        Response {
            should_quit: requests.should_quit,
            should_toggle_fullscreen: requests.should_toggle_fullscreen,
            wake_at: requests.wake_at,
            web_address_to_open: requests.web_address_to_open,
            text_to_copy: requests.text_to_copy,
            view_change: view_before.change_to(&ViewToCompare::of(&self.view())),
        }
    }

    fn respond_to(&mut self, event: Event, now: Time) -> RequestsToTheWindow {
        self.now = now;
        let is_key = matches!(event, Event::Key(_));
        let does_the_event_drop_the_remembered_step = matches!(
            event,
            Event::Key(_) | Event::WheelTurned { .. } | Event::MousePressed { .. }
        );
        if does_the_event_drop_the_remembered_step && let Some(search) = self.search_mut() {
            search.remembered_step = None;
        }
        let mut response_to_the_owed_page = RequestsToTheWindow::default();
        if is_key {
            self.error = None;
            self.message = None;
            self.is_position_box_shown = false;
            self.is_match_count_shown = false;
            let is_the_awaited_question_dropped = self
                .awaited_question
                .as_ref()
                .is_some_and(Question::is_dropped_by_a_key);
            if is_the_awaited_question_dropped {
                self.awaited_question = None;
                response_to_the_owed_page = self.show_the_owed_page();
            }
        }
        let response_to_the_event = match event {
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
            Event::CloseRequested => RequestsToTheWindow {
                should_quit: true,
                ..RequestsToTheWindow::default()
            },
            Event::Resized(window_size) => self.resize(window_size),
            Event::LaidOutBookHasSomethingNew => {
                self.take_the_chapter_lengths_when_ready();
                let response_to_the_text = self.copy_the_awaited_text();
                let response_to_the_answer = match self.awaited_question.take() {
                    Some(question) => self.ask(question),
                    None => RequestsToTheWindow::default(),
                };
                let response_to_the_matches = self.take_the_matches_so_far();
                self.follow_the_drag();
                response_to_the_text
                    .and(response_to_the_answer)
                    .and(response_to_the_matches)
            }
            Event::Wake => {
                if self.write_due.is_some_and(|due| due <= now.monotonic) {
                    self.write_saved_state(now);
                }
                RequestsToTheWindow::default()
            }
        };
        let mut response = response_to_the_owed_page.and(response_to_the_event);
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
                .and_then(|(visual_mode, shown)| visual_mode.shown_cursor(shown.chapter)),
            selection: self
                .visual_mode
                .as_ref()
                .zip(shown)
                .and_then(|(visual_mode, shown)| visual_mode.selected_in(shown.chapter)),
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
                .map(|shown| &shown.page),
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
        let current = search
            .current
            .as_ref()
            .filter(|_| self.is_match_count_shown)?;
        Some(CommandBox::Search {
            typed: &search.typed,
            number_of_the_current_match: search.so_far.matches.index_of(current)? + 1,
            match_count: search.so_far.matches.count(),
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

    fn press_in_box_mode(&mut self, key: Key) -> RequestsToTheWindow {
        let Some(kind) = self.kind_of_the_open_box() else {
            return RequestsToTheWindow::default();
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
            return RequestsToTheWindow::default();
        }
        if key == Key::Escape {
            self.close_the_open_box(kind);
            self.drop_the_pending_key_and_the_count();
            return RequestsToTheWindow::default();
        }
        if self.takes_as_a_digit_of_the_count(key) {
            return RequestsToTheWindow::default();
        }
        self.add_to_the_pending_keys(key);
        let count = self.digits_of_the_count.parse().ok();
        match bound_in_box_mode(&self.pending_keys, kind) {
            BoundInBoxMode::MoreKeysToCome => RequestsToTheWindow::default(),
            BoundInBoxMode::Nothing => {
                self.drop_the_pending_key_and_the_count();
                RequestsToTheWindow::default()
            }
            BoundInBoxMode::Action(action) => {
                self.drop_the_pending_key_and_the_count();
                match kind {
                    KindOfBox::TableOfContents => self.act_in_the_contents_box(action, count),
                    KindOfBox::RecentBooks => self.act_in_recent_books(action, count),
                    KindOfBox::FilePicker => self.act_in_the_file_picker(action, count),
                    KindOfBox::Keys => {
                        self.act_in_the_keys_box(action, count);
                        RequestsToTheWindow::default()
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

    fn act_in_recent_books(
        &mut self,
        action: BoxAction,
        count: Option<usize>,
    ) -> RequestsToTheWindow {
        let rows_that_fit = self.rows_that_fit_in_a_box();
        let is_nothing_behind = self.is_nothing_behind_recent_books();
        let Some(recent_books) = &mut self.recent_books else {
            return RequestsToTheWindow::default();
        };
        match action {
            BoxAction::Move(motion) => recent_books.rows.move_by(motion, count, rows_that_fit),
            BoxAction::Narrow => recent_books.rows.start_narrowing(rows_that_fit),
            BoxAction::GoUpAFolder => {}
            BoxAction::Quit => {
                return RequestsToTheWindow {
                    should_quit: is_nothing_behind,
                    ..RequestsToTheWindow::default()
                };
            }
            BoxAction::RemoveTheSelectedRow => {
                let Some(selected) = recent_books.selected() else {
                    return RequestsToTheWindow::default();
                };
                let is_the_open_book = self
                    .open_book
                    .as_ref()
                    .is_some_and(|open_book| open_book.saved_book.path == selected.path);
                if is_the_open_book {
                    self.show_error(WORDS_FOR_REMOVING_THE_OPEN_BOOK);
                    return RequestsToTheWindow::default();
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
                    return RequestsToTheWindow::default();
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
        RequestsToTheWindow::default()
    }

    fn act_in_the_file_picker(
        &mut self,
        action: BoxAction,
        count: Option<usize>,
    ) -> RequestsToTheWindow {
        let rows_that_fit = self.rows_that_fit_in_a_box();
        let Some(file_picker) = &mut self.file_picker else {
            return RequestsToTheWindow::default();
        };
        match action {
            BoxAction::Move(motion) => file_picker.rows.move_by(motion, count, rows_that_fit),
            BoxAction::Narrow => file_picker.rows.start_narrowing(rows_that_fit),
            BoxAction::GoUpAFolder => file_picker.go_up_a_folder(rows_that_fit),
            BoxAction::RemoveTheSelectedRow | BoxAction::Quit => {}
            BoxAction::ChooseTheSelectedRow => {
                let Some(chosen) = file_picker.selected() else {
                    return RequestsToTheWindow::default();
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
        RequestsToTheWindow::default()
    }

    fn open_from_a_box(
        &mut self,
        path: &Path,
        moved_book_whose_place_it_takes: Option<SavedBook>,
    ) -> RequestsToTheWindow {
        match OpenBook::open(
            path,
            &self.saved_state,
            moved_book_whose_place_it_takes,
            &self.work_of_laid_out_books,
        ) {
            Opening::Book(open_book) => self.show_in_place_of_the_open_book(*open_book, None),
            Opening::Folder(_) => {
                self.show_error(WORDS_FOR_A_FILE_THAT_IS_NOT_AN_EPUB);
                RequestsToTheWindow::default()
            }
            Opening::Failure(reason) => {
                self.show_error(reason);
                RequestsToTheWindow::default()
            }
        }
    }

    fn open_the_typed_path(
        &mut self,
        typed_path: &str,
        typed_text: &str,
    ) -> Result<RequestsToTheWindow, &'static str> {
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
                Ok(RequestsToTheWindow::default())
            }
            Opening::Failure(reason) => Err(reason),
        }
    }

    fn show_in_place_of_the_open_book(
        &mut self,
        new_book: OpenBook,
        typed_text_that_opened_the_book: Option<String>,
    ) -> RequestsToTheWindow {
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
        self.is_position_box_shown = false;
        self.write_saved_state(self.now);
        self.lay_out_again()
    }

    fn leave_the_empty_book(&mut self) -> RequestsToTheWindow {
        let Some(behind) = self.behind_the_open_book_until_it_has_a_page.take() else {
            return RequestsToTheWindow::default();
        };
        let Some(empty_book) = self.open_book.take() else {
            return RequestsToTheWindow::default();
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
        self.lay_out_again()
    }

    fn act_in_the_contents_box(
        &mut self,
        action: BoxAction,
        count: Option<usize>,
    ) -> RequestsToTheWindow {
        let rows = self.rows_of_the_contents_box();
        let Some(list_box) = &mut self.contents_box else {
            return RequestsToTheWindow::default();
        };
        match action {
            BoxAction::Move(motion) => {
                list_box.move_by(motion, count, rows);
                RequestsToTheWindow::default()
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
                    Some(chapter) => self.jump_to_the_start_of(chapter),
                    None => RequestsToTheWindow::default(),
                }
            }
            BoxAction::RemoveTheSelectedRow
            | BoxAction::GoUpAFolder
            | BoxAction::Narrow
            | BoxAction::Quit => RequestsToTheWindow::default(),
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

    fn press_in_link_mode(&mut self, key: Key) -> RequestsToTheWindow {
        let Some(mut link_labels) = self.link_labels.take() else {
            return RequestsToTheWindow::default();
        };
        let Key::Character(letter) = key else {
            return RequestsToTheWindow::default();
        };
        match link_labels.type_letter(letter) {
            AfterALetter::Follow(target) => self.follow(target),
            AfterALetter::MoreLettersToCome => {
                self.link_labels = Some(link_labels);
                RequestsToTheWindow::default()
            }
            AfterALetter::NoLabelFits => RequestsToTheWindow::default(),
        }
    }

    fn show_link_labels(&mut self) {
        let links_of_the_shown_page = self
            .open_book
            .as_ref()
            .and_then(|open_book| open_book.shown.as_ref())
            .map_or(&[][..], |shown| &shown.page.links);
        self.link_labels = LinkLabels::of(links_of_the_shown_page);
    }

    fn click(&mut self, point: PointInTheWindow) -> RequestsToTheWindow {
        let is_the_page_under_a_box =
            self.typed_command.is_some() || self.kind_of_the_open_box().is_some();
        if is_the_page_under_a_box {
            return RequestsToTheWindow::default();
        }
        if self.visual_mode.is_some() {
            self.click_in_visual_mode(point);
            return RequestsToTheWindow::default();
        }
        let target = self
            .open_book
            .as_ref()
            .and_then(|open_book| open_book.shown.as_ref())
            .and_then(|shown| link_at(&shown.page, point.left, point.top))
            .map(|link| link.target.clone());
        let Some(target) = target else {
            return RequestsToTheWindow::default();
        };
        self.error = None;
        self.message = None;
        self.link_labels = None;
        self.drop_the_pending_key_and_the_count();
        self.follow(target)
    }

    fn follow(&mut self, target: LinkTarget) -> RequestsToTheWindow {
        match target {
            LinkTarget::Web(web_address) => RequestsToTheWindow {
                web_address_to_open: Some(web_address),
                ..RequestsToTheWindow::default()
            },
            LinkTarget::InBook {
                chapter,
                anchor: None,
            } => self.jump_to_the_start_of(chapter),
            LinkTarget::InBook {
                chapter,
                anchor: Some(anchor),
            } => self.look_for_the_anchor(chapter, anchor),
            LinkTarget::Missing => {
                self.show_that_the_link_has_no_target();
                RequestsToTheWindow::default()
            }
        }
    }

    fn show_that_the_link_has_no_target(&mut self) {
        self.error = Some(ShownError {
            typed: None,
            reason: WORDS_FOR_A_LINK_WITH_NO_TARGET.into(),
        });
    }

    fn look_for_the_anchor(
        &mut self,
        chapter: ChapterIndex,
        anchor: AnchorName,
    ) -> RequestsToTheWindow {
        self.ask(Question::PlaceOfAnAnchor { chapter, anchor })
    }

    fn press_in_normal_mode(&mut self, key: Key) -> RequestsToTheWindow {
        if key == Key::Escape {
            self.drop_the_pending_key_and_the_count();
        }
        if self.takes_as_a_digit_of_the_count(key) {
            return RequestsToTheWindow::default();
        }
        self.add_to_the_pending_keys(key);
        let count = self.digits_of_the_count.parse().ok();
        match bound_in_normal_mode(&self.pending_keys, count) {
            Bound::MoreKeysToCome => RequestsToTheWindow::default(),
            Bound::Nothing => {
                self.drop_the_pending_key_and_the_count();
                RequestsToTheWindow::default()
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
    ) -> RequestsToTheWindow {
        match self.run(command, count, &typed) {
            Ok(response) => response,
            Err(reason) => {
                self.error = Some(ShownError {
                    typed: Some(typed),
                    reason: reason.into(),
                });
                RequestsToTheWindow::default()
            }
        }
    }

    fn drop_the_pending_key_and_the_count(&mut self) {
        self.pending_keys.clear();
        self.digits_of_the_count.clear();
        self.pending_key_and_count.clear();
    }

    fn press_in_command_mode(&mut self, key: Key) -> RequestsToTheWindow {
        let Some(mut typed_command) = self.typed_command.take() else {
            return RequestsToTheWindow::default();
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
        RequestsToTheWindow::default()
    }

    fn run(
        &mut self,
        command: Command,
        count: Option<usize>,
        typed: &str,
    ) -> Result<RequestsToTheWindow, &'static str> {
        let repeats = count.unwrap_or(1);
        Ok(match command {
            Command::NextPage => self.turn(Direction::Forward, PageCount(repeats)),
            Command::PreviousPage => self.turn(Direction::Back, PageCount(repeats)),
            Command::Start | Command::End if count.is_some() => RequestsToTheWindow::default(),
            Command::Start => self.jump_to_the_start_of(ChapterIndex(0)),
            Command::End => self.jump_to_the_end_of_the_book(),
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
                    None => RequestsToTheWindow::default(),
                }
            }
            Command::SetMark(letter) => {
                if let Some(open_book) = &mut self.open_book {
                    open_book.saved_book.marks.insert(letter, open_book.place);
                    open_book.is_place_or_a_mark_unsaved = true;
                }
                RequestsToTheWindow::default()
            }
            Command::JumpToMark(letter) => {
                let Some(open_book) = &self.open_book else {
                    return Ok(RequestsToTheWindow::default());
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
                RequestsToTheWindow::default()
            }
            Command::OpenContents => {
                self.open_the_contents_box();
                RequestsToTheWindow::default()
            }
            Command::OpenRecentBooks => {
                self.open_recent_books();
                RequestsToTheWindow::default()
            }
            Command::OpenFilePicker => {
                self.open_the_file_picker();
                RequestsToTheWindow::default()
            }
            Command::OpenKeysBox => {
                self.open_the_keys_box();
                RequestsToTheWindow::default()
            }
            Command::Clear => {
                if let Some(search) = self.search_mut() {
                    search.are_matches_marked = false;
                }
                RequestsToTheWindow::default()
            }
            Command::Open(typed_path) => self.open_the_typed_path(&typed_path, typed)?,
            Command::ShowLinkLabels => {
                self.show_link_labels();
                RequestsToTheWindow::default()
            }
            Command::ShowPosition => {
                self.is_position_box_shown = self.open_book.is_some();
                RequestsToTheWindow::default()
            }
            Command::Larger => self.change_text_size(self.text_size + TEXT_SIZE_STEP),
            Command::Smaller => self.change_text_size(self.text_size - TEXT_SIZE_STEP),
            Command::SwitchTheme => self.switch_theme(),
            Command::ToggleFullscreen => RequestsToTheWindow {
                should_toggle_fullscreen: true,
                ..RequestsToTheWindow::default()
            },
            Command::Reload => self.reload_the_config_file(),
            Command::Visual => {
                self.enter_visual_mode();
                RequestsToTheWindow::default()
            }
            Command::OpenCommandBox => {
                self.typed_command = Some(TypedCommand::new(Sign::Command));
                RequestsToTheWindow::default()
            }
            Command::OpenSearchBox => {
                self.typed_command = Some(TypedCommand::new(Sign::Search));
                RequestsToTheWindow::default()
            }
            Command::Search(text) => self.start_search(&text, typed),
            Command::NextMatch => self.move_to_a_match(StepThroughTheMatches {
                direction: Direction::Forward,
                steps: StepCount(repeats),
            }),
            Command::PreviousMatch => self.move_to_a_match(StepThroughTheMatches {
                direction: Direction::Back,
                steps: StepCount(repeats),
            }),
            Command::Quit => RequestsToTheWindow {
                should_quit: true,
                ..RequestsToTheWindow::default()
            },
        })
    }

    fn search_mut(&mut self) -> Option<&mut Search> {
        self.open_book.as_mut()?.search.as_mut()
    }

    fn start_search(&mut self, text: &str, typed: &str) -> RequestsToTheWindow {
        let Some(text) = SearchedText::of(text) else {
            return RequestsToTheWindow::default();
        };
        let Some(open_book) = &mut self.open_book else {
            return RequestsToTheWindow::default();
        };
        open_book.search = Some(Search {
            typed: typed.to_string(),
            text,
            started_from: self
                .visual_mode
                .as_ref()
                .map_or(open_book.place, VisualMode::cursor),
            so_far: MatchesSoFar::none_yet(),
            settings_of_the_matches: SettingsOfTheMatches::Current,
            current: None,
            are_matches_marked: true,
            is_first_match_awaited: true,
            remembered_step: None,
        });
        self.take_the_matches_so_far()
    }

    fn take_the_matches_so_far(&mut self) -> RequestsToTheWindow {
        let Some(open_book) = &mut self.open_book else {
            return RequestsToTheWindow::default();
        };
        let Some(search) = open_book
            .search
            .as_mut()
            .filter(|search| !search.has_every_match_of_the_current_settings())
        else {
            return RequestsToTheWindow::default();
        };
        search.take(
            open_book
                .laid_out_book
                .matches_of(&search.text, search.started_from),
        );
        if search.settings_of_the_matches == SettingsOfTheMatches::Before {
            return RequestsToTheWindow::default();
        }
        let mut response = RequestsToTheWindow::default();
        if search.is_first_match_awaited {
            match search.so_far.first_from_the_place.clone() {
                Some(first_match) => response = self.show_match(first_match),
                None if search.so_far.is_the_whole_book_searched => {
                    search.is_first_match_awaited = false;
                    search.remembered_step = None;
                    self.error = Some(ShownError {
                        typed: Some(search.typed.clone()),
                        reason: WORDS_FOR_A_SEARCH_WITH_NO_MATCH.into(),
                    });
                }
                None => {}
            }
        }
        response.and(self.take_the_remembered_step())
    }

    fn take_the_remembered_step(&mut self) -> RequestsToTheWindow {
        let remembered_step = self
            .search_mut()
            .and_then(|search| search.remembered_step.take());
        match remembered_step {
            Some(step) => self.move_to_a_match(step),
            None => RequestsToTheWindow::default(),
        }
    }

    fn show_match(&mut self, found: Match) -> RequestsToTheWindow {
        let place = found.place();
        let Some(search) = self.search_mut() else {
            return RequestsToTheWindow::default();
        };
        search.current = Some(found);
        search.are_matches_marked = true;
        search.is_first_match_awaited = false;
        self.is_match_count_shown = true;
        self.jump_to_place(place)
    }

    fn move_to_a_match(&mut self, step: StepThroughTheMatches) -> RequestsToTheWindow {
        let is_a_page_awaited = self.is_a_page_awaited();
        let cursor = self.visual_mode.as_ref().map(VisualMode::cursor);
        let Some(open_book) = &mut self.open_book else {
            return RequestsToTheWindow::default();
        };
        let shown_page = open_book.shown.as_ref().filter(|_| !is_a_page_awaited);
        let Some(search) = &mut open_book.search else {
            return RequestsToTheWindow::default();
        };
        if search.is_first_match_awaited {
            search.remembered_step = Some(step);
            return RequestsToTheWindow::default();
        }
        let matches = &search.so_far.matches;
        let match_count = matches.count() as i64;
        if match_count == 0 {
            return RequestsToTheWindow::default();
        }
        let current_on_the_page = search.current.as_ref().filter(|found| match shown_page {
            Some(page) => {
                found.chapter == page.chapter && page.characters.contains(&found.characters.start)
            }
            None => found.place() == open_book.place,
        });
        let start_of_the_page = shown_page.map_or(open_book.place, PageOfTheBook::start);
        let stepped_from = cursor
            .or(current_on_the_page.map(Match::place))
            .unwrap_or(start_of_the_page);
        let index_from_there = matches.count_before(stepped_from) as i64;
        let is_there_a_match_to_step_off = match cursor {
            Some(cursor) => matches
                .at(index_from_there as usize)
                .is_some_and(|found| found.place() == cursor),
            None => current_on_the_page.is_some(),
        };
        let further_steps = step.steps.0.saturating_sub(1) as i64;
        let index = match step.direction {
            Direction::Forward => {
                index_from_there + i64::from(is_there_a_match_to_step_off) + further_steps
            }
            Direction::Back => index_from_there - 1 - further_steps,
        };
        let has_passed_an_end_of_the_matches = !(0..match_count).contains(&index);
        let Some(found) = matches.at(index.rem_euclid(match_count) as usize).cloned() else {
            return RequestsToTheWindow::default();
        };
        let may_a_nearer_match_still_come = if has_passed_an_end_of_the_matches {
            !search.so_far.is_the_whole_book_searched
        } else {
            search.are_chapters_not_searched_between(stepped_from, found.place())
        };
        if may_a_nearer_match_still_come {
            search.remembered_step = Some(step);
            return RequestsToTheWindow::default();
        }
        let response = self.show_match(found);
        if has_passed_an_end_of_the_matches {
            self.message = Some(match step.direction {
                Direction::Forward => WORDS_FOR_A_SEARCH_CONTINUED_FROM_THE_START,
                Direction::Back => WORDS_FOR_A_SEARCH_CONTINUED_FROM_THE_END,
            });
        }
        response
    }

    fn leave_the_place_by_a_jump(&mut self) {
        if let Some(open_book) = &mut self.open_book {
            open_book.jump_list.leave(open_book.place);
        }
    }

    fn jump_to_place(&mut self, place: Place) -> RequestsToTheWindow {
        self.leave_the_place_by_a_jump();
        if let Some(visual_mode) = &mut self.visual_mode {
            visual_mode.jump_to(place);
        }
        self.go_to_place(place)
    }

    fn jump_to_the_start_of(&mut self, chapter: ChapterIndex) -> RequestsToTheWindow {
        self.jump_to_place(Place {
            chapter,
            characters_from_chapter_start: CharacterCount(0),
        })
    }

    fn jump_to_the_end_of_the_book(&mut self) -> RequestsToTheWindow {
        let Some(open_book) = &self.open_book else {
            return RequestsToTheWindow::default();
        };
        let after_the_last_chapter = ChapterIndex(open_book.book.chapter_count());
        self.jump_to_the_start_of(after_the_last_chapter)
    }

    fn start_of_the_shown_page(&self) -> Option<Place> {
        let open_book = self.open_book.as_ref()?;
        Some(
            open_book
                .shown
                .as_ref()
                .map_or(open_book.place, PageOfTheBook::start),
        )
    }

    fn jump_to_another_chapter(
        &mut self,
        direction: Direction,
        chapters: ChapterCount,
    ) -> RequestsToTheWindow {
        match self.start_of_the_shown_page() {
            Some(from) => self.ask(Question::FirstPageSomeChaptersAway {
                from,
                chapters,
                direction,
            }),
            None => RequestsToTheWindow::default(),
        }
    }

    fn jump_to_percent(&mut self, percent: Percent) -> RequestsToTheWindow {
        self.ask(Question::PlaceAt(percent))
    }

    fn go_through_the_jump_list(
        &mut self,
        go: fn(&mut JumpList, Place, StepCount) -> Option<Place>,
        steps: StepCount,
    ) -> RequestsToTheWindow {
        let Some(open_book) = &mut self.open_book else {
            return RequestsToTheWindow::default();
        };
        match go(&mut open_book.jump_list, open_book.place, steps) {
            Some(place) => self.go_to_place(place),
            None => RequestsToTheWindow::default(),
        }
    }

    pub(crate) fn go_to_place(&mut self, place: Place) -> RequestsToTheWindow {
        let Some(open_book) = &mut self.open_book else {
            return RequestsToTheWindow::default();
        };
        let is_the_place_in_the_book = place.chapter.0 < open_book.book.chapter_count();
        if is_the_place_in_the_book {
            open_book.place = place;
            open_book.is_place_or_a_mark_unsaved = true;
        }
        self.awaited_question = None;
        self.ask(Question::PageHolding(place))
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
    ) -> RequestsToTheWindow {
        let is_the_page_under_something = self.typed_command.is_some()
            || self.kind_of_the_open_box().is_some()
            || self.link_labels.is_some();
        if is_the_page_under_something {
            return RequestsToTheWindow::default();
        }
        let change_of_the_text_size = TEXT_SIZE_STEP.0 * notches as f32;
        match (held_key, direction) {
            (KeyHeldWithTheWheel::None, direction_of_the_wheel) => {
                let direction = match direction_of_the_wheel {
                    WheelDirection::TowardsTheUser => Direction::Forward,
                    WheelDirection::AwayFromTheUser => Direction::Back,
                };
                if self.visual_mode.is_some() {
                    self.turn_and_put_the_cursor_on_the_new_page(direction, PageCount(notches))
                } else {
                    self.turn(direction, PageCount(notches))
                }
            }
            (KeyHeldWithTheWheel::Control, WheelDirection::AwayFromTheUser) => {
                self.change_text_size(Pixels(self.text_size.0 + change_of_the_text_size))
            }
            (KeyHeldWithTheWheel::Control, WheelDirection::TowardsTheUser) => {
                self.change_text_size(Pixels(self.text_size.0 - change_of_the_text_size))
            }
        }
    }

    pub(crate) fn is_a_page_awaited(&self) -> bool {
        self.awaited_question.is_some()
    }

    fn turn(&mut self, direction: Direction, pages: PageCount) -> RequestsToTheWindow {
        if self.is_a_page_awaited() {
            return RequestsToTheWindow::default();
        }
        let start_of_the_shown_page = self
            .open_book
            .as_ref()
            .and_then(|open_book| open_book.shown.as_ref())
            .map(PageOfTheBook::start);
        match start_of_the_shown_page {
            Some(from) => self.ask(Question::PageSomePagesAway {
                from,
                pages,
                direction,
            }),
            None => RequestsToTheWindow::default(),
        }
    }

    fn ask(&mut self, question: Question) -> RequestsToTheWindow {
        let Some(open_book) = &mut self.open_book else {
            return RequestsToTheWindow::default();
        };
        let laid_out_book = &open_book.laid_out_book;
        let place_of_the_page = match &question {
            Question::PageOfThePlace => Answer::Ready(open_book.place),
            Question::PageHolding(place) => Answer::Ready(*place),
            Question::PageSomePagesAway {
                from,
                pages,
                direction,
            } => match laid_out_book.place_pages_away(*from, *pages, *direction) {
                Answer::Ready(place) if place == *from => return self.stay_on_the_place(),
                answer => answer,
            },
            Question::FirstPageSomeChaptersAway {
                from,
                chapters,
                direction,
            } => match laid_out_book.place_chapters_away(*from, *chapters, *direction) {
                Answer::Ready(place) if place.chapter == from.chapter => {
                    return self.stay_on_the_place();
                }
                Answer::Ready(place) => return self.jump_to_place(place),
                Answer::NotYet => Answer::NotYet,
            },
            Question::PlaceOfAnAnchor { chapter, anchor } => {
                match laid_out_book.place_of_anchor(*chapter, anchor) {
                    Answer::Ready(Some(place)) => return self.jump_to_place(place),
                    Answer::Ready(None) => {
                        self.show_that_the_link_has_no_target();
                        return self.stay_on_the_place();
                    }
                    Answer::NotYet => Answer::NotYet,
                }
            }
            Question::PlaceAt(percent) => match laid_out_book.chapter_lengths() {
                Answer::Ready(chapter_lengths) => {
                    let chapter_lengths = ChapterLengths(chapter_lengths);
                    let place = chapter_lengths.place_at(*percent);
                    open_book.chapter_lengths = Some(chapter_lengths);
                    return self.jump_to_place(place);
                }
                Answer::NotYet => Answer::NotYet,
            },
        };
        let page = match place_of_the_page {
            Answer::Ready(place) => laid_out_book.page_holding(place),
            Answer::NotYet => Answer::NotYet,
        };
        match page {
            Answer::Ready(Ok(page)) => self.show(page, &question),
            Answer::Ready(Err(EveryChapterIsEmpty)) => return self.leave_the_empty_book(),
            Answer::NotYet => self.awaited_question = Some(question),
        }
        RequestsToTheWindow::default()
    }

    fn stay_on_the_place(&mut self) -> RequestsToTheWindow {
        if let Some(visual_mode) = &mut self.visual_mode {
            visual_mode.stay_in_the_shown_chapter();
        }
        self.show_the_owed_page()
    }

    fn show_the_owed_page(&mut self) -> RequestsToTheWindow {
        match &self.open_book {
            Some(_) if self.is_the_page_of_the_place_owed => self.ask(Question::PageOfThePlace),
            _ => RequestsToTheWindow::default(),
        }
    }

    fn show(&mut self, page: PageOfTheBook, asked: &Question) {
        let Some(open_book) = &mut self.open_book else {
            return;
        };
        self.link_labels = None;
        self.behind_the_open_book_until_it_has_a_page = None;
        self.is_the_page_of_the_place_owed = false;
        self.drag = None;
        let is_the_place_on_the_page = match asked {
            Question::PageOfThePlace => open_book.place.chapter == page.chapter,
            Question::PageHolding(_)
            | Question::PageSomePagesAway { .. }
            | Question::FirstPageSomeChaptersAway { .. }
            | Question::PlaceOfAnAnchor { .. }
            | Question::PlaceAt(_) => false,
        };
        open_book.shown = Some(page);
        if !is_the_place_on_the_page {
            open_book.rest_on_the_shown_page();
        }
        if let Some(visual_mode) = &mut self.visual_mode {
            open_book.rest_the_cursor_of(visual_mode);
        }
    }

    fn resize(&mut self, window_size: WindowSize) -> RequestsToTheWindow {
        if self.window_size == Some(window_size) {
            return RequestsToTheWindow::default();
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

    fn change_text_size(&mut self, text_size: Pixels) -> RequestsToTheWindow {
        let text_size = Pixels(text_size.0.clamp(SMALLEST_TEXT_SIZE.0, LARGEST_TEXT_SIZE.0));
        if text_size == self.text_size {
            return RequestsToTheWindow::default();
        }
        self.text_size = text_size;
        self.is_text_size_or_theme_unsaved = true;
        self.lay_out_again()
    }

    fn switch_theme(&mut self) -> RequestsToTheWindow {
        self.theme = match self.theme {
            Theme::Dark => Theme::Light,
            Theme::Light => Theme::Dark,
        };
        self.is_text_size_or_theme_unsaved = true;
        RequestsToTheWindow::default()
    }

    fn lay_out_again(&mut self) -> RequestsToTheWindow {
        if let Some(visual_mode) = &mut self.visual_mode {
            visual_mode.stay_in_the_shown_chapter();
        }
        self.awaited_question = None;
        let Some(settings) = self.settings_of_the_layout() else {
            return RequestsToTheWindow::default();
        };
        let Some(open_book) = &self.open_book else {
            return RequestsToTheWindow::default();
        };
        open_book.laid_out_book.lay_out_for(settings);
        self.is_the_page_of_the_place_owed = true;
        if let Some(search) = self.search_mut() {
            search.keep_the_matches_until_the_book_is_searched_again();
        }
        self.take_the_chapter_lengths_when_ready();
        let response_to_the_page = self.ask(Question::PageOfThePlace);
        response_to_the_page.and(self.take_the_matches_so_far())
    }

    fn settings_of_the_layout(&self) -> Option<SettingsOfTheLayout> {
        let window_size = self.window_size?;
        Some(SettingsOfTheLayout {
            page: PageSettings {
                window_width: window_size.width,
                window_height: window_size.height,
                line_spacing: self.settings.line_spacing,
                vertical_margin_in_lines: self.settings.vertical_margin_in_lines,
            },
            text_size: self.text_size,
            column_width_in_characters: self.settings.column_width_in_characters,
            fonts: FontFamiliesOfThePage {
                reading: self.settings.reading_font.0.clone(),
                code: self.settings.code_font.0.clone(),
            },
        })
    }

    fn take_the_chapter_lengths_when_ready(&mut self) {
        if let Some(open_book) = &mut self.open_book
            && let Answer::Ready(chapter_lengths) = open_book.laid_out_book.chapter_lengths()
        {
            open_book.chapter_lengths = Some(ChapterLengths(chapter_lengths));
        }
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
}

#[cfg(test)]
mod tests;
