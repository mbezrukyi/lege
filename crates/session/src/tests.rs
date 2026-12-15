#[path = "../../../tests/test_book.rs"]
mod test_book;
#[path = "../../../tests/test_folder.rs"]
pub(crate) mod test_folder;

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant, SystemTime};

use layout::{FixedWidthMeasurer, Pixels};

use crate::saved_state::SavedState;
use crate::{
    ByHand, CommandBox, Event, Folders, FontFamiliesOfTheSystem, Key, KeyHeldWithTheWheel,
    KeysBoxRow, NotchCount, PieceOfWork, Response, Session, ShownBox, Signal, Start, Theme, Time,
    ViewChange, WheelDirection, WindowSize, WorkOfLaidOutBooks,
};

const FONT_FAMILY_OF_THE_SYSTEM: &str = "A Font Of The System";
const WINDOW: WindowSize = WindowSize {
    width: Pixels(900.0),
    height: Pixels(700.0),
};

struct WorkByHand {
    by_hand: Arc<ByHand>,
    is_signal_raised: Arc<AtomicBool>,
}

impl WorkByHand {
    fn for_laid_out_books() -> (WorkOfLaidOutBooks, WorkByHand) {
        let by_hand = Arc::new(ByHand::default());
        let is_signal_raised = Arc::new(AtomicBool::new(false));
        let raised = is_signal_raised.clone();
        let work_of_laid_out_books = WorkOfLaidOutBooks {
            measurers: Arc::new(|_| Box::new(FixedWidthMeasurer)),
            signal: Signal::raising(move || raised.store(true, Ordering::Relaxed)),
            workers: by_hand.clone(),
        };
        (
            work_of_laid_out_books,
            WorkByHand {
                by_hand,
                is_signal_raised,
            },
        )
    }

    fn do_the_next_piece(&self) -> PieceOfWork {
        self.by_hand.do_the_next_piece_of_work()
    }

    fn take_the_signal(&self) -> bool {
        self.is_signal_raised.swap(false, Ordering::Relaxed)
    }
}

struct Reader {
    session: Session,
    work: WorkByHand,
    book_path: PathBuf,
    data_folder: PathBuf,
    now: Time,
    wake_at: Option<Instant>,
}

fn response_that_asks_nothing() -> Response {
    Response {
        should_quit: false,
        should_toggle_fullscreen: false,
        wake_at: None,
        web_address_to_open: None,
        text_to_copy: None,
        view_change: ViewChange::Unchanged,
    }
}

fn time_of_the_test() -> Time {
    Time {
        monotonic: Instant::now(),
        wall_clock: SystemTime::now(),
    }
}

fn session_with_no_window(test_book_name: &str) -> Session {
    session_started_with(
        Start::Path(test_book::zipped(test_book_name)),
        &test_folder::empty(),
    )
}

fn config_folder_of(data_folder: &Path) -> PathBuf {
    data_folder.join("config")
}

fn write_config_file(data_folder: &Path, text: &str) {
    let config_folder = config_folder_of(data_folder);
    std::fs::create_dir_all(&config_folder).unwrap();
    std::fs::write(config_folder.join("config.toml"), text).unwrap();
}

fn session_started_at(start: Start, data_folder: &Path, now: Time) -> Session {
    session_and_its_work_started_at(start, data_folder, now).0
}

fn session_and_its_work_started_at(
    start: Start,
    data_folder: &Path,
    now: Time,
) -> (Session, WorkByHand) {
    let (work_of_laid_out_books, work) = WorkByHand::for_laid_out_books();
    let folders = Folders {
        data: data_folder.to_path_buf(),
        config: config_folder_of(data_folder),
    };
    let session = Session::start(
        start,
        &folders,
        FontFamiliesOfTheSystem(vec![FONT_FAMILY_OF_THE_SYSTEM.to_string()]),
        work_of_laid_out_books,
        now,
    );
    (session, work)
}

fn last_book(data_folder: &Path) -> Option<PathBuf> {
    SavedState::in_folder(data_folder)
        .last_book()
        .map(|book| book.path)
}

impl Reader {
    fn open() -> Reader {
        Reader::open_book("three-chapters")
    }

    fn open_book(test_book_name: &str) -> Reader {
        Reader::open_at(
            &test_book::zipped(test_book_name),
            &test_folder::empty(),
            time_of_the_test(),
        )
    }

    fn open_at(book_path: &Path, data_folder: &Path, now: Time) -> Reader {
        let (session, work) =
            session_and_its_work_started_at(Start::Path(book_path.to_path_buf()), data_folder, now);
        let mut reader = Reader {
            session,
            work,
            book_path: book_path.to_path_buf(),
            data_folder: data_folder.to_path_buf(),
            now,
            wake_at: None,
        };
        reader.send(Event::Resized(WINDOW));
        reader
    }

    fn start_again(&self) -> Reader {
        Reader::open_at(&self.book_path, &self.data_folder, self.now)
    }

    fn open_another_book(&self, book_path: &Path) -> Reader {
        Reader::open_at(book_path, &self.data_folder, self.now)
    }

    fn send(&mut self, event: Event) -> Response {
        let response = self.session.handle(event, self.now);
        self.finish_the_work_started_with(response)
    }

    fn finish_the_work_started_with(&mut self, mut response: Response) -> Response {
        self.wake_at = response.wake_at;
        loop {
            while self.work.do_the_next_piece() == PieceOfWork::Done {}
            if !self.work.take_the_signal() {
                break;
            }
            let response_to_the_signal = self
                .session
                .handle(Event::LaidOutBookHasSomethingNew, self.now);
            self.wake_at = response_to_the_signal.wake_at;
            if response_to_the_signal.text_to_copy.is_some() {
                response.text_to_copy = response_to_the_signal.text_to_copy;
            }
        }
        response
    }

    fn wait(&mut self, duration: Duration) {
        self.now.monotonic += duration;
        self.now.wall_clock += duration;
        if self
            .wake_at
            .is_some_and(|wake_at| wake_at <= self.now.monotonic)
        {
            self.send(Event::Wake);
        }
    }

    fn place(&self) -> content::Place {
        self.session.open_book.as_ref().unwrap().place
    }

    fn text_size(&self) -> Pixels {
        self.session.text_size
    }

    fn turn_the_wheel(&mut self, direction: WheelDirection, held_key: KeyHeldWithTheWheel) {
        self.send(Event::WheelTurned {
            direction,
            notches: NotchCount(1),
            held_key,
        });
    }

    fn press_key(&mut self, key: Key) -> Response {
        self.send(Event::Key(key))
    }

    fn command_box(&self) -> String {
        match self.session.view().command_box {
            Some(CommandBox::Command {
                typed,
                rest_of_the_name,
            }) => format!("{typed}[{rest_of_the_name}]"),
            Some(CommandBox::Error {
                typed: Some(typed),
                reason,
            }) => format!("{typed}, error: {reason}"),
            Some(CommandBox::Error {
                typed: None,
                reason,
            }) => format!("error: {reason}"),
            Some(CommandBox::Message { words }) => format!("message: {words}"),
            Some(CommandBox::Search {
                typed,
                number_of_the_current_match,
                match_count,
            }) => format!("{typed}, match {number_of_the_current_match} of {match_count}"),
            None => "closed".to_string(),
        }
    }

    fn pending_key_and_count(&self) -> Option<&str> {
        self.session.view().pending_key_and_count
    }

    fn press_control(&mut self, character: char) -> Response {
        self.send(Event::Key(Key::Control(character)))
    }

    fn run(&mut self, command: &str) -> Response {
        self.press(":");
        self.press(command);
        self.press_key(Key::Enter)
    }

    fn chapter(&self) -> usize {
        self.place().chapter.0
    }

    fn marks(&self) -> String {
        let marks = &self.session.open_book.as_ref().unwrap().saved_book.marks;
        marks.keys().map(|letter| letter.character()).collect()
    }

    fn press(&mut self, keys: &str) {
        for character in keys.chars() {
            self.send(Event::Key(Key::Character(character)));
        }
    }

    fn first_line(&self) -> String {
        self.lines().remove(0)
    }

    fn lines(&self) -> Vec<String> {
        let page = self.session.view().page.unwrap();
        page.lines
            .iter()
            .map(|line| {
                let words: Vec<&str> = line.words.iter().map(|word| word.text.as_str()).collect();
                words.join(" ")
            })
            .collect()
    }

    fn turn_to_the_page_that_starts_with(&mut self, first_line: &str) {
        let mut turned_pages = 0;
        while self.first_line() != first_line {
            self.press("j");
            turned_pages += 1;
            assert!(turned_pages < 50, "no page starts with {first_line}");
        }
    }
}

fn shown_rows_of_the_table_of_contents(reader: &Reader) -> Vec<String> {
    match reader.session.view().shown_box {
        Some(ShownBox::TableOfContents(table_of_contents)) => table_of_contents
            .shown_rows
            .iter()
            .map(|row| {
                let sign_of_the_selection = if row.is_selected { "> " } else { "" };
                format!("{sign_of_the_selection}{}", row.name)
            })
            .collect(),
        Some(
            ShownBox::Position(_)
            | ShownBox::RecentBooks(_)
            | ShownBox::FilePicker(_)
            | ShownBox::Keys(_),
        )
        | None => Vec::new(),
    }
}

#[test]
fn the_table_of_contents_shows_only_the_rows_that_fit_in_the_window() {
    let mut reader = Reader::open_book("nested-contents");
    reader.send(Event::Resized(WindowSize {
        width: Pixels(900.0),
        height: Pixels(150.0),
    }));
    reader.press("t");
    assert_eq!(
        shown_rows_of_the_table_of_contents(&reader),
        ["> Part One: Winter", "The Harbour", "The Crossing"]
    );
    reader.press("3j");
    assert_eq!(
        shown_rows_of_the_table_of_contents(&reader),
        ["The Harbour", "The Crossing", "> The Tide"]
    );
    reader.send(Event::Resized(WindowSize {
        width: Pixels(900.0),
        height: Pixels(50.0),
    }));
    assert_eq!(shown_rows_of_the_table_of_contents(&reader), ["> The Tide"]);
}

#[test]
fn the_position_box_has_no_percent_until_every_chapter_is_measured() {
    let mut session = session_with_no_window("nested-contents");
    let now = time_of_the_test();
    session.handle(Event::Resized(WINDOW), now);
    session.handle(Event::Key(Key::Control('g')), now);
    let Some(ShownBox::Position(position_box)) = session.view().shown_box else {
        panic!("the position box does not show");
    };
    assert_eq!(position_box.percent, None);
    let shares: Vec<f32> = position_box
        .book_strip
        .pieces
        .iter()
        .map(|piece| piece.share_of_the_book)
        .collect();
    assert_eq!(shares, [1.0 / 3.0, 1.0 / 3.0, 1.0 / 3.0]);
}

#[test]
fn a_chosen_entry_of_the_table_of_contents_is_a_jump() {
    let mut reader = Reader::open_book("nested-contents");
    reader.press("t2j");
    reader.press_key(Key::Enter);
    assert_eq!(reader.chapter(), 3);
    reader.press_control('o');
    assert_eq!(reader.chapter(), 0);
}

#[test]
fn a_session_shows_no_page_before_it_knows_the_window() {
    let session = session_with_no_window("three-chapters");
    assert!(session.view().page.is_none());
    assert_eq!(session.view().title, "Three Chapters");
}

#[test]
fn the_book_opens_at_its_first_page() {
    assert_eq!(Reader::open().first_line(), "The Harbour");
}

#[test]
fn j_and_k_turn_a_page_forward_and_back() {
    let mut reader = Reader::open();
    reader.press("j");
    let second_page = reader.first_line();
    assert_ne!(second_page, "The Harbour");
    reader.press("j");
    assert_ne!(reader.first_line(), second_page);
    reader.press("k");
    assert_eq!(reader.first_line(), second_page);
    reader.press("k");
    assert_eq!(reader.first_line(), "The Harbour");
}

#[test]
fn k_on_the_first_page_of_the_book_does_nothing() {
    let mut reader = Reader::open();
    reader.press("k");
    assert_eq!(reader.first_line(), "The Harbour");
}

#[test]
fn j_past_the_last_page_of_a_chapter_opens_the_next_chapter() {
    let mut reader = Reader::open();
    let mut pages_of_first_chapter = 0;
    let mut last_page_of_first_chapter = String::new();
    while reader.first_line() != "The Crossing" {
        last_page_of_first_chapter = reader.first_line();
        reader.press("j");
        pages_of_first_chapter += 1;
        assert!(pages_of_first_chapter < 50);
    }
    assert!(pages_of_first_chapter > 1);
    reader.press("k");
    assert_eq!(reader.first_line(), last_page_of_first_chapter);
    reader.press("j");
    assert_eq!(reader.first_line(), "The Crossing");
}

#[test]
fn j_on_the_last_page_of_the_book_does_nothing() {
    let mut reader = Reader::open();
    reader.press(&"j".repeat(60));
    let last_page = reader.first_line();
    reader.press("j");
    assert_eq!(reader.first_line(), last_page);
}

#[test]
fn q_and_a_closed_window_ask_to_quit() {
    let mut reader = Reader::open();
    assert!(!reader.send(Event::Key(Key::Character('j'))).should_quit);
    assert!(reader.send(Event::Key(Key::Character('q'))).should_quit);
    assert!(reader.send(Event::CloseRequested).should_quit);
}

#[test]
fn a_resize_keeps_the_text_that_was_at_the_top_of_the_page() {
    let mut reader = Reader::open();
    reader.press("jj");
    let start_before = reader.session.view().page.unwrap().start;
    reader.send(Event::Resized(WindowSize {
        width: Pixels(500.0),
        height: Pixels(400.0),
    }));
    assert!(reader.session.view().page.unwrap().start <= start_before);
    reader.press("j");
    assert!(reader.session.view().page.unwrap().start > start_before);
}

fn right_edge_of_the_widest_line(session: &Session) -> Pixels {
    let page = session.view().page.unwrap();
    page.lines
        .iter()
        .filter_map(|line| line.words.last())
        .map(|word| word.left + word.width)
        .fold(Pixels(0.0), |widest, right_edge| {
            Pixels(widest.0.max(right_edge.0))
        })
}

#[test]
fn a_second_change_of_the_window_replaces_the_first() {
    let now = time_of_the_test();
    let (mut session, work) = session_and_its_work_started_at(
        Start::Path(test_book::zipped("three-chapters")),
        &test_folder::empty(),
        now,
    );
    let narrow_window = WindowSize {
        width: Pixels(500.0),
        height: Pixels(400.0),
    };
    session.handle(Event::Resized(WINDOW), now);
    assert_eq!(work.do_the_next_piece(), PieceOfWork::Done);
    session.handle(Event::Resized(narrow_window), now);
    assert!(work.take_the_signal());
    session.handle(Event::LaidOutBookHasSomethingNew, now);
    assert!(session.view().page.is_none());
    assert_eq!(work.do_the_next_piece(), PieceOfWork::Done);
    assert!(work.take_the_signal());
    session.handle(Event::LaidOutBookHasSomethingNew, now);
    assert!(right_edge_of_the_widest_line(&session) <= narrow_window.width);
}

#[test]
fn the_old_page_stays_until_the_next_chapter_is_laid_out() {
    let now = time_of_the_test();
    let (mut session, work) = session_and_its_work_started_at(
        Start::Path(test_book::zipped("three-chapters")),
        &test_folder::empty(),
        now,
    );
    let lines = |session: &Session| session.view().page.map(|page| page.lines.clone());
    let chapter = |session: &Session| session.open_book.as_ref().unwrap().place.chapter.0;
    let turn = Event::Key(Key::Character('j'));
    session.handle(Event::Resized(WINDOW), now);
    assert!(session.view().page.is_none());
    assert_eq!(work.do_the_next_piece(), PieceOfWork::Done);
    assert!(work.take_the_signal());
    session.handle(Event::LaidOutBookHasSomethingNew, now);
    assert!(session.view().page.is_some());
    let mut page_before_the_turn = None;
    while lines(&session) != page_before_the_turn {
        page_before_the_turn = lines(&session);
        session.handle(Event::Key(Key::Character('j')), now);
    }
    session.handle(turn, now);
    assert_eq!(chapter(&session), 0);
    assert!(!work.take_the_signal());
    assert_eq!(work.do_the_next_piece(), PieceOfWork::Done);
    assert!(work.take_the_signal());
    assert_eq!(lines(&session), page_before_the_turn);
    session.handle(Event::LaidOutBookHasSomethingNew, now);
    assert_ne!(lines(&session), page_before_the_turn);
    assert_eq!(chapter(&session), 1);
    assert_eq!(
        session
            .open_book
            .as_ref()
            .unwrap()
            .place
            .characters_from_chapter_start,
        content::CharacterCount(0)
    );
}

#[test]
fn a_chapter_that_cannot_be_read_is_one_page_that_says_so() {
    let mut reader = Reader::open_book("code-tables-pictures");
    reader.turn_to_the_page_that_starts_with("The Log");
    reader.turn_to_the_page_that_starts_with("this chapter cannot be read");
    assert_eq!(reader.lines().len(), 1);
    let chapter_start = reader.session.view().page.unwrap().start;
    assert_eq!(chapter_start.0, 0);
    reader.press("j");
    assert_ne!(reader.first_line(), "this chapter cannot be read");
    reader.press("k");
    assert_eq!(reader.first_line(), "this chapter cannot be read");
    reader.press("k");
    assert_ne!(reader.first_line(), "this chapter cannot be read");
}

#[test]
fn the_bytes_of_a_picture_of_the_page_come_from_the_session() {
    let reader = Reader::open_book("code-tables-pictures");
    let page = reader.session.view().page.unwrap();
    let bytes = reader
        .session
        .pictures()
        .unwrap()
        .bytes_of(&page.pictures[0].href);
    assert!(bytes.is_some_and(|bytes| bytes.starts_with(b"\x89PNG")));
}

const NARROW_WINDOW: WindowSize = WindowSize {
    width: Pixels(300.0),
    height: Pixels(700.0),
};

fn text_of_every_page(reader: &mut Reader) -> String {
    let mut text = reader.lines().join(" ");
    loop {
        let start = reader.session.view().page.unwrap().start;
        reader.press("j");
        if reader.session.view().page.unwrap().start == start {
            return text;
        }
        text.push(' ');
        text.push_str(&reader.lines().join(" "));
    }
}

#[test]
fn text_that_the_book_hides_is_not_on_the_page() {
    let mut reader = Reader::open_book("css-short-list");
    let text = text_of_every_page(&mut reader);
    assert!(text.contains("The chart of flags"));
    assert!(text.contains("ALL IS WELL"));
    assert!(!text.contains("Check this against"));
    assert!(!text.contains("Nobody reads this"));
    assert!(!text.contains("urgently"));
    assert!(text.contains("they say"));
}

#[test]
fn an_element_that_starts_a_new_page_is_at_the_top_of_a_page() {
    let mut reader = Reader::open_book("css-short-list");
    assert_eq!(reader.first_line(), "The Signal Book");
    reader.press("j");
    assert_eq!(
        reader.first_line(),
        "The second book of signals begins here."
    );
    reader.press("j");
    assert_eq!(reader.first_line(), "Night Signals");
}

#[test]
fn the_styles_are_worked_out_again_when_the_column_changes() {
    let mut reader = Reader::open_book("css-short-list");
    let wide = reader.lines().join(" ");
    assert!(wide.contains("the long table of signals"));
    assert!(!wide.contains("the short table"));
    reader.send(Event::Resized(NARROW_WINDOW));
    let narrow = text_of_every_page(&mut reader);
    assert!(narrow.contains("the short table"));
    assert!(!narrow.contains("the long table of signals"));
}

const SIDE_MARGIN_OF_A_SHRUNK_COLUMN: f32 = 18.0;
const LARGEST_ROUNDING_OF_A_FULL_LINE: f32 = 0.01;

fn window_with_a_column_of(column_width: f32) -> WindowSize {
    WindowSize {
        width: Pixels(column_width + 2.0 * SIDE_MARGIN_OF_A_SHRUNK_COLUMN),
        height: Pixels(700.0),
    }
}

fn edges_of_the_lines(reader: &Reader) -> (f32, f32) {
    let page = reader.session.view().page.unwrap();
    let words = || page.lines.iter().flat_map(|line| &line.words);
    (
        words().map(|word| word.left.0).fold(f32::MAX, f32::min),
        words()
            .map(|word| (word.left + word.width).0)
            .fold(0.0, f32::max),
    )
}

#[test]
fn the_styles_and_the_lines_of_a_page_are_for_the_same_column() {
    let widest_column_of_the_narrow_rule = 400.0;
    let narrowest_column_of_the_wide_rule = 401.0;
    for (column_width, shown, hidden) in [
        (
            widest_column_of_the_narrow_rule,
            "A narrow column shows",
            "A wide column shows",
        ),
        (
            narrowest_column_of_the_wide_rule,
            "A wide column shows",
            "A narrow column shows",
        ),
    ] {
        let mut reader = Reader::open_book("css-short-list");
        reader.send(Event::Resized(window_with_a_column_of(column_width)));
        let (leftmost, rightmost) = edges_of_the_lines(&reader);
        assert_eq!(leftmost, SIDE_MARGIN_OF_A_SHRUNK_COLUMN);
        let gap_at_the_end = SIDE_MARGIN_OF_A_SHRUNK_COLUMN + column_width - rightmost;
        assert!(
            gap_at_the_end.abs() <= LARGEST_ROUNDING_OF_A_FULL_LINE,
            "the lines end {gap_at_the_end} before the column of {column_width}"
        );
        let text = text_of_every_page(&mut reader);
        assert!(text.contains(shown));
        assert!(!text.contains(hidden));
    }
}

const SHORTER_THAN_THE_WAIT_BEFORE_A_WRITE: Duration = Duration::from_millis(900);
const REST_OF_THE_WAIT_BEFORE_A_WRITE: Duration = Duration::from_millis(100);
const LONG_ENOUGH_TO_TELL_TWO_READINGS_APART: Duration = Duration::from_secs(5);
const MORE_TURNS_THAN_ANY_TEST_BOOK_HAS_PAGES: usize = 60;

#[test]
fn the_place_survives_a_restart() {
    let mut reader = Reader::open();
    reader.press("jj");
    let third_page = reader.first_line();
    reader.press("q");
    assert_eq!(reader.start_again().first_line(), third_page);
}

#[test]
fn the_place_in_a_later_chapter_survives_a_restart() {
    let mut reader = Reader::open();
    reader.turn_to_the_page_that_starts_with("The Crossing");
    reader.press("j");
    let page_in_second_chapter = reader.first_line();
    reader.send(Event::CloseRequested);
    assert_eq!(reader.start_again().first_line(), page_in_second_chapter);
}

#[test]
fn the_place_is_written_a_second_after_the_last_key() {
    let mut reader = Reader::open();
    reader.press("j");
    reader.wait(SHORTER_THAN_THE_WAIT_BEFORE_A_WRITE);
    reader.press("j");
    let third_page = reader.first_line();
    reader.wait(SHORTER_THAN_THE_WAIT_BEFORE_A_WRITE);
    assert_eq!(reader.start_again().first_line(), "The Harbour");
    reader.wait(REST_OF_THE_WAIT_BEFORE_A_WRITE);
    assert_eq!(reader.start_again().first_line(), third_page);
}

#[test]
fn a_session_asks_for_no_wake_when_nothing_is_unsaved() {
    let mut reader = Reader::open();
    assert!(reader.wake_at.is_none());
    reader.press("j");
    assert!(reader.wake_at.is_some());
    reader.wait(SHORTER_THAN_THE_WAIT_BEFORE_A_WRITE + REST_OF_THE_WAIT_BEFORE_A_WRITE);
    assert!(reader.wake_at.is_none());
}

#[test]
fn a_new_text_size_keeps_the_place() {
    let mut reader = Reader::open();
    reader.press("jj");
    let place = reader.place();
    let lines_before = reader.lines().len();
    reader.press("++++");
    assert_eq!(reader.place(), place);
    assert!(reader.session.view().page.unwrap().start <= place.characters_from_chapter_start);
    assert!(reader.lines().len() < lines_before);
    reader.press("----");
    assert_eq!(
        reader.session.view().page.unwrap().start,
        place.characters_from_chapter_start
    );
}

#[test]
fn plus_and_minus_change_the_text_size_for_all_books() {
    let mut reader = Reader::open();
    assert_eq!(reader.text_size(), Pixels(18.0));
    reader.press("++");
    assert_eq!(reader.text_size(), Pixels(22.0));
    reader.press("-");
    assert_eq!(reader.text_size(), Pixels(20.0));
    reader.press("q");
    let other_book = reader.open_another_book(&test_book::zipped("page-structure"));
    assert_eq!(other_book.text_size(), Pixels(20.0));
}

#[test]
fn the_text_size_stops_at_its_smallest_and_its_largest() {
    let mut reader = Reader::open();
    reader.press(&"-".repeat(30));
    assert_eq!(reader.text_size(), Pixels(10.0));
    reader.press(&"+".repeat(100));
    assert_eq!(reader.text_size(), Pixels(40.0));
}

#[test]
fn ctrl_r_switches_the_theme_for_all_books() {
    let mut reader = Reader::open();
    assert_eq!(reader.session.view().theme, Theme::Dark);
    reader.send(Event::Key(Key::Control('r')));
    assert_eq!(reader.session.view().theme, Theme::Light);
    reader.wait(SHORTER_THAN_THE_WAIT_BEFORE_A_WRITE + REST_OF_THE_WAIT_BEFORE_A_WRITE);
    let other_book = reader.open_another_book(&test_book::zipped("page-structure"));
    assert_eq!(other_book.session.view().theme, Theme::Light);
    reader.send(Event::Key(Key::Control('r')));
    assert_eq!(reader.session.view().theme, Theme::Dark);
}

#[test]
fn a_renamed_file_keeps_its_place() {
    let mut reader = Reader::open();
    reader.press("jj");
    let third_page = reader.first_line();
    reader.press("q");
    let new_path = reader.book_path.with_extension("renamed.epub");
    std::fs::rename(&reader.book_path, &new_path).unwrap();
    assert_eq!(reader.open_another_book(&new_path).first_line(), third_page);
}

#[test]
fn a_copy_beside_the_original_is_a_new_book() {
    let mut reader = Reader::open();
    reader.press("jj");
    let third_page = reader.first_line();
    reader.press("q");
    let path_of_copy = reader.book_path.with_extension("copy.epub");
    std::fs::copy(&reader.book_path, &path_of_copy).unwrap();
    let mut copy = reader.open_another_book(&path_of_copy);
    assert_eq!(copy.first_line(), "The Harbour");
    copy.press("jq");
    assert_eq!(reader.start_again().first_line(), third_page);
}

#[test]
fn a_book_opened_through_a_link_is_the_same_book() {
    let mut reader = Reader::open();
    reader.press("jj");
    let third_page = reader.first_line();
    reader.press("q");
    let link = reader.data_folder.join("link-to-the-book.epub");
    std::os::unix::fs::symlink(&reader.book_path, &link).unwrap();
    assert_eq!(reader.open_another_book(&link).first_line(), third_page);
}

#[test]
fn a_place_past_the_end_of_a_changed_file_lands_on_the_last_page() {
    let mut last_page_of_shorter_book = Reader::open_book("page-structure");
    last_page_of_shorter_book.press(&"j".repeat(MORE_TURNS_THAN_ANY_TEST_BOOK_HAS_PAGES));
    let mut reader = Reader::open();
    reader.press(&"j".repeat(MORE_TURNS_THAN_ANY_TEST_BOOK_HAS_PAGES));
    reader.press("q");
    std::fs::copy(&last_page_of_shorter_book.book_path, &reader.book_path).unwrap();
    assert_eq!(
        reader.start_again().lines(),
        last_page_of_shorter_book.lines()
    );
}

#[test]
fn the_last_book_is_the_book_read_most_recently() {
    let mut first = Reader::open();
    assert_eq!(last_book(&first.data_folder), Some(first.book_path.clone()));
    first.wait(LONG_ENOUGH_TO_TELL_TWO_READINGS_APART);
    let mut second = first.open_another_book(&test_book::zipped("page-structure"));
    assert_eq!(
        last_book(&first.data_folder),
        Some(second.book_path.clone())
    );
    second.wait(LONG_ENOUGH_TO_TELL_TWO_READINGS_APART);
    first.now = second.now;
    first.press("j");
    assert_eq!(
        last_book(&first.data_folder),
        Some(second.book_path.clone())
    );
    first.press("q");
    assert_eq!(last_book(&first.data_folder), Some(first.book_path.clone()));
}

#[test]
fn there_is_no_last_book_before_any_book_was_opened() {
    assert_eq!(last_book(&test_folder::empty()), None);
}

fn smallest_text_size_on_the_page(session: &Session) -> Pixels {
    let page = session.view().page.unwrap();
    let sizes = page
        .lines
        .iter()
        .flat_map(|line| &line.words)
        .map(|word| word.style.size.0);
    Pixels(sizes.fold(f32::INFINITY, f32::min))
}

#[test]
fn a_held_plus_keeps_the_old_page_and_then_shows_the_newest_text_size() {
    let mut reader = Reader::open();
    let now = reader.now;
    for _ in 0..3 {
        reader.session.handle(Event::Key(Key::Character('+')), now);
    }
    assert_eq!(
        smallest_text_size_on_the_page(&reader.session),
        Pixels(18.0)
    );
    reader.finish_the_work_started_with(response_that_asks_nothing());
    assert_eq!(
        smallest_text_size_on_the_page(&reader.session),
        Pixels(24.0)
    );
}

fn error_in_the_command_box(session: &Session) -> Option<&str> {
    match session.view().command_box {
        Some(CommandBox::Error {
            typed: None,
            reason,
        }) => Some(reason),
        _ => None,
    }
}

fn session_started_with(start: Start, data_folder: &Path) -> Session {
    session_started_at(start, data_folder, time_of_the_test())
}

#[test]
fn with_no_last_book_the_empty_window_shows_its_four_hints_and_no_error() {
    let session = session_started_with(Start::LastBook, &test_folder::empty());
    let view = session.view();
    let hints: Vec<(&str, &str)> = view
        .hints_of_the_empty_window
        .unwrap()
        .iter()
        .map(|hint| (hint.key, hint.what_the_key_does))
        .collect();
    assert_eq!(
        hints,
        [
            ("o", "open a file"),
            (":", "type a command"),
            ("q", "quit"),
            ("?", "show the keys"),
        ]
    );
    assert_eq!(view.title, "lege");
    assert!(view.page.is_none());
    assert_eq!(error_in_the_command_box(&session), None);
}

#[test]
fn an_open_book_shows_no_hints() {
    let session = session_with_no_window("three-chapters");
    assert!(session.view().hints_of_the_empty_window.is_none());
    assert_eq!(error_in_the_command_box(&session), None);
}

#[test]
fn a_path_that_does_not_exist_gives_the_empty_window_with_no_such_file() {
    let data_folder = test_folder::empty();
    let missing = data_folder.join("missing.epub");
    let session = session_started_with(Start::Path(missing), &data_folder);
    assert!(session.view().hints_of_the_empty_window.is_some());
    assert_eq!(error_in_the_command_box(&session), Some("no such file"));
}

#[test]
fn a_folder_gives_the_empty_window_with_no_error() {
    let data_folder = test_folder::empty();
    let session = session_started_with(Start::Path(data_folder.clone()), &data_folder);
    assert!(session.view().hints_of_the_empty_window.is_some());
    assert_eq!(error_in_the_command_box(&session), None);
}

#[test]
fn a_book_that_does_not_open_gives_its_words_and_never_enters_the_saved_state() {
    let not_an_epub = test_folder::empty().join("notes.txt");
    std::fs::write(&not_an_epub, "notes").unwrap();
    let with_no_permission = test_book::zipped("three-chapters");
    {
        use std::os::unix::fs::PermissionsExt;
        let no_permission = std::fs::Permissions::from_mode(0o000);
        std::fs::set_permissions(&with_no_permission, no_permission).unwrap();
    }
    let cases = [
        (not_an_epub, "lege opens only EPUB books"),
        (test_book::zipped("no-container"), "the book is damaged"),
        (
            test_book::zipped("no-chapter-can-be-read"),
            "the book is damaged",
        ),
        (
            test_book::zipped("locked-by-drm"),
            "the book is locked by DRM",
        ),
        (with_no_permission, "the file cannot be read"),
    ];
    for (path, words) in cases {
        let data_folder = test_folder::empty();
        let mut session = session_started_with(Start::Path(path.clone()), &data_folder);
        assert_eq!(error_in_the_command_box(&session), Some(words), "{path:?}");
        assert!(session.view().hints_of_the_empty_window.is_some());
        session.handle(Event::Key(Key::Character('q')), time_of_the_test());
        assert_eq!(last_book(&data_folder), None, "{path:?}");
        assert!(!data_folder.join("books").exists(), "{path:?}");
    }
}

#[test]
fn a_book_with_obfuscated_fonts_opens_with_no_error() {
    let session = session_with_no_window("obfuscated-font-and-locked-picture");
    assert!(session.view().hints_of_the_empty_window.is_none());
    assert_eq!(error_in_the_command_box(&session), None);
}

#[test]
fn a_last_book_that_was_deleted_starts_on_recent_books_with_no_error() {
    let mut reader = Reader::open();
    reader.press("q");
    std::fs::remove_file(&reader.book_path).unwrap();
    let session = session_started_with(Start::LastBook, &reader.data_folder);
    assert!(matches!(
        session.view().shown_box,
        Some(ShownBox::RecentBooks(_))
    ));
    assert_eq!(error_in_the_command_box(&session), None);
    assert_eq!(last_book(&reader.data_folder), Some(reader.book_path));
}

#[test]
fn with_no_argument_the_last_book_opens() {
    let mut reader = Reader::open();
    reader.press("q");
    let session = session_started_with(Start::LastBook, &reader.data_folder);
    assert_eq!(session.view().title, "Three Chapters");
}

#[test]
fn an_error_goes_away_on_the_next_key_and_the_empty_window_stays() {
    let data_folder = test_folder::empty();
    let missing = data_folder.join("missing.epub");
    let mut session = session_started_with(Start::Path(missing), &data_folder);
    let response = session.handle(Event::Key(Key::Character('j')), time_of_the_test());
    assert!(!response.should_quit);
    assert_eq!(error_in_the_command_box(&session), None);
    assert!(session.view().hints_of_the_empty_window.is_some());
}

#[test]
fn the_theme_switches_in_the_empty_window_and_q_quits_and_saves_it() {
    let data_folder = test_folder::empty();
    let mut session = session_started_with(Start::LastBook, &data_folder);
    session.handle(Event::Resized(WINDOW), time_of_the_test());
    session.handle(Event::Key(Key::Control('r')), time_of_the_test());
    assert_eq!(session.view().theme, Theme::Light);
    let response = session.handle(Event::Key(Key::Character('q')), time_of_the_test());
    assert!(response.should_quit);
    let started_again = session_started_with(Start::LastBook, &data_folder);
    assert_eq!(started_again.view().theme, Theme::Light);
}

#[test]
fn the_names_of_the_commands_are_in_alphabetical_order() {
    let names: Vec<&str> = crate::command::COMMANDS_IN_ALPHABETICAL_ORDER
        .iter()
        .map(|named| named.name)
        .collect();
    assert!(names.is_sorted(), "{names:?}");
}

#[test]
fn a_colon_opens_the_command_box_with_no_grey_part() {
    let mut reader = Reader::open();
    reader.press(":");
    assert_eq!(reader.command_box(), ":[]");
}

#[test]
fn the_rest_of_the_name_is_the_first_match_in_alphabetical_order() {
    let mut reader = Reader::open();
    reader.press(":s");
    assert_eq!(reader.command_box(), ":s[earch]");
    reader.press("t");
    assert_eq!(reader.command_box(), ":st[art]");
}

#[test]
fn tab_walks_the_matches_and_comes_back_to_the_first() {
    let mut reader = Reader::open();
    reader.press(":s");
    reader.press_key(Key::Tab);
    assert_eq!(reader.command_box(), ":s[maller]");
    reader.press_key(Key::Tab);
    assert_eq!(reader.command_box(), ":s[tart]");
    reader.press_key(Key::Tab);
    assert_eq!(reader.command_box(), ":s[earch]");
}

#[test]
fn tab_with_nothing_typed_walks_every_command() {
    let mut reader = Reader::open();
    reader.press(":");
    let mut walked = Vec::new();
    for _ in 0..30 {
        reader.press_key(Key::Tab);
        walked.push(reader.command_box());
    }
    assert_eq!(
        walked,
        [
            ":[back]",
            ":[contents]",
            ":[delmarks]",
            ":[end]",
            ":[forward]",
            ":[fullscreen]",
            ":[jump]",
            ":[keys]",
            ":[larger]",
            ":[links]",
            ":[mark]",
            ":[next-chapter]",
            ":[next-match]",
            ":[next-page]",
            ":[open]",
            ":[percent]",
            ":[position]",
            ":[previous-chapter]",
            ":[previous-match]",
            ":[previous-page]",
            ":[quit]",
            ":[recent]",
            ":[reload]",
            ":[return]",
            ":[search]",
            ":[smaller]",
            ":[start]",
            ":[theme]",
            ":[visual]",
            ":[back]",
        ]
    );
}

#[test]
fn a_typed_character_starts_the_walk_again() {
    let mut reader = Reader::open();
    reader.press(":s");
    reader.press_key(Key::Tab);
    reader.press_key(Key::Backspace);
    reader.press("s");
    assert_eq!(reader.command_box(), ":s[earch]");
}

#[test]
fn enter_runs_what_the_command_box_shows_with_its_grey_part() {
    let mut reader = Reader::open();
    reader.press(":q");
    assert_eq!(reader.command_box(), ":q[uit]");
    let response = reader.press_key(Key::Enter);
    assert!(response.should_quit);
}

#[test]
fn enter_after_tab_runs_the_match_that_tab_walked_to() {
    let mut reader = Reader::open();
    reader.press("j:s");
    reader.press_key(Key::Tab);
    reader.press_key(Key::Tab);
    assert_eq!(reader.command_box(), ":s[tart]");
    reader.press_key(Key::Enter);
    assert_eq!(reader.command_box(), "closed");
    assert_eq!(reader.text_size(), Pixels(18.0));
    assert_eq!(reader.first_line(), "The Harbour");
}

#[test]
fn every_command_runs_by_its_one_name() {
    let mut reader = Reader::open();
    let run = |reader: &mut Reader, name: &str| {
        reader.press(":");
        reader.press(name);
        reader.press_key(Key::Enter)
    };
    run(&mut reader, "next-page");
    let second_page = reader.first_line();
    assert_ne!(second_page, "The Harbour");
    run(&mut reader, "previous-page");
    assert_eq!(reader.first_line(), "The Harbour");
    run(&mut reader, "end");
    let last_page = reader.first_line();
    reader.press("j");
    assert_eq!(reader.first_line(), last_page);
    run(&mut reader, "start");
    assert_eq!(reader.first_line(), "The Harbour");
    run(&mut reader, "larger");
    assert_eq!(reader.text_size(), Pixels(20.0));
    run(&mut reader, "smaller");
    assert_eq!(reader.text_size(), Pixels(18.0));
    run(&mut reader, "theme");
    assert_eq!(reader.session.view().theme, Theme::Light);
    assert!(run(&mut reader, "quit").should_quit);
}

#[test]
fn a_name_that_fits_no_command_shows_no_grey_part_and_enter_shows_an_error() {
    let mut reader = Reader::open();
    reader.press(":qiut");
    assert_eq!(reader.command_box(), ":qiut[]");
    let response = reader.press_key(Key::Enter);
    assert!(!response.should_quit);
    assert_eq!(reader.command_box(), ":qiut, error: no such command");
}

#[test]
fn an_error_of_a_command_goes_away_on_the_next_key_which_also_acts() {
    let mut reader = Reader::open();
    reader.press(":qiut");
    reader.press_key(Key::Enter);
    reader.press("j");
    assert_eq!(reader.command_box(), "closed");
    assert_ne!(reader.first_line(), "The Harbour");
}

#[test]
fn an_argument_for_a_command_that_takes_none_is_an_error() {
    let mut reader = Reader::open();
    reader.press(":quit now");
    assert_eq!(reader.command_box(), ":quit now[]");
    let response = reader.press_key(Key::Enter);
    assert!(!response.should_quit);
    assert_eq!(
        reader.command_box(),
        ":quit now, error: the command takes no argument"
    );
}

#[test]
fn enter_with_nothing_typed_closes_the_command_box() {
    let mut reader = Reader::open();
    reader.press(":");
    reader.press_key(Key::Enter);
    assert_eq!(reader.command_box(), "closed");
}

#[test]
fn escape_closes_the_command_box_and_runs_nothing() {
    let mut reader = Reader::open();
    reader.press(":quit");
    let response = reader.press_key(Key::Escape);
    assert!(!response.should_quit);
    assert_eq!(reader.command_box(), "closed");
}

#[test]
fn backspace_deletes_a_character_and_then_closes_the_command_box() {
    let mut reader = Reader::open();
    reader.press(":th");
    reader.press_key(Key::Backspace);
    assert_eq!(reader.command_box(), ":t[heme]");
    reader.press_key(Key::Backspace);
    assert_eq!(reader.command_box(), ":[]");
    reader.press_key(Key::Backspace);
    assert_eq!(reader.command_box(), "closed");
}

#[test]
fn the_keys_of_normal_mode_are_text_inside_the_command_box() {
    let mut reader = Reader::open();
    reader.press(":jq5");
    assert_eq!(reader.command_box(), ":jq5[]");
    assert_eq!(reader.first_line(), "The Harbour");
    assert_eq!(reader.pending_key_and_count(), None);
}

#[test]
fn the_command_box_works_in_the_empty_window() {
    let data_folder = test_folder::empty();
    let mut session = session_started_with(Start::LastBook, &data_folder);
    for key in [
        Key::Character(':'),
        Key::Character('t'),
        Key::Enter,
        Key::Character(':'),
        Key::Character('e'),
        Key::Enter,
    ] {
        session.handle(Event::Key(key), time_of_the_test());
    }
    assert_eq!(session.view().theme, Theme::Light);
    assert!(session.view().command_box.is_none());
}

#[test]
fn a_count_shows_as_a_pending_key_and_repeats_a_page_turn() {
    let mut reader = Reader::open();
    reader.press("jjj");
    let fourth_page = reader.first_line();
    reader.press("kkk");
    reader.press("3");
    assert_eq!(reader.pending_key_and_count(), Some("3"));
    reader.press("j");
    assert_eq!(reader.pending_key_and_count(), None);
    assert_eq!(reader.first_line(), fourth_page);
    reader.press("3k");
    assert_eq!(reader.first_line(), "The Harbour");
}

#[test]
fn a_count_of_several_digits_holds_a_zero() {
    let mut reader = Reader::open();
    reader.press("0");
    assert_eq!(reader.pending_key_and_count(), None);
    reader.press("10");
    assert_eq!(reader.pending_key_and_count(), Some("10"));
}

#[test]
fn a_count_turns_pages_across_chapters() {
    let mut counted = Reader::open();
    let mut one_by_one = Reader::open();
    for pages in [7, 12, 25] {
        counted.press(&format!("{pages}j"));
        one_by_one.press(&"j".repeat(pages));
        assert_eq!(counted.place(), one_by_one.place(), "{pages} pages forward");
    }
    for pages in [9, 14, 30] {
        counted.press(&format!("{pages}k"));
        one_by_one.press(&"k".repeat(pages));
        assert_eq!(counted.place(), one_by_one.place(), "{pages} pages back");
    }
    assert_eq!(counted.first_line(), "The Harbour");
}

#[test]
fn a_count_past_the_end_of_the_book_stops_on_its_last_page() {
    let mut reader = Reader::open();
    reader.press("G");
    let last_page = reader.first_line();
    reader.press("gg");
    reader.press("99999j");
    assert_eq!(reader.first_line(), last_page);
    reader.press("99999k");
    assert_eq!(reader.first_line(), "The Harbour");
}

#[test]
fn a_pending_key_shows_until_its_second_key() {
    let mut reader = Reader::open();
    reader.press("jj");
    reader.press("g");
    assert_eq!(reader.pending_key_and_count(), Some("g"));
    assert_ne!(reader.first_line(), "The Harbour");
    reader.press("g");
    assert_eq!(reader.pending_key_and_count(), None);
    assert_eq!(reader.first_line(), "The Harbour");
}

#[test]
fn a_count_shows_before_a_pending_key() {
    let mut reader = Reader::open();
    reader.press("12g");
    assert_eq!(reader.pending_key_and_count(), Some("12g"));
}

#[test]
fn escape_clears_a_pending_key_and_a_count() {
    let mut reader = Reader::open();
    reader.press("5g");
    reader.press_key(Key::Escape);
    assert_eq!(reader.pending_key_and_count(), None);
    reader.press("j");
    let second_page = reader.first_line();
    reader.press("k5");
    reader.press_key(Key::Escape);
    reader.press("j");
    assert_eq!(reader.first_line(), second_page);
}

#[test]
fn a_second_key_that_fits_nothing_drops_both_keys_and_does_nothing() {
    let mut reader = Reader::open();
    reader.press("j");
    let second_page = reader.first_line();
    reader.press("gj");
    assert_eq!(reader.pending_key_and_count(), None);
    assert_eq!(reader.first_line(), second_page);
    assert_eq!(reader.command_box(), "closed");
}

#[test]
fn a_key_that_fits_nothing_drops_the_count() {
    let mut reader = Reader::open();
    reader.press("5x");
    assert_eq!(reader.pending_key_and_count(), None);
    reader.press("j");
    let second_page = reader.first_line();
    reader.press("kj");
    assert_eq!(reader.first_line(), second_page);
}

#[test]
fn gg_and_capital_g_go_to_the_start_and_the_end_of_the_book() {
    let mut reader = Reader::open();
    reader.press("G");
    let last_page = reader.first_line();
    assert_ne!(last_page, "The Harbour");
    reader.press("j");
    assert_eq!(reader.first_line(), last_page);
    let place_at_the_end = reader.place();
    assert_eq!(place_at_the_end.chapter, content::ChapterIndex(2));
    reader.wait(Duration::from_secs(1));
    assert_eq!(reader.start_again().place(), place_at_the_end);
    reader.press("gg");
    assert_eq!(reader.first_line(), "The Harbour");
}

#[test]
fn double_brackets_go_to_the_first_page_of_the_next_and_the_previous_chapter() {
    let mut reader = Reader::open();
    reader.press("j]]");
    assert_eq!(reader.first_line(), "The Crossing");
    reader.press("]]");
    assert_eq!(reader.first_line(), "The Island");
    reader.press("[[");
    assert_eq!(reader.first_line(), "The Crossing");
    reader.press("j");
    let second_page_of_the_crossing = reader.first_line();
    reader.press("[[");
    assert_eq!(reader.first_line(), "The Harbour");
    reader.press_control('o');
    assert_eq!(reader.first_line(), second_page_of_the_crossing);
}

#[test]
fn double_brackets_do_nothing_where_no_chapter_follows() {
    let mut reader = Reader::open();
    reader.press("j");
    let second_page = reader.first_line();
    reader.press("[[");
    assert_eq!(reader.first_line(), second_page);
    reader.press("G");
    let last_page = reader.first_line();
    reader.press("]]");
    assert_eq!(reader.first_line(), last_page);
    reader.press_control('o');
    assert_eq!(reader.first_line(), second_page);
}

#[test]
fn a_count_before_double_brackets_counts_chapters_and_stops_at_the_last() {
    let mut reader = Reader::open();
    reader.press("2]]");
    assert_eq!(reader.first_line(), "The Island");
    reader.press("2[[");
    assert_eq!(reader.first_line(), "The Harbour");
    reader.press("9]]");
    assert_eq!(reader.first_line(), "The Island");
    reader.press("9[[");
    assert_eq!(reader.first_line(), "The Harbour");
}

#[test]
fn a_count_before_gg_or_capital_g_does_nothing() {
    let mut reader = Reader::open();
    reader.press("j");
    let second_page = reader.first_line();
    reader.press("3G");
    assert_eq!(reader.first_line(), second_page);
    reader.press("3gg");
    assert_eq!(reader.first_line(), second_page);
    assert_eq!(reader.pending_key_and_count(), None);
}

#[test]
fn every_jump_goes_into_the_jump_list_and_ctrl_o_and_ctrl_i_go_through_it() {
    let mut reader = Reader::open();
    reader.press("j");
    let second_page = reader.first_line();
    reader.press("maj");
    let mut places = vec![reader.place()];
    for jump in ["G", "gg", "]]", "50%", "90%", "'a"] {
        reader.press(jump);
        assert!(!places.contains(&reader.place()), "{jump} went nowhere new");
        places.push(reader.place());
    }
    assert_eq!(reader.first_line(), second_page);
    for place in places.iter().rev().skip(1) {
        reader.press_control('o');
        assert_eq!(reader.place(), *place);
    }
    reader.press_control('o');
    assert_eq!(reader.place(), places[0]);
    for place in places.iter().skip(1) {
        reader.press_control('i');
        assert_eq!(reader.place(), *place);
    }
    reader.press_control('i');
    assert_eq!(reader.place(), places[places.len() - 1]);
}

#[test]
fn a_jump_rests_on_the_start_of_the_page_it_shows() {
    let mut reader = Reader::open();
    reader.press("30%");
    let place_in_the_shown_chapter = reader.place();
    assert_eq!(
        place_in_the_shown_chapter.characters_from_chapter_start,
        reader.session.view().page.unwrap().start
    );
    reader.press("90%");
    assert_eq!(
        reader.place().characters_from_chapter_start,
        reader.session.view().page.unwrap().start
    );
    reader.press_control('o');
    assert_eq!(reader.place(), place_in_the_shown_chapter);
}

#[test]
fn a_page_turn_is_no_jump() {
    let mut reader = Reader::open();
    reader.press("jjj");
    let fourth_page = reader.first_line();
    reader.press_control('o');
    assert_eq!(reader.first_line(), fourth_page);
    reader.press("''");
    assert_eq!(reader.first_line(), fourth_page);
}

#[test]
fn a_count_before_ctrl_o_goes_several_jumps_back() {
    let mut reader = Reader::open();
    reader.press("]]]]gg");
    assert_eq!(reader.first_line(), "The Harbour");
    reader.press("2");
    reader.press_control('o');
    assert_eq!(reader.first_line(), "The Crossing");
    reader.press("2");
    reader.press_control('i');
    assert_eq!(reader.first_line(), "The Harbour");
}

#[test]
fn a_new_jump_after_going_back_drops_the_way_forward() {
    let mut reader = Reader::open();
    reader.press("]]]]");
    reader.press_control('o');
    assert_eq!(reader.first_line(), "The Crossing");
    reader.press("gg");
    reader.press_control('i');
    assert_eq!(reader.first_line(), "The Harbour");
    reader.press_control('o');
    assert_eq!(reader.first_line(), "The Crossing");
}

#[test]
fn two_quotes_go_back_to_the_place_before_the_last_jump_and_back_again() {
    let mut reader = Reader::open();
    reader.press("jj");
    let third_page = reader.first_line();
    reader.press("G");
    let last_page = reader.first_line();
    reader.press("''");
    assert_eq!(reader.first_line(), third_page);
    reader.press("''");
    assert_eq!(reader.first_line(), last_page);
    reader.press_control('o');
    assert_eq!(reader.first_line(), third_page);
    reader.press("''");
    assert_eq!(reader.first_line(), last_page);
}

#[test]
fn the_jump_list_does_not_survive_a_restart() {
    let mut reader = Reader::open();
    reader.press("Gq");
    let mut started_again = reader.start_again();
    let last_page = started_again.first_line();
    started_again.press_control('o');
    assert_eq!(started_again.first_line(), last_page);
}

#[test]
fn m_sets_a_mark_and_a_quote_jumps_to_it() {
    let mut reader = Reader::open();
    reader.press("jj");
    let third_page = reader.first_line();
    reader.press("m");
    assert_eq!(reader.pending_key_and_count(), Some("m"));
    reader.press("a");
    assert_eq!(reader.pending_key_and_count(), None);
    reader.press("G'");
    assert_eq!(reader.pending_key_and_count(), Some("'"));
    reader.press("a");
    assert_eq!(reader.first_line(), third_page);
    assert_eq!(reader.command_box(), "closed");
}

#[test]
fn a_mark_in_the_shown_chapter_and_one_in_another_chapter_are_both_reached() {
    let mut reader = Reader::open();
    reader.press("jmajjmb]]mc");
    reader.press("'a");
    let page_of_a = reader.place();
    reader.press("'b");
    assert!(reader.place() > page_of_a);
    assert_eq!(reader.chapter(), 0);
    reader.press("'c");
    assert_eq!(reader.first_line(), "The Crossing");
    reader.press("'a");
    assert_eq!(reader.place(), page_of_a);
}

#[test]
fn a_mark_that_is_not_set_is_an_error_that_keeps_the_typed_keys() {
    let mut reader = Reader::open();
    reader.press("j");
    let second_page = reader.first_line();
    reader.press("'a");
    assert_eq!(reader.command_box(), "'a, error: mark not set");
    assert_eq!(reader.first_line(), second_page);
    reader.press("j");
    assert_eq!(reader.command_box(), "closed");
    reader.run("jump b");
    assert_eq!(reader.command_box(), ":jump b, error: mark not set");
}

#[test]
fn a_capital_or_a_digit_after_m_or_a_quote_drops_the_pending_key() {
    let mut reader = Reader::open();
    for keys in ["mA", "'A", "m1", "'1"] {
        reader.press(keys);
        assert_eq!(reader.pending_key_and_count(), None, "{keys}");
        assert_eq!(reader.command_box(), "closed", "{keys}");
    }
    assert_eq!(reader.marks(), "");
}

#[test]
fn m_on_a_used_letter_moves_the_mark() {
    let mut reader = Reader::open();
    reader.press("majjma");
    let third_page = reader.first_line();
    reader.press("gg'a");
    assert_eq!(reader.first_line(), third_page);
    assert_eq!(reader.marks(), "a");
}

#[test]
fn delmarks_deletes_the_marks_it_names() {
    let mut reader = Reader::open();
    reader.press("mambmcmd");
    assert_eq!(reader.marks(), "abcd");
    reader.run("delmarks a c");
    assert_eq!(reader.command_box(), "closed");
    assert_eq!(reader.marks(), "bd");
    reader.run("delmarks bz");
    assert_eq!(reader.marks(), "d");
    reader.press("'a");
    assert_eq!(reader.command_box(), "'a, error: mark not set");
}

#[test]
fn marks_are_saved_for_each_book() {
    let mut reader = Reader::open();
    reader.press("jjma]]mb");
    reader.wait(Duration::from_secs(1));
    let mut started_again = reader.start_again();
    assert_eq!(started_again.marks(), "ab");
    started_again.press("'a");
    reader.press("'a");
    assert_eq!(started_again.place(), reader.place());
    let another_book = reader.open_another_book(&test_book::zipped("page-structure"));
    assert_eq!(another_book.marks(), "");
}

#[test]
fn a_deleted_mark_is_gone_after_a_restart() {
    let mut reader = Reader::open();
    reader.press("mamb");
    reader.run("delmarks a");
    reader.press("q");
    assert_eq!(reader.start_again().marks(), "b");
}

#[test]
fn a_mark_past_the_end_of_a_changed_file_lands_on_the_last_page() {
    let mut last_page_of_shorter_book = Reader::open_book("page-structure");
    last_page_of_shorter_book.press("G");
    let mut reader = Reader::open();
    reader.press("Gmaggq");
    std::fs::copy(&last_page_of_shorter_book.book_path, &reader.book_path).unwrap();
    let mut started_again = reader.start_again();
    started_again.press("'a");
    assert_eq!(started_again.lines(), last_page_of_shorter_book.lines());
}

#[test]
fn a_count_before_a_percent_sign_goes_to_that_percent_of_the_book() {
    let mut reader = Reader::open();
    reader.press("30%");
    assert_eq!(reader.chapter(), 0);
    assert_ne!(reader.first_line(), "The Harbour");
    let place_at_30_percent = reader.place();
    reader.press("50%");
    assert!(reader.place() > place_at_30_percent);
    reader.press("90%");
    assert_eq!(reader.chapter(), 1);
    reader.press("100%");
    let page_at_100_percent = reader.lines();
    reader.press("G");
    assert_eq!(reader.lines(), page_at_100_percent);
    reader.run("percent 0");
    assert_eq!(reader.first_line(), "The Harbour");
}

#[test]
fn a_percent_sign_with_no_count_or_a_count_past_100_does_nothing() {
    let mut reader = Reader::open();
    reader.press("j");
    let second_page = reader.first_line();
    reader.press("%");
    assert_eq!(reader.first_line(), second_page);
    reader.press("101%");
    assert_eq!(reader.first_line(), second_page);
    assert_eq!(reader.pending_key_and_count(), None);
    assert_eq!(reader.command_box(), "closed");
}

struct ReaderWhoseWorkWaits {
    session: Session,
    work: WorkByHand,
    now: Time,
}

impl ReaderWhoseWorkWaits {
    fn open_with_the_first_chapter_laid_out(test_book_name: &str) -> ReaderWhoseWorkWaits {
        let now = time_of_the_test();
        let (session, work) = session_and_its_work_started_at(
            Start::Path(test_book::zipped(test_book_name)),
            &test_folder::empty(),
            now,
        );
        let mut reader = ReaderWhoseWorkWaits { session, work, now };
        reader.session.handle(Event::Resized(WINDOW), now);
        reader.do_the_next_piece_of_work();
        reader
    }

    fn do_the_next_piece_of_work(&mut self) -> PieceOfWork {
        let piece = self.work.do_the_next_piece();
        if self.work.take_the_signal() {
            self.session
                .handle(Event::LaidOutBookHasSomethingNew, self.now);
        }
        piece
    }

    fn do_all_the_work(&mut self) {
        while self.do_the_next_piece_of_work() == PieceOfWork::Done {}
    }

    fn press(&mut self, keys: &str) {
        for character in keys.chars() {
            self.session
                .handle(Event::Key(Key::Character(character)), self.now);
        }
    }

    fn chapter(&self) -> usize {
        self.session.open_book.as_ref().unwrap().place.chapter.0
    }

    fn lines(&self) -> Option<Vec<layout::Line>> {
        self.session.view().page.map(|page| page.lines.clone())
    }

    fn percent_in_the_position_box(&mut self) -> Option<usize> {
        self.session.handle(Event::Key(Key::Control('g')), self.now);
        match self.session.view().shown_box {
            Some(ShownBox::Position(position_box)) => position_box.percent,
            _ => None,
        }
    }
}

#[test]
fn a_jump_into_a_chapter_not_laid_out_yet_keeps_the_old_page_until_the_work_is_done() {
    let mut reader = ReaderWhoseWorkWaits::open_with_the_first_chapter_laid_out("three-chapters");
    let page_before_the_jump = reader.lines();
    assert!(page_before_the_jump.is_some());
    reader.press("]]");
    assert_eq!(reader.lines(), page_before_the_jump);
    assert_eq!(reader.chapter(), 0);
    assert_eq!(reader.do_the_next_piece_of_work(), PieceOfWork::Done);
    assert_ne!(reader.lines(), page_before_the_jump);
    assert_eq!(reader.chapter(), 1);
}

#[test]
fn a_jump_to_the_end_of_the_book_waits_for_the_last_chapter_alone() {
    let mut reader = ReaderWhoseWorkWaits::open_with_the_first_chapter_laid_out("three-chapters");
    reader.press("G");
    assert_eq!(reader.chapter(), 0);
    assert_eq!(reader.do_the_next_piece_of_work(), PieceOfWork::Done);
    assert_eq!(reader.chapter(), 2);
}

#[test]
fn a_percent_asked_before_the_book_is_laid_out_is_reached_when_it_is() {
    let mut reader = ReaderWhoseWorkWaits::open_with_the_first_chapter_laid_out("three-chapters");
    reader.press("90%");
    assert_eq!(reader.chapter(), 0);
    reader.do_all_the_work();
    assert_eq!(reader.chapter(), 1);
}

#[test]
fn a_key_after_a_percent_that_waits_drops_it() {
    let mut reader = ReaderWhoseWorkWaits::open_with_the_first_chapter_laid_out("three-chapters");
    let page_before_the_percent = reader.lines();
    reader.press("90%");
    reader.session.handle(Event::Key(Key::Escape), reader.now);
    reader.do_all_the_work();
    assert_eq!(reader.chapter(), 0);
    assert_eq!(reader.lines(), page_before_the_percent);
}

#[test]
fn a_percent_that_waits_and_is_dropped_before_the_first_page_still_gets_the_first_page() {
    let now = time_of_the_test();
    let (session, work) = session_and_its_work_started_at(
        Start::Path(test_book::zipped("three-chapters")),
        &test_folder::empty(),
        now,
    );
    let mut reader = ReaderWhoseWorkWaits { session, work, now };
    reader.session.handle(Event::Resized(WINDOW), now);
    reader.press("90%");
    reader.session.handle(Event::Key(Key::Escape), now);
    assert!(reader.lines().is_none());
    reader.do_all_the_work();
    assert!(reader.lines().is_some());
    assert_eq!(reader.chapter(), 0);
}

#[test]
fn the_position_box_has_no_percent_until_the_whole_book_is_laid_out() {
    let mut reader = ReaderWhoseWorkWaits::open_with_the_first_chapter_laid_out("three-chapters");
    assert_eq!(reader.percent_in_the_position_box(), None);
    reader.do_all_the_work();
    assert!(reader.percent_in_the_position_box().is_some());
}

#[test]
fn the_percent_of_the_old_window_stays_until_the_book_is_laid_out_for_the_new_one() {
    let mut reader = ReaderWhoseWorkWaits::open_with_the_first_chapter_laid_out("three-chapters");
    reader.do_all_the_work();
    let percent = reader.percent_in_the_position_box();
    let narrow_window = Event::Resized(WindowSize {
        width: Pixels(500.0),
        height: Pixels(400.0),
    });
    reader.session.handle(narrow_window, reader.now);
    assert_eq!(reader.percent_in_the_position_box(), percent);
}

#[test]
fn the_commands_that_move_through_the_book_run_by_their_names() {
    let mut reader = Reader::open();
    reader.run("next-chapter");
    assert_eq!(reader.first_line(), "The Crossing");
    reader.run("next-chapter");
    reader.run("previous-chapter");
    assert_eq!(reader.first_line(), "The Crossing");
    reader.run("mark c");
    reader.run("start");
    reader.run("back");
    assert_eq!(reader.first_line(), "The Crossing");
    reader.run("forward");
    assert_eq!(reader.first_line(), "The Harbour");
    reader.run("return");
    assert_eq!(reader.first_line(), "The Crossing");
    reader.run("percent 100");
    assert_eq!(reader.chapter(), 2);
    reader.run("jump c");
    assert_eq!(reader.first_line(), "The Crossing");
    reader.run("delmarks c");
    assert_eq!(reader.marks(), "");
}

#[test]
fn a_wrong_argument_of_a_command_is_an_error_that_keeps_the_typed_text() {
    let mut reader = Reader::open();
    for (command, error) in [
        (
            "percent",
            ":percent, error: a percent is a number from 0 to 100",
        ),
        (
            "percent 101",
            ":percent 101, error: a percent is a number from 0 to 100",
        ),
        (
            "percent half",
            ":percent half, error: a percent is a number from 0 to 100",
        ),
        ("mark", ":mark, error: a mark is a letter from a to z"),
        ("mark A", ":mark A, error: a mark is a letter from a to z"),
        ("mark ab", ":mark ab, error: a mark is a letter from a to z"),
        ("jump 1", ":jump 1, error: a mark is a letter from a to z"),
        (
            "delmarks",
            ":delmarks, error: a mark is a letter from a to z",
        ),
        (
            "delmarks a B",
            ":delmarks a B, error: a mark is a letter from a to z",
        ),
        ("back 2", ":back 2, error: the command takes no argument"),
    ] {
        reader.run(command);
        assert_eq!(reader.command_box(), error);
    }
    assert_eq!(reader.first_line(), "The Harbour");
}

#[test]
fn the_keys_that_move_through_the_book_do_nothing_in_the_empty_window() {
    let mut session = session_started_with(
        Start::Path(test_folder::empty().join("no-such-book.epub")),
        &test_folder::empty(),
    );
    let now = time_of_the_test();
    for key in "]][[Gggma'a''50%".chars() {
        session.handle(Event::Key(Key::Character(key)), now);
    }
    session.handle(Event::Key(Key::Control('o')), now);
    session.handle(Event::Key(Key::Control('i')), now);
    assert!(session.view().command_box.is_none());
    assert!(session.view().hints_of_the_empty_window.is_some());
}

impl Reader {
    fn search(&mut self, text: &str) -> Response {
        self.press("/");
        self.press(text);
        self.press_key(Key::Enter)
    }

    fn marked_matches(&self) -> Vec<String> {
        let view = self.session.view();
        let page = view.page.unwrap();
        view.matches_on_the_page
            .iter()
            .map(|found| {
                let words: Vec<&str> = page
                    .lines
                    .iter()
                    .flat_map(|line| &line.words)
                    .filter(|word| {
                        word.characters_of_the_chapter
                            .as_ref()
                            .is_some_and(|of_word| {
                                of_word.start < found.characters.end
                                    && found.characters.start < of_word.end
                            })
                    })
                    .map(|word| word.text.as_str())
                    .collect();
                let is_current = view.current_match == Some(found);
                format!(
                    "{}{}",
                    words.join(" "),
                    if is_current { ", current" } else { "" }
                )
            })
            .collect()
    }

    fn press_while_the_work_waits(&mut self, keys: &str) {
        for character in keys.chars() {
            self.session
                .handle(Event::Key(Key::Character(character)), self.now);
        }
    }

    fn do_the_rest_of_the_work(&mut self) {
        while self.do_the_next_piece_of_work() == PieceOfWork::Done {}
    }

    fn start_a_search_whose_work_waits(&mut self, text: &str) {
        self.press("/");
        self.press(text);
        self.session.handle(Event::Key(Key::Enter), self.now);
    }

    fn do_the_next_piece_of_work(&mut self) -> PieceOfWork {
        let piece = self.work.do_the_next_piece();
        if self.work.take_the_signal() {
            self.session
                .handle(Event::LaidOutBookHasSomethingNew, self.now);
        }
        piece
    }
}

#[test]
fn a_search_goes_to_the_first_match_from_the_place_and_counts_the_matches() {
    let mut reader = Reader::open();
    reader.search("island");
    assert_eq!(reader.chapter(), 2);
    assert_eq!(reader.command_box(), "/island, match 1 of 2");
    assert_eq!(reader.marked_matches(), ["Island, current", "island"]);
}

#[test]
fn the_typed_search_shows_in_the_command_box_with_no_grey_part() {
    let mut reader = Reader::open();
    reader.press("/qu");
    assert_eq!(reader.command_box(), "/qu[]");
    reader.press_key(Key::Tab);
    assert_eq!(reader.command_box(), "/qu[]");
}

#[test]
fn enter_with_no_text_searches_for_nothing() {
    let mut reader = Reader::open();
    reader.search("");
    assert!(reader.session.open_book.as_ref().unwrap().search.is_none());
    assert_eq!(reader.command_box(), "closed");
}

#[test]
fn a_search_in_lowercase_finds_any_case_and_one_with_a_capital_only_that_case() {
    let mut reader = Reader::open();
    reader.search("Island");
    assert_eq!(reader.command_box(), "/Island, match 1 of 1");
    assert_eq!(reader.marked_matches(), ["Island, current"]);
}

#[test]
fn a_search_finds_a_word_across_a_hyphen_and_a_line_break_that_the_layout_added() {
    let mut reader = Reader::open();
    assert!(
        reader.lines().contains(
            &"Paragraph 3 of the harbour. The wind came round to the west be-".to_string()
        )
    );
    reader.search("west before noon");
    assert_eq!(
        reader.marked_matches(),
        ["west before noon, current", "west be- fore noon"]
    );
}

#[test]
fn a_search_with_no_match_keeps_the_place_and_shows_an_error() {
    let mut reader = Reader::open();
    reader.press("j");
    let place = reader.place();
    reader.search("Jabberwock");
    assert_eq!(reader.command_box(), "/Jabberwock, error: not found");
    assert_eq!(reader.place(), place);
    assert!(reader.marked_matches().is_empty());
    reader.press("n");
    assert_eq!(reader.place(), place);
}

#[test]
fn n_and_capital_n_go_to_the_next_and_the_previous_match() {
    let mut reader = Reader::open();
    reader.search("island");
    reader.press("n");
    assert_eq!(reader.command_box(), "/island, match 2 of 2");
    assert_eq!(reader.marked_matches(), ["Island", "island, current"]);
    reader.press("N");
    assert_eq!(reader.command_box(), "/island, match 1 of 2");
    assert_eq!(reader.marked_matches(), ["Island, current", "island"]);
}

#[test]
fn n_at_the_last_match_goes_to_the_first_with_a_message_and_capital_n_mirrors_it() {
    let mut reader = Reader::open();
    reader.search("island");
    reader.press("n");
    reader.press("n");
    assert_eq!(
        reader.command_box(),
        "message: search continued from the start"
    );
    assert_eq!(reader.marked_matches(), ["Island, current", "island"]);
    reader.press("N");
    assert_eq!(
        reader.command_box(),
        "message: search continued from the end"
    );
    assert_eq!(reader.marked_matches(), ["Island", "island, current"]);
}

#[test]
fn a_search_past_the_last_match_of_the_book_goes_to_the_first() {
    let mut reader = Reader::open();
    reader.press("G");
    reader.search("Paragraph 1 of the harbour");
    assert_eq!(reader.chapter(), 0);
    assert_eq!(reader.first_line(), "The Harbour");
    assert_eq!(
        reader.command_box(),
        "/Paragraph 1 of the harbour, match 1 of 1"
    );
}

#[test]
fn a_count_before_n_passes_that_many_matches() {
    let mut reader = Reader::open();
    reader.search("crossing");
    reader.press("3n");
    assert_eq!(reader.command_box(), "/crossing, match 4 of 15");
}

#[test]
fn a_search_and_each_n_are_jumps() {
    let mut reader = Reader::open();
    reader.search("Paragraph 12 of the");
    let page_of_the_first_match = reader.first_line();
    assert_ne!(page_of_the_first_match, "The Harbour");
    assert_eq!(reader.chapter(), 0);
    reader.press("n");
    assert_eq!(reader.chapter(), 1);
    reader.press_control('o');
    assert_eq!(reader.first_line(), page_of_the_first_match);
    reader.press_control('o');
    assert_eq!(reader.first_line(), "The Harbour");
}

#[test]
fn n_counts_from_the_shown_page_when_the_current_match_is_on_another() {
    let mut reader = Reader::open();
    reader.search("harbour lay");
    let match_count_of_the_book = 15;
    assert_eq!(
        reader.command_box(),
        format!("/harbour lay, match 1 of {match_count_of_the_book}")
    );
    reader.press("G");
    reader.press("N");
    assert_eq!(
        reader.command_box(),
        format!("/harbour lay, match {match_count_of_the_book} of {match_count_of_the_book}")
    );
    assert_eq!(reader.chapter(), 1);
    reader.press("gg");
    reader.press("n");
    assert_eq!(
        reader.command_box(),
        format!("/harbour lay, match 1 of {match_count_of_the_book}")
    );
}

#[test]
fn escape_clears_the_marked_matches_and_n_marks_them_again() {
    let mut reader = Reader::open();
    reader.search("island");
    reader.press_key(Key::Escape);
    assert!(reader.marked_matches().is_empty());
    assert_eq!(reader.command_box(), "closed");
    reader.press("n");
    assert_eq!(reader.marked_matches(), ["Island", "island, current"]);
}

#[test]
fn the_count_goes_away_on_the_next_key_and_the_matches_stay_marked() {
    let mut reader = Reader::open();
    reader.search("island");
    reader.press_control('g');
    reader.press_key(Key::Escape);
    reader.search("island");
    reader.press("m");
    assert_eq!(reader.command_box(), "closed");
    assert_eq!(reader.marked_matches(), ["Island, current", "island"]);
}

#[test]
fn search_runs_by_its_name_with_its_text() {
    let mut reader = Reader::open();
    reader.run("search island");
    assert_eq!(reader.chapter(), 2);
    assert_eq!(reader.command_box(), ":search island, match 1 of 2");
    reader.run("next-match");
    assert_eq!(reader.marked_matches(), ["Island", "island, current"]);
    reader.run("previous-match");
    assert_eq!(reader.marked_matches(), ["Island, current", "island"]);
    reader.run("search");
    assert_eq!(
        reader.command_box(),
        ":search, error: a search needs its text"
    );
}

#[test]
fn the_first_match_shows_before_the_rest_of_the_book_is_searched() {
    let mut reader = Reader::open();
    reader.start_a_search_whose_work_waits("quay");
    assert_eq!(reader.command_box(), "closed");
    assert_eq!(reader.do_the_next_piece_of_work(), PieceOfWork::Done);
    let matches_of_the_first_chapter = 10;
    assert_eq!(
        reader.command_box(),
        format!("/quay, match 1 of {matches_of_the_first_chapter}")
    );
    while reader.do_the_next_piece_of_work() == PieceOfWork::Done {}
    assert_eq!(reader.command_box(), "/quay, match 1 of 16");
}

#[test]
fn the_current_match_stays_the_same_match_while_the_matches_before_it_come() {
    let mut reader = Reader::open();
    reader.press("]]");
    reader.start_a_search_whose_work_waits("quay");
    assert_eq!(reader.do_the_next_piece_of_work(), PieceOfWork::Done);
    let place_of_the_first_match = reader.place();
    assert_eq!(reader.chapter(), 1);
    assert_eq!(reader.command_box(), "/quay, match 1 of 6");
    while reader.do_the_next_piece_of_work() == PieceOfWork::Done {}
    assert_eq!(reader.place(), place_of_the_first_match);
    assert_eq!(reader.command_box(), "/quay, match 11 of 16");
    reader.press("N");
    assert_eq!(reader.chapter(), 0);
}

#[test]
fn a_search_with_no_match_shows_its_error_only_when_the_whole_book_is_searched() {
    let mut reader = Reader::open();
    reader.start_a_search_whose_work_waits("Jabberwock");
    assert_eq!(reader.do_the_next_piece_of_work(), PieceOfWork::Done);
    assert_eq!(reader.command_box(), "closed");
    while reader.do_the_next_piece_of_work() == PieceOfWork::Done {}
    assert_eq!(reader.command_box(), "/Jabberwock, error: not found");
}

#[test]
fn the_matches_of_an_older_search_are_dropped() {
    let mut reader = Reader::open();
    reader.start_a_search_whose_work_waits("quay");
    reader.search("island");
    assert_eq!(reader.command_box(), "/island, match 1 of 2");
    assert_eq!(reader.marked_matches(), ["Island, current", "island"]);
}

const MATCHES_OF_QUAY_IN_THE_FIRST_CHAPTER: usize = 10;

fn reader_on_the_last_match_found_so_far() -> Reader {
    let mut reader = Reader::open();
    reader.start_a_search_whose_work_waits("quay");
    assert_eq!(reader.do_the_next_piece_of_work(), PieceOfWork::Done);
    reader.press_while_the_work_waits(&format!("{}n", MATCHES_OF_QUAY_IN_THE_FIRST_CHAPTER - 1));
    assert_eq!(reader.command_box(), "/quay, match 10 of 10");
    reader
}

#[test]
fn n_past_the_last_match_found_so_far_goes_on_when_more_matches_come() {
    let mut reader = reader_on_the_last_match_found_so_far();
    let place = reader.place();
    reader.press_while_the_work_waits("n");
    assert_eq!(reader.place(), place);
    assert_eq!(reader.command_box(), "closed");
    assert_eq!(reader.do_the_next_piece_of_work(), PieceOfWork::Done);
    assert_eq!(reader.chapter(), 1);
    assert_eq!(reader.command_box(), "/quay, match 11 of 16");
    reader.do_the_rest_of_the_work();
    assert_eq!(reader.command_box(), "/quay, match 11 of 16");
}

#[test]
fn n_past_the_last_match_of_the_book_continues_from_the_start_once_the_book_is_searched_whole() {
    let mut reader = reader_on_the_last_match_found_so_far();
    assert_eq!(reader.do_the_next_piece_of_work(), PieceOfWork::Done);
    reader.press_while_the_work_waits("6n");
    assert_eq!(reader.command_box(), "/quay, match 16 of 16");
    reader.press_while_the_work_waits("n");
    assert_eq!(reader.command_box(), "closed");
    assert_eq!(reader.chapter(), 1);
    reader.do_the_rest_of_the_work();
    assert_eq!(
        reader.command_box(),
        "message: search continued from the start"
    );
    assert_eq!(reader.chapter(), 0);
}

#[test]
fn any_other_key_drops_an_n_that_waits() {
    let mut reader = reader_on_the_last_match_found_so_far();
    let place = reader.place();
    reader.press_while_the_work_waits("nm");
    reader.do_the_rest_of_the_work();
    assert_eq!(reader.place(), place);
}

#[test]
fn a_turn_of_the_wheel_drops_an_n_that_waits() {
    let mut reader = reader_on_the_last_match_found_so_far();
    reader.press_while_the_work_waits("n");
    reader.session.handle(
        Event::WheelTurned {
            direction: WheelDirection::AwayFromTheUser,
            notches: NotchCount(1),
            held_key: KeyHeldWithTheWheel::None,
        },
        reader.now,
    );
    reader.do_the_rest_of_the_work();
    assert_eq!(reader.command_box(), "closed");
}

#[test]
fn capital_n_waits_for_the_chapters_that_are_searched_last() {
    let mut reader = Reader::open();
    reader.press("]]]]");
    reader.start_a_search_whose_work_waits("the");
    assert_eq!(reader.do_the_next_piece_of_work(), PieceOfWork::Done);
    assert_eq!(reader.chapter(), 2);
    reader.press_while_the_work_waits("N");
    assert_eq!(reader.do_the_next_piece_of_work(), PieceOfWork::Done);
    assert_eq!(reader.chapter(), 2);
    assert_eq!(reader.do_the_next_piece_of_work(), PieceOfWork::Done);
    assert_eq!(reader.chapter(), 1);
}

#[test]
fn n_pressed_before_the_first_match_comes_goes_to_the_second() {
    let mut reader = Reader::open();
    reader.start_a_search_whose_work_waits("quay");
    reader.press_while_the_work_waits("n");
    assert_eq!(reader.do_the_next_piece_of_work(), PieceOfWork::Done);
    assert_eq!(reader.command_box(), "/quay, match 2 of 10");
}

#[test]
fn a_first_match_before_the_place_shows_as_soon_as_its_chapter_is_searched() {
    let mut reader = Reader::open();
    reader.press("G");
    reader.start_a_search_whose_work_waits("Paragraph 1 of the harbour");
    assert_eq!(reader.do_the_next_piece_of_work(), PieceOfWork::Done);
    assert_eq!(reader.chapter(), 2);
    assert_eq!(reader.do_the_next_piece_of_work(), PieceOfWork::Done);
    assert_eq!(reader.chapter(), 0);
    assert_eq!(
        reader.command_box(),
        "/Paragraph 1 of the harbour, match 1 of 1"
    );
}

#[test]
fn the_matches_of_the_settings_before_stay_until_the_book_is_searched_again() {
    let mut reader = Reader::open();
    reader.search("quay");
    let lower_window = Event::Resized(WindowSize {
        width: WINDOW.width,
        height: Pixels(500.0),
    });
    reader.session.handle(lower_window, reader.now);
    let is_searched_again = |reader: &Reader| {
        let search = reader.session.open_book.as_ref().unwrap().search.as_ref();
        search.unwrap().has_every_match_of_the_current_settings()
    };
    let mut pieces_before_the_new_search_is_whole = 0;
    while !is_searched_again(&reader) {
        assert_eq!(reader.command_box(), "/quay, match 1 of 16");
        assert_eq!(reader.do_the_next_piece_of_work(), PieceOfWork::Done);
        pieces_before_the_new_search_is_whole += 1;
    }
    assert!(pieces_before_the_new_search_is_whole >= 3);
    assert_eq!(reader.command_box(), "/quay, match 1 of 16");
}

#[test]
fn the_matches_mark_the_right_characters_after_a_change_of_the_column() {
    let mut reader = Reader::open_book("css-short-list");
    reader.search("pilot");
    assert_eq!(reader.marked_matches(), ["pilot, current"]);
    reader.send(Event::Resized(WindowSize {
        width: Pixels(300.0),
        height: WINDOW.height,
    }));
    assert!(reader.lines().join(" ").contains("the short table"));
    assert_eq!(reader.marked_matches(), ["pi- lot"]);
    reader.press("n");
    assert_eq!(reader.marked_matches(), ["pi- lot, current"]);
    assert_eq!(reader.command_box(), "/pilot, match 1 of 1");
}

#[test]
fn a_change_of_settings_before_the_first_match_comes_still_shows_it_at_once() {
    let mut reader = Reader::open();
    reader.start_a_search_whose_work_waits("quay");
    reader.press_while_the_work_waits("+");
    assert_eq!(reader.do_the_next_piece_of_work(), PieceOfWork::Done);
    assert_eq!(reader.command_box(), "closed");
    assert_eq!(reader.do_the_next_piece_of_work(), PieceOfWork::Done);
    assert_eq!(reader.command_box(), "/quay, match 1 of 10");
}

#[test]
fn a_search_in_the_empty_window_does_nothing() {
    let mut session = session_started_with(Start::LastBook, &test_folder::empty());
    for key in [Key::Character('/'), Key::Character('a'), Key::Enter] {
        session.handle(Event::Key(key), time_of_the_test());
    }
    assert!(session.view().command_box.is_none());
}

#[test]
fn n_pressed_again_before_the_page_of_its_match_shows_counts_from_that_match() {
    let mut reader = Reader::open();
    reader.search("Paragraph 14 of the");
    assert_eq!(reader.command_box(), "/Paragraph 14 of the, match 1 of 2");
    reader.press("n");
    reader.press("N");
    assert_eq!(reader.command_box(), "/Paragraph 14 of the, match 1 of 2");
    assert_eq!(reader.chapter(), 0);
    reader.press("n");
    reader.press("n");
    assert_eq!(
        reader.command_box(),
        "message: search continued from the start"
    );
    assert_eq!(reader.chapter(), 0);
}

const BOOK_OF_LINKS: &str = "links";
const CHAPTER_OF_THE_INDEX: usize = 0;
const CHAPTER_OF_THE_COAST: usize = 1;
const CHAPTER_OF_THE_GAZETTEER: usize = 2;
const LABEL_OF_THE_LINK_TO_THE_LIGHTHOUSE: &str = "a";
const LABEL_OF_THE_WEB_LINK: &str = "b";
const LABEL_OF_THE_LINK_TO_A_MISSING_CHAPTER: &str = "c";
const LABEL_OF_THE_LINK_TO_A_MISSING_ANCHOR: &str = "d";
const LABEL_OF_THE_LINK_TO_THE_GAZETTEER: &str = "e";
const LABEL_OF_THE_LINK_TO_THE_LAST_ENTRY: &str = "f";
const ERROR_OF_A_LINK_WITH_NO_TARGET: &str = "error: the link's target is not in the book";

impl Reader {
    fn link_labels(&self) -> Option<Vec<String>> {
        let view = self.session.view();
        let page = view.page?;
        let labels = view.link_labels?;
        Some(
            labels
                .iter()
                .map(|label| {
                    let words: Vec<&str> = page
                        .lines
                        .iter()
                        .flat_map(|line| &line.words)
                        .filter(|word| {
                            word.characters_of_the_chapter
                                .as_ref()
                                .is_some_and(|of_word| {
                                    of_word.start < label.characters.end
                                        && label.characters.start < of_word.end
                                })
                        })
                        .map(|word| word.text.as_str())
                        .collect();
                    format!("{} {}", label.letters, words.join(" "))
                })
                .collect(),
        )
    }

    fn point_on_the_word(&self, text: &str) -> crate::PointInTheWindow {
        let page = self.session.view().page.unwrap();
        page.lines
            .iter()
            .find_map(|line| {
                let word = line.words.iter().find(|word| word.text == text)?;
                Some(crate::PointInTheWindow {
                    left: word.left + word.width / 2.0,
                    top: line.top + line.height / 2.0,
                })
            })
            .unwrap()
    }

    fn click_on_the_word(&mut self, text: &str) -> Response {
        let point = self.point_on_the_word(text);
        self.send(Event::MousePressed {
            point,
            press_count: crate::PressCount(1),
        });
        self.send(Event::MouseReleased(point))
    }

    fn follow(&mut self, label: &str) -> Response {
        self.press("f");
        let mut response = response_that_asks_nothing();
        for letter in label.chars() {
            response = self.send(Event::Key(Key::Character(letter)));
        }
        response
    }
}

#[test]
fn f_shows_a_link_label_of_one_letter_for_each_link_of_the_page() {
    let mut reader = Reader::open_book(BOOK_OF_LINKS);
    assert_eq!(reader.link_labels(), None);
    reader.press("f");
    assert_eq!(
        reader.link_labels().unwrap(),
        [
            "a the lighthouse",
            "b tide tables",
            "c the lost chart",
            "d torn note",
            "e the gazetteer",
            "f the last entry",
        ]
    );
}

#[test]
fn escape_or_a_key_that_fits_no_link_label_leaves_link_mode_and_does_nothing_else() {
    let mut reader = Reader::open_book(BOOK_OF_LINKS);
    let place = reader.place();
    reader.press("f");
    reader.press_key(Key::Escape);
    assert_eq!(reader.link_labels(), None);
    reader.press("fj");
    assert_eq!(reader.link_labels(), None);
    reader.press("f");
    reader.press_key(Key::Enter);
    assert_eq!(reader.link_labels(), None);
    assert_eq!(reader.place(), place);
    assert_eq!(reader.command_box(), "closed");
}

#[test]
fn the_letter_of_a_link_label_follows_the_link_to_its_anchor_as_a_jump() {
    let mut reader = Reader::open_book(BOOK_OF_LINKS);
    let place_of_the_index = reader.place();
    reader.follow(LABEL_OF_THE_LINK_TO_THE_LIGHTHOUSE);
    assert_eq!(reader.link_labels(), None);
    assert_eq!(reader.chapter(), CHAPTER_OF_THE_COAST);
    assert_ne!(reader.first_line(), "The Coast");
    assert!(reader.lines().contains(&"The Lighthouse".to_string()));
    reader.press_control('o');
    assert_eq!(reader.place(), place_of_the_index);
}

#[test]
fn a_link_to_a_chapter_goes_to_its_first_page() {
    let mut reader = Reader::open_book(BOOK_OF_LINKS);
    reader.follow(LABEL_OF_THE_LINK_TO_THE_GAZETTEER);
    assert_eq!(reader.chapter(), CHAPTER_OF_THE_GAZETTEER);
    assert_eq!(reader.first_line(), "The Gazetteer");
}

#[test]
fn a_link_to_an_anchor_of_the_shown_chapter_is_a_jump_too() {
    let mut reader = Reader::open_book(BOOK_OF_LINKS);
    reader.follow(LABEL_OF_THE_LINK_TO_THE_LAST_ENTRY);
    assert_eq!(reader.chapter(), CHAPTER_OF_THE_INDEX);
    assert_eq!(reader.command_box(), "closed");
    reader.follow(LABEL_OF_THE_LINK_TO_THE_GAZETTEER);
    reader.press_control('o');
    reader.press_control('o');
    assert_eq!(reader.chapter(), CHAPTER_OF_THE_INDEX);
}

#[test]
fn a_web_link_asks_for_its_address_to_be_opened_and_keeps_the_place() {
    let mut reader = Reader::open_book(BOOK_OF_LINKS);
    let place = reader.place();
    let response = reader.follow(LABEL_OF_THE_WEB_LINK);
    assert_eq!(
        response.web_address_to_open,
        Some(crate::WebAddress("https://example.org/tides".to_string()))
    );
    assert_eq!(reader.place(), place);
    assert_eq!(reader.link_labels(), None);
    assert_eq!(reader.press_key(Key::Escape).web_address_to_open, None);
}

#[test]
fn a_link_whose_target_is_missing_shows_an_error_and_keeps_the_place() {
    for label in [
        LABEL_OF_THE_LINK_TO_A_MISSING_CHAPTER,
        LABEL_OF_THE_LINK_TO_A_MISSING_ANCHOR,
    ] {
        let mut reader = Reader::open_book(BOOK_OF_LINKS);
        let place = reader.place();
        let first_line = reader.first_line();
        reader.follow(label);
        assert_eq!(reader.command_box(), ERROR_OF_A_LINK_WITH_NO_TARGET);
        assert_eq!(reader.place(), place);
        assert_eq!(reader.first_line(), first_line);
        reader.press_control('o');
        assert_eq!(reader.place(), place);
        assert_eq!(reader.command_box(), "closed");
    }
}

#[test]
fn past_26_links_every_link_label_has_two_letters_and_the_last_letter_follows() {
    let mut reader = Reader::open_book(BOOK_OF_LINKS);
    reader.follow(LABEL_OF_THE_LINK_TO_THE_GAZETTEER);
    reader.press("f");
    let labels = reader.link_labels().unwrap();
    assert_eq!(labels.len(), 27);
    assert_eq!(labels[0], "aa Aldport");
    assert_eq!(labels[25], "az Ashby");
    assert_eq!(labels[26], "ba Byre");
    reader.press("b");
    assert_eq!(reader.link_labels().unwrap(), ["ba Byre"]);
    assert_eq!(reader.chapter(), CHAPTER_OF_THE_GAZETTEER);
    reader.press("a");
    assert_eq!(reader.link_labels(), None);
    assert_eq!(reader.chapter(), CHAPTER_OF_THE_INDEX);
}

#[test]
fn a_click_on_a_link_follows_it_and_a_click_beside_it_does_nothing() {
    let mut reader = Reader::open_book(BOOK_OF_LINKS);
    let place = reader.place();
    reader.click_on_the_word("pilot");
    assert_eq!(reader.place(), place);
    reader.click_on_the_word("gazetteer");
    assert_eq!(reader.chapter(), CHAPTER_OF_THE_GAZETTEER);
    reader.press_control('o');
    assert_eq!(reader.place(), place);
    let response = reader.click_on_the_word("tide");
    assert_eq!(
        response.web_address_to_open,
        Some(crate::WebAddress("https://example.org/tides".to_string()))
    );
    reader.click_on_the_word("lost");
    assert_eq!(reader.command_box(), ERROR_OF_A_LINK_WITH_NO_TARGET);
}

#[test]
fn a_click_on_a_link_under_the_command_box_or_a_box_does_nothing() {
    let mut reader = Reader::open_book(BOOK_OF_LINKS);
    let place = reader.place();
    reader.press(":");
    reader.click_on_the_word("gazetteer");
    assert_eq!(reader.command_box(), ":[]");
    reader.press_key(Key::Escape);
    reader.press("t");
    reader.click_on_the_word("gazetteer");
    assert!(reader.session.view().shown_box.is_some());
    assert_eq!(reader.place(), place);
}

#[test]
fn a_click_on_a_link_while_link_labels_show_follows_it_and_leaves_link_mode() {
    let mut reader = Reader::open_book(BOOK_OF_LINKS);
    reader.press("f");
    reader.click_on_the_word("gazetteer");
    assert_eq!(reader.link_labels(), None);
    assert_eq!(reader.chapter(), CHAPTER_OF_THE_GAZETTEER);
}

#[test]
fn a_link_to_an_anchor_in_a_chapter_not_laid_out_yet_is_followed_when_it_is() {
    let mut reader = ReaderWhoseWorkWaits::open_with_the_first_chapter_laid_out(BOOK_OF_LINKS);
    reader.press("fa");
    assert_eq!(reader.chapter(), CHAPTER_OF_THE_INDEX);
    reader.do_all_the_work();
    assert_ne!(reader.chapter(), CHAPTER_OF_THE_INDEX);
}

#[test]
fn a_key_pressed_before_the_anchor_of_a_link_is_found_drops_the_link() {
    let mut reader = ReaderWhoseWorkWaits::open_with_the_first_chapter_laid_out(BOOK_OF_LINKS);
    reader.press("fa");
    reader.session.handle(Event::Key(Key::Escape), reader.now);
    reader.do_all_the_work();
    assert_eq!(reader.chapter(), CHAPTER_OF_THE_INDEX);
}

#[test]
fn links_runs_by_its_name() {
    let mut reader = Reader::open_book(BOOK_OF_LINKS);
    reader.run("links");
    assert_eq!(reader.link_labels().unwrap().len(), 6);
}

#[test]
fn f_on_a_page_with_no_link_or_in_the_empty_window_does_nothing() {
    let mut reader = Reader::open();
    reader.press("f");
    assert_eq!(reader.link_labels(), None);
    reader.press("j");
    assert_ne!(reader.first_line(), "The Harbour");
    let mut session = session_started_with(Start::LastBook, &test_folder::empty());
    session.handle(Event::Key(Key::Character('f')), time_of_the_test());
    assert!(session.view().link_labels.is_none());
}

#[test]
fn the_link_labels_go_away_when_the_page_is_laid_out_again() {
    let mut reader = Reader::open_book(BOOK_OF_LINKS);
    reader.press("f");
    reader.send(Event::Resized(NARROW_WINDOW));
    assert_eq!(reader.link_labels(), None);
}

impl Reader {
    fn characters_shown_among(
        &self,
        characters: &std::ops::Range<content::CharacterCount>,
    ) -> String {
        let page = self.session.view().page.unwrap();
        let pieces: Vec<String> = page
            .lines
            .iter()
            .flat_map(|line| &line.words)
            .filter_map(|word| {
                let of_word = word.characters_of_the_chapter.as_ref()?;
                let piece: String = word
                    .text
                    .chars()
                    .take(of_word.end.0 - of_word.start.0)
                    .enumerate()
                    .filter(|(index, _)| {
                        characters.contains(&content::CharacterCount(of_word.start.0 + index))
                    })
                    .map(|(_, character)| character)
                    .collect();
                Some(piece).filter(|piece| !piece.is_empty())
            })
            .collect();
        pieces.join(" ")
    }

    fn word_under_the_cursor(&self) -> Option<String> {
        let cursor = self.session.view().cursor?;
        let page = self.session.view().page.unwrap();
        page.lines
            .iter()
            .flat_map(|line| &line.words)
            .find(|word| {
                word.characters_of_the_chapter
                    .as_ref()
                    .is_some_and(|of_word| of_word.contains(&cursor.start))
            })
            .map(|word| word.text.clone())
    }

    fn character_under_the_cursor(&self) -> Option<String> {
        let cursor = self.session.view().cursor?;
        Some(self.characters_shown_among(&cursor))
    }

    fn selected_on_the_page(&self) -> Option<String> {
        let selection = self.session.view().selection?;
        Some(self.characters_shown_among(&selection))
    }

    fn copy(&mut self) -> Option<String> {
        self.send(Event::Key(Key::Character('y'))).text_to_copy
    }

    fn double_click_on_the_word(&mut self, text: &str) {
        let point = self.point_on_the_word(text);
        for press_count in [1, 2] {
            self.send(Event::MousePressed {
                point,
                press_count: crate::PressCount(press_count),
            });
            self.send(Event::MouseReleased(point));
        }
    }

    fn drag_from_the_word_to_the_word(&mut self, pressed: &str, released: &str) {
        let point_of_the_press = self.point_on_the_word(pressed);
        let point_of_the_release = self.point_on_the_word(released);
        self.send(Event::MousePressed {
            point: point_of_the_press,
            press_count: crate::PressCount(1),
        });
        self.send(Event::MouseMovedWhilePressed(point_of_the_release));
        self.send(Event::MouseReleased(point_of_the_release));
    }
}

#[test]
fn v_shows_the_cursor_on_the_first_word_of_the_page() {
    let mut reader = Reader::open();
    assert_eq!(reader.word_under_the_cursor(), None);
    reader.press("jv");
    assert_eq!(reader.word_under_the_cursor().as_deref(), Some("again,"));
    assert_eq!(reader.character_under_the_cursor().as_deref(), Some("a"));
    assert_eq!(reader.selected_on_the_page(), None);
}

#[test]
fn v_shows_the_cursor_on_the_search_match_when_there_is_one() {
    let mut reader = Reader::open();
    reader.search("quay");
    reader.press("v");
    assert_eq!(reader.word_under_the_cursor().as_deref(), Some("quay,"));
    assert_eq!(reader.character_under_the_cursor().as_deref(), Some("q"));
}

#[test]
fn the_visual_command_runs_by_its_name() {
    let mut reader = Reader::open();
    reader.run("visual");
    assert_eq!(reader.word_under_the_cursor().as_deref(), Some("The"));
}

#[test]
fn every_motion_of_visual_mode_moves_the_cursor() {
    let mut reader = Reader::open();
    reader.press("v");
    let mut after = |keys: &str| {
        reader.press(keys);
        (
            reader.word_under_the_cursor().unwrap(),
            reader.character_under_the_cursor().unwrap(),
        )
    };
    let on = |word: &str, character: &str| (word.to_string(), character.to_string());
    assert_eq!(after("w"), on("Harbour", "H"));
    assert_eq!(after("e"), on("Harbour", "r"));
    assert_eq!(after("b"), on("Harbour", "H"));
    assert_eq!(after("2l"), on("Harbour", "r"));
    assert_eq!(after("h"), on("Harbour", "a"));
    assert_eq!(after("0"), on("The", "T"));
    assert_eq!(after("j"), on("Paragraph", "P"));
    assert_eq!(after("$"), on("and", "d"));
    assert_eq!(after("3j"), on("it.", "."));
    assert_eq!(after("}"), on("Paragraph", "P"));
    assert_eq!(after("3w"), on("the", "t"));
    assert_eq!(after("{"), on("Paragraph", "P"));
    assert_eq!(after("2{"), on("The", "T"));
    assert_eq!(after("k"), on("The", "T"));
}

#[test]
fn a_motion_past_the_last_line_turns_the_page_and_lands_on_its_first_line() {
    let mut reader = Reader::open();
    reader.press("v19j");
    assert_eq!(reader.first_line(), "The Harbour");
    assert_eq!(reader.word_under_the_cursor().as_deref(), Some("it."));
    reader.press("j");
    assert_eq!(
        reader.first_line(),
        "again, though everyone had an opinion."
    );
    assert_eq!(reader.word_under_the_cursor().as_deref(), Some("again,"));
    reader.press("k");
    assert_eq!(reader.first_line(), "The Harbour");
    assert_eq!(reader.word_under_the_cursor().as_deref(), Some("it."));
}

#[test]
fn a_motion_past_the_end_of_a_chapter_lands_in_the_next_chapter() {
    let mut reader = Reader::open();
    reader.press("v999j");
    assert_eq!(reader.chapter(), 1);
    assert_eq!(reader.first_line(), "The Crossing");
    assert_eq!(reader.word_under_the_cursor().as_deref(), Some("The"));
    reader.press("h");
    assert_eq!(reader.chapter(), 0);
    assert_eq!(reader.character_under_the_cursor().as_deref(), Some("."));
    reader.press("lk");
    assert_eq!(reader.chapter(), 0);
    assert_ne!(reader.word_under_the_cursor(), None);
}

#[test]
fn no_motion_leaves_the_book_at_its_ends() {
    let mut reader = Reader::open();
    reader.press("vk");
    assert_eq!(reader.word_under_the_cursor().as_deref(), Some("The"));
    reader.press("h{b");
    assert_eq!(reader.character_under_the_cursor().as_deref(), Some("T"));
}

#[test]
fn v_selects_by_character_and_y_copies_and_leaves() {
    let mut reader = Reader::open();
    reader.press("vv");
    assert_eq!(reader.selected_on_the_page().as_deref(), Some("T"));
    reader.press("2e");
    assert_eq!(
        reader.selected_on_the_page().as_deref(),
        Some("The Harbour")
    );
    assert_eq!(reader.copy().as_deref(), Some("The Harbour"));
    assert_eq!(reader.word_under_the_cursor(), None);
    assert_eq!(reader.selected_on_the_page(), None);
}

#[test]
fn y_with_no_selection_copies_nothing_and_leaves() {
    let mut reader = Reader::open();
    reader.press("v");
    assert_eq!(reader.copy(), None);
    assert_eq!(reader.word_under_the_cursor(), None);
}

#[test]
fn copied_lines_are_running_text_with_no_hyphen_that_the_layout_added() {
    let mut reader = Reader::open();
    reader.search("west be");
    reader.press("n");
    assert!(
        reader.lines().contains(
            &"Paragraph 3 of the harbour. The wind came round to the west be-".to_string()
        )
    );
    reader.press("vv2ew");
    assert_eq!(
        reader.selected_on_the_page().as_deref(),
        Some("west be fore n")
    );
    assert_eq!(reader.copy().as_deref(), Some("west before n"));
}

#[test]
fn capital_v_selects_whole_lines_and_copies_them_as_running_text() {
    let mut reader = Reader::open();
    reader.press("vj3wV");
    assert_eq!(
        reader.selected_on_the_page().as_deref(),
        Some("Paragraph 1 of the harbour. A boy sat on a coil of rope and")
    );
    reader.press("j");
    assert_eq!(
        reader.copy().as_deref(),
        Some(
            "Paragraph 1 of the harbour. A boy sat on a coil of rope and \
             counted the masts, as he had done every day since the spring. The"
        )
    );
}

#[test]
fn two_copied_blocks_are_set_apart_by_a_line_break() {
    let mut reader = Reader::open();
    reader.press("vVj");
    assert_eq!(
        reader.copy().as_deref(),
        Some("The Harbour\nParagraph 1 of the harbour. A boy sat on a coil of rope and")
    );
}

#[test]
fn the_key_of_the_selection_drops_it_and_the_other_key_switches_its_kind() {
    let mut reader = Reader::open();
    reader.press("vjvw");
    assert_eq!(
        reader.selected_on_the_page().as_deref(),
        Some("Paragraph 1")
    );
    reader.press("V");
    assert_eq!(
        reader.selected_on_the_page().as_deref(),
        Some("Paragraph 1 of the harbour. A boy sat on a coil of rope and")
    );
    reader.press("v");
    assert_eq!(
        reader.selected_on_the_page().as_deref(),
        Some("Paragraph 1")
    );
    reader.press("v");
    assert_eq!(reader.selected_on_the_page(), None);
    assert_eq!(reader.word_under_the_cursor().as_deref(), Some("1"));
}

#[test]
fn o_moves_the_cursor_to_the_other_end_of_the_selection() {
    let mut reader = Reader::open();
    reader.press("vwvw");
    assert_eq!(reader.selected_on_the_page().as_deref(), Some("Harbour P"));
    reader.press("o");
    assert_eq!(reader.word_under_the_cursor().as_deref(), Some("Harbour"));
    reader.press("b");
    assert_eq!(
        reader.selected_on_the_page().as_deref(),
        Some("The Harbour P")
    );
}

#[test]
fn a_selection_runs_across_pages_and_chapters() {
    let mut reader = Reader::open();
    reader.press("vwv999j");
    assert_eq!(reader.chapter(), 1);
    assert_eq!(reader.selected_on_the_page().as_deref(), Some("T"));
    reader.press("e");
    let copied = reader.copy().unwrap();
    assert!(
        copied.starts_with("Harbour\nParagraph 1 of the harbour. A boy"),
        "{copied}"
    );
    assert!(copied.ends_with(".\nThe"), "{copied}");
}

#[test]
fn o_goes_to_the_other_end_in_another_chapter() {
    let mut reader = Reader::open();
    reader.press("vwv999jo");
    assert_eq!(reader.chapter(), 0);
    assert_eq!(reader.first_line(), "The Harbour");
    assert_eq!(reader.word_under_the_cursor().as_deref(), Some("Harbour"));
    assert!(
        reader
            .selected_on_the_page()
            .unwrap()
            .starts_with("Harbour Paragraph 1")
    );
}

#[test]
fn escape_leaves_visual_mode_at_any_step() {
    let mut reader = Reader::open();
    reader.press("vv2w");
    reader.press_key(Key::Escape);
    assert_eq!(reader.word_under_the_cursor(), None);
    assert_eq!(reader.selected_on_the_page(), None);
    reader.press("j");
    assert_eq!(
        reader.first_line(),
        "again, though everyone had an opinion."
    );
}

#[test]
fn the_keys_of_normal_mode_left_out_of_visual_mode_do_nothing_in_it() {
    let mut reader = Reader::open();
    reader.press("Gggvwv");
    let page = reader.lines();
    let cursor = reader.session.view().cursor;
    let selected = reader.selected_on_the_page();
    let does_nothing = |reader: &mut Reader, response: Response| {
        assert!(!response.should_quit);
        assert_eq!(reader.session.view().shown_box, None);
        assert_eq!(reader.session.view().link_labels, None);
        assert_eq!(reader.command_box(), "closed");
        assert_eq!(reader.lines(), page);
        assert_eq!(reader.session.view().cursor, cursor);
        assert_eq!(reader.selected_on_the_page(), selected);
        assert_eq!(reader.marks(), "");
    };
    for keys in ["ma", "'a", "''", ":", "t", "f", "q"] {
        let mut response = response_that_asks_nothing();
        for character in keys.chars() {
            response = reader.press_key(Key::Character(character));
        }
        does_nothing(&mut reader, response);
    }
    for character in ['o', 'i'] {
        let response = reader.press_control(character);
        does_nothing(&mut reader, response);
    }
}

#[test]
fn gg_capital_g_and_double_brackets_move_the_cursor_as_far_as_in_normal_mode() {
    let mut reader = Reader::open();
    reader.press("v3wG");
    assert_eq!(reader.chapter(), 2);
    assert_eq!(reader.word_under_the_cursor().as_deref(), Some("sand."));
    assert_eq!(reader.character_under_the_cursor().as_deref(), Some("."));
    reader.press("gg");
    assert_eq!(reader.chapter(), 0);
    assert_eq!(reader.first_line(), "The Harbour");
    assert_eq!(reader.character_under_the_cursor().as_deref(), Some("T"));
    reader.press("]]");
    assert_eq!(reader.chapter(), 1);
    assert_eq!(reader.first_line(), "The Crossing");
    assert_eq!(reader.character_under_the_cursor().as_deref(), Some("T"));
    reader.press("[[");
    assert_eq!(reader.chapter(), 0);
    assert_eq!(reader.character_under_the_cursor().as_deref(), Some("T"));
    reader.press("3]]");
    assert_eq!(reader.chapter(), 2);
    assert_eq!(reader.first_line(), "The Island");
    assert_eq!(reader.character_under_the_cursor().as_deref(), Some("T"));
}

#[test]
fn a_count_before_gg_or_capital_g_does_nothing_in_visual_mode() {
    let mut reader = Reader::open();
    reader.press("vw");
    let cursor = reader.session.view().cursor;
    reader.press("5G5gg");
    assert_eq!(reader.chapter(), 0);
    assert_eq!(reader.session.view().cursor, cursor);
    assert_eq!(reader.pending_key_and_count(), None);
}

#[test]
fn a_count_before_a_percent_sign_moves_the_cursor_to_that_percent_of_the_book() {
    let mut in_normal_mode = Reader::open();
    in_normal_mode.press("50%");
    let mut reader = Reader::open();
    reader.press("v50%");
    assert_eq!(reader.place(), in_normal_mode.place());
    assert_eq!(reader.lines(), in_normal_mode.lines());
    let cursor = reader.session.view().cursor.unwrap();
    assert!(cursor.start >= reader.place().characters_from_chapter_start);
    reader.press("%101%");
    assert_eq!(reader.session.view().cursor, Some(cursor));
}

#[test]
fn v_capital_g_and_y_copy_everything_to_the_last_character_of_the_book() {
    let mut reader = Reader::open();
    reader.press("]]vvG");
    let copied = reader.copy().unwrap();
    assert!(
        copied.starts_with("The Crossing\nParagraph 1 of the crossing."),
        "{copied}"
    );
    assert!(
        copied.ends_with("They found cafés where they had expected only sand."),
        "{copied}"
    );
}

#[test]
fn a_far_motion_of_visual_mode_is_a_jump_that_ctrl_o_goes_back_from_after_escape() {
    let mut reader = Reader::open();
    reader.press("j");
    let page_left = reader.lines();
    reader.press("vG");
    reader.press_key(Key::Escape);
    reader.press_control('o');
    assert_eq!(reader.lines(), page_left);
    assert_eq!(reader.word_under_the_cursor(), None);
}

impl Reader {
    fn half_the_rows_of_a_page(&self) -> usize {
        let settings = self.session.settings_of_the_layout().unwrap();
        layout::rows_on_a_page(settings.text_size, &settings.page) / 2
    }
}

#[test]
fn ctrl_d_and_ctrl_u_move_the_cursor_by_half_the_lines_of_a_page() {
    let mut reader = Reader::open();
    let half = reader.half_the_rows_of_a_page();
    assert!(half > 1);
    let mut by_lines = Reader::open();
    let mut is_where_lines_take_it = |reader: &mut Reader, lines: &str| {
        by_lines.press(lines);
        assert_eq!(reader.session.view().cursor, by_lines.session.view().cursor);
        assert_eq!(
            reader.selected_on_the_page(),
            by_lines.selected_on_the_page()
        );
        assert_eq!(reader.lines(), by_lines.lines());
    };
    reader.press("vv");
    reader.press_control('d');
    is_where_lines_take_it(&mut reader, &format!("vv{half}j"));
    reader.press("2");
    reader.press_control('d');
    is_where_lines_take_it(&mut reader, &format!("{}j", 2 * half));
    reader.press_control('u');
    is_where_lines_take_it(&mut reader, &format!("{half}k"));
}

#[test]
fn ctrl_d_past_the_end_of_a_chapter_stops_on_its_first_line_and_is_no_jump() {
    let mut reader = Reader::open();
    reader.press("v99");
    reader.press_control('d');
    assert_eq!(reader.chapter(), 1);
    assert_eq!(reader.first_line(), "The Crossing");
    assert_eq!(reader.word_under_the_cursor().as_deref(), Some("The"));
    reader.press_control('u');
    assert_eq!(reader.chapter(), 0);
    assert_ne!(reader.word_under_the_cursor(), None);
    reader.press_control('d');
    reader.press_key(Key::Escape);
    reader.press_control('o');
    assert_eq!(reader.first_line(), "The Crossing");
}

#[test]
fn the_wheel_in_visual_mode_turns_a_page_and_puts_the_cursor_on_its_first_character() {
    let mut reader = Reader::open();
    reader.press("vwv");
    reader.turn_the_wheel(WheelDirection::TowardsTheUser, KeyHeldWithTheWheel::None);
    assert_eq!(
        reader.first_line(),
        "again, though everyone had an opinion."
    );
    assert_eq!(reader.character_under_the_cursor().as_deref(), Some("a"));
    assert_eq!(reader.selected_on_the_page().as_deref(), Some("a"));
    reader.turn_the_wheel(WheelDirection::AwayFromTheUser, KeyHeldWithTheWheel::None);
    assert_eq!(reader.first_line(), "The Harbour");
    assert_eq!(reader.character_under_the_cursor().as_deref(), Some("T"));
    assert_eq!(reader.selected_on_the_page().as_deref(), Some("The H"));
    reader.turn_the_wheel(WheelDirection::TowardsTheUser, KeyHeldWithTheWheel::None);
    reader.press_key(Key::Escape);
    reader.press_control('o');
    assert_eq!(
        reader.first_line(),
        "again, though everyone had an opinion."
    );
}

#[test]
fn the_look_keys_and_the_wheel_with_control_keep_the_cursor_and_the_selection() {
    let mut reader = Reader::open();
    reader.press("vwv2w");
    let cursor = reader.session.view().cursor;
    let selected = reader.selected_on_the_page();
    assert_eq!(selected.as_deref(), Some("Harbour Paragraph 1"));
    let keeps_them = |reader: &Reader| {
        assert_eq!(reader.session.view().cursor, cursor);
        assert_eq!(reader.selected_on_the_page(), selected);
    };
    reader.press("+");
    assert_eq!(reader.text_size(), Pixels(20.0));
    keeps_them(&reader);
    reader.press("-");
    assert_eq!(reader.text_size(), Pixels(18.0));
    keeps_them(&reader);
    let theme = reader.session.theme;
    reader.press_control('r');
    assert_ne!(reader.session.theme, theme);
    keeps_them(&reader);
    assert!(
        reader
            .press_key(Key::Character('F'))
            .should_toggle_fullscreen
    );
    keeps_them(&reader);
    reader.press_control('g');
    assert!(matches!(
        reader.session.view().shown_box,
        Some(ShownBox::Position(_))
    ));
    keeps_them(&reader);
    reader.turn_the_wheel(
        WheelDirection::AwayFromTheUser,
        KeyHeldWithTheWheel::Control,
    );
    assert_eq!(reader.text_size(), Pixels(20.0));
    keeps_them(&reader);
}

const WINDOW_TALL_ENOUGH_FOR_EVERY_KEY: WindowSize = WindowSize {
    width: Pixels(900.0),
    height: Pixels(1400.0),
};

fn rows_of_the_keys_box(reader: &Reader) -> Vec<String> {
    let Some(ShownBox::Keys(keys_box)) = reader.session.view().shown_box else {
        return Vec::new();
    };
    keys_box
        .shown_rows
        .iter()
        .map(|row| match row {
            KeysBoxRow::GroupName(name) => name.to_string(),
            KeysBoxRow::Keys {
                keys,
                what_the_keys_do,
            } => {
                let squares: Vec<&str> = keys
                    .iter()
                    .map(|keys_of_a_binding| keys_of_a_binding.in_the_square.as_str())
                    .collect();
                format!("  {}: {what_the_keys_do}", squares.join(" "))
            }
        })
        .collect()
}

#[test]
fn the_keys_box_of_visual_mode_lists_the_new_keys_in_their_groups() {
    let mut reader = Reader::open();
    reader.send(Event::Resized(WINDOW_TALL_ENOUGH_FOR_EVERY_KEY));
    reader.press("v?");
    assert_eq!(
        rows_of_the_keys_box(&reader),
        [
            "Cursor",
            "  h l: character",
            "  w b e: word",
            "  j k: line",
            "  0 $: ends of the line",
            "  { }: paragraph",
            "  Ctrl-d Ctrl-u: half a page down, up",
            "  gg G: start, end of the book",
            "  ]] [[: next, previous chapter",
            "  N%: percent of the book",
            "  / n N: search",
            "Selection",
            "  v: select by character",
            "  V: select by line",
            "  o: other end",
            "  y: copy and leave",
            "  Esc: leave",
            "Boxes",
            "  Ctrl-g: position",
            "Look",
            "  + -: larger, smaller text",
            "  Ctrl-r: switch the theme",
            "  F: fullscreen",
        ]
    );
}

#[test]
fn a_search_in_visual_mode_moves_the_cursor_and_stretches_the_selection() {
    let mut reader = Reader::open();
    reader.press("vv");
    reader.search("coil");
    assert_eq!(reader.word_under_the_cursor().as_deref(), Some("coil"));
    assert_eq!(
        reader.selected_on_the_page().as_deref(),
        Some("The Harbour Paragraph 1 of the harbour. A boy sat on a c")
    );
    reader.press("n");
    assert_eq!(reader.word_under_the_cursor().as_deref(), Some("coil"));
    assert!(reader.selected_on_the_page().unwrap().len() > 500);
    reader.press("N");
    assert_eq!(
        reader.selected_on_the_page().as_deref(),
        Some("The Harbour Paragraph 1 of the harbour. A boy sat on a c")
    );
}

#[test]
fn the_cursor_keeps_its_character_when_the_window_changes() {
    let mut reader = Reader::open();
    reader.press("v30j");
    let cursor_before = reader.session.view().cursor;
    reader.send(Event::Resized(WindowSize {
        width: Pixels(500.0),
        height: Pixels(300.0),
    }));
    assert_eq!(reader.session.view().cursor, cursor_before);
    assert_ne!(reader.word_under_the_cursor(), None);
}

#[test]
fn a_double_click_selects_the_word_and_enters_visual_mode() {
    let mut reader = Reader::open();
    reader.double_click_on_the_word("gulls");
    assert_eq!(reader.selected_on_the_page().as_deref(), Some("gulls"));
    assert_eq!(reader.character_under_the_cursor().as_deref(), Some("s"));
    reader.press("e");
    assert_eq!(reader.copy().as_deref(), Some("gulls walked"));
}

#[test]
fn a_drag_selects_from_the_character_of_the_press_to_the_character_under_the_pointer() {
    let mut reader = Reader::open();
    reader.drag_from_the_word_to_the_word("boy", "rope");
    assert_eq!(
        reader.selected_on_the_page().as_deref(),
        Some("oy sat on a coil of rop")
    );
    assert_eq!(reader.character_under_the_cursor().as_deref(), Some("p"));
    reader.press("l");
    assert_eq!(reader.copy().as_deref(), Some("oy sat on a coil of rope"));
}

impl Reader {
    fn send_while_the_work_waits(&mut self, event: Event) -> Response {
        self.session.handle(event, self.now)
    }

    fn press_the_mouse_on_the_word_while_the_work_waits(&mut self, text: &str) {
        let point = self.point_on_the_word(text);
        self.send_while_the_work_waits(Event::MousePressed {
            point,
            press_count: crate::PressCount(1),
        });
    }

    fn drag_to_the_word_while_the_work_waits(&mut self, text: &str) {
        let point = self.point_on_the_word(text);
        self.send_while_the_work_waits(Event::MouseMovedWhilePressed(point));
    }
}

#[test]
fn a_drag_selects_up_to_each_answered_point_and_then_up_to_the_newest() {
    let mut reader = Reader::open();
    reader.press_the_mouse_on_the_word_while_the_work_waits("boy");
    reader.drag_to_the_word_while_the_work_waits("sat");
    assert_eq!(reader.selected_on_the_page(), None);
    assert_eq!(reader.do_the_next_piece_of_work(), PieceOfWork::Done);
    assert_eq!(reader.selected_on_the_page(), None);
    reader.drag_to_the_word_while_the_work_waits("coil");
    reader.drag_to_the_word_while_the_work_waits("rope");
    assert_eq!(reader.do_the_next_piece_of_work(), PieceOfWork::Done);
    assert_eq!(reader.selected_on_the_page().as_deref(), Some("oy sa"));
    assert_eq!(reader.do_the_next_piece_of_work(), PieceOfWork::Done);
    assert_eq!(
        reader.selected_on_the_page().as_deref(),
        Some("oy sat on a coil of rop")
    );
    assert_eq!(reader.do_the_next_piece_of_work(), PieceOfWork::NoneToDo);
}

#[test]
fn a_drag_released_before_its_answer_comes_still_selects() {
    let mut reader = Reader::open();
    reader.press_the_mouse_on_the_word_while_the_work_waits("boy");
    reader.drag_to_the_word_while_the_work_waits("rope");
    let point = reader.point_on_the_word("rope");
    reader.send_while_the_work_waits(Event::MouseReleased(point));
    reader.do_the_rest_of_the_work();
    assert_eq!(
        reader.selected_on_the_page().as_deref(),
        Some("oy sat on a coil of rop")
    );
}

#[test]
fn a_drag_that_waits_is_dropped_by_another_press_and_by_another_page() {
    let mut reader = Reader::open();
    reader.press_the_mouse_on_the_word_while_the_work_waits("boy");
    reader.drag_to_the_word_while_the_work_waits("rope");
    reader.press_the_mouse_on_the_word_while_the_work_waits("gulls");
    reader.do_the_rest_of_the_work();
    assert_eq!(reader.selected_on_the_page(), None);

    reader.drag_to_the_word_while_the_work_waits("rope");
    reader.press_while_the_work_waits("j");
    let second_page = reader.first_line();
    reader.do_the_rest_of_the_work();
    assert_eq!(reader.selected_on_the_page(), None);
    assert_eq!(reader.first_line(), second_page);
}

#[test]
fn a_change_of_the_window_drops_a_drag_that_waits() {
    let mut reader = Reader::open();
    reader.press_the_mouse_on_the_word_while_the_work_waits("boy");
    reader.drag_to_the_word_while_the_work_waits("rope");
    reader.send_while_the_work_waits(Event::Resized(NARROW_WINDOW));
    reader.do_the_rest_of_the_work();
    assert_eq!(reader.selected_on_the_page(), None);
}

#[test]
fn a_text_copied_while_the_book_is_laid_out_again_comes_when_its_chapters_are() {
    let mut reader = Reader::open();
    reader.press("vwv999je");
    reader.send_while_the_work_waits(Event::Resized(NARROW_WINDOW));
    let response = reader.send_while_the_work_waits(Event::Key(Key::Character('y')));
    assert_eq!(response.text_to_copy, None);
    let response = reader.finish_the_work_started_with(response);
    let copied = response.text_to_copy.unwrap();
    assert!(
        copied.starts_with("Harbour\nParagraph 1 of the harbour. A boy"),
        "{copied}"
    );
    assert!(copied.ends_with(".\nThe"), "{copied}");
    let response_to_a_later_signal =
        reader.send_while_the_work_waits(Event::LaidOutBookHasSomethingNew);
    assert_eq!(response_to_a_later_signal.text_to_copy, None);
}

#[test]
fn a_click_outside_a_selection_drops_it_and_a_click_inside_keeps_it() {
    let mut reader = Reader::open();
    reader.drag_from_the_word_to_the_word("boy", "rope");
    reader.click_on_the_word("coil");
    assert_ne!(reader.selected_on_the_page(), None);
    reader.click_on_the_word("masts,");
    assert_eq!(reader.selected_on_the_page(), None);
    assert_eq!(reader.word_under_the_cursor(), None);
}

#[test]
fn a_plain_click_on_text_does_nothing() {
    let mut reader = Reader::open();
    reader.click_on_the_word("masts,");
    assert_eq!(reader.word_under_the_cursor(), None);
    reader.press("v");
    reader.click_on_the_word("masts,");
    assert_eq!(reader.word_under_the_cursor().as_deref(), Some("The"));
}

#[test]
fn the_page_of_the_book_before_stays_until_the_new_book_has_a_page() {
    let mut reader = Reader::open();
    let first_line_of_the_book_before = reader.first_line();
    let another_book = test_book::zipped("nested-contents");
    reader.press(&format!(":open {}", another_book.display()));
    let response = reader.session.handle(Event::Key(Key::Enter), reader.now);
    assert_eq!(reader.session.view().title, "A Year at the Harbour");
    assert_eq!(reader.first_line(), first_line_of_the_book_before);
    reader.finish_the_work_started_with(response);
    assert_ne!(reader.first_line(), first_line_of_the_book_before);
}

#[test]
fn the_config_file_sets_the_column_width_from_the_start() {
    let data_folder = test_folder::empty();
    let book_path = test_book::zipped("three-chapters");
    let widest_line = |reader: &Reader| {
        let lengths = reader.lines().into_iter().map(|line| line.chars().count());
        lengths.max().unwrap()
    };
    let with_defaults = Reader::open_at(&book_path, &data_folder, time_of_the_test());
    write_config_file(&data_folder, "column_width = 30\n");
    let with_a_narrow_column = Reader::open_at(&book_path, &data_folder, time_of_the_test());
    assert!(widest_line(&with_defaults) > 30);
    assert!(widest_line(&with_a_narrow_column) <= 30);
    assert_eq!(with_a_narrow_column.command_box(), "closed");
}

#[test]
fn reload_reads_the_config_file_again_and_keeps_the_place() {
    let mut reader = Reader::open();
    reader.press("jj");
    let place = reader.place();
    let lines_before = reader.lines();
    write_config_file(&reader.data_folder, "column_width = 30\nline_spacing = 2\n");
    reader.run("reload");
    assert_eq!(reader.command_box(), "closed");
    assert_eq!(reader.place(), place);
    assert!(reader.session.view().page.unwrap().start <= place.characters_from_chapter_start);
    assert!(reader.lines().len() < lines_before.len());
    std::fs::remove_file(config_folder_of(&reader.data_folder).join("config.toml")).unwrap();
    reader.run("reload");
    assert_eq!(reader.place(), place);
    assert_eq!(reader.lines(), lines_before);
}

#[test]
fn a_mistake_in_the_config_file_shows_at_the_start_and_costs_only_its_own_entry() {
    let data_folder = test_folder::empty();
    write_config_file(
        &data_folder,
        "line_spacing = 2\ncolumn_width = \"wide\"\nvertical_margin = 1\n",
    );
    let reader = Reader::open_at(
        &test_book::zipped("three-chapters"),
        &data_folder,
        time_of_the_test(),
    );
    assert_eq!(
        reader.command_box(),
        "error: config.toml line 2: column_width must be a number"
    );
    let settings = reader.session.view().settings;
    assert_eq!(settings.line_spacing, 2.0);
    assert_eq!(settings.column_width_in_characters, 66);
    assert_eq!(settings.vertical_margin_in_lines, 1.0);
}

#[test]
fn reload_shows_a_mistake_as_the_start_does_and_the_next_key_removes_it() {
    let mut reader = Reader::open();
    write_config_file(&reader.data_folder, "colum_width = 30\n");
    reader.run("reload");
    assert_eq!(
        reader.command_box(),
        "error: config.toml line 1: unknown setting colum_width"
    );
    reader.press("j");
    assert_eq!(reader.command_box(), "closed");
}

#[test]
fn the_error_of_the_book_shows_before_a_mistake_in_the_config_file() {
    let data_folder = test_folder::empty();
    write_config_file(&data_folder, "colum_width = 30\n");
    let missing = data_folder.join("missing.epub");
    let session = session_started_with(Start::Path(missing), &data_folder);
    assert_eq!(error_in_the_command_box(&session), Some("no such file"));
}

#[test]
fn a_font_of_the_system_is_taken_and_a_font_it_lacks_falls_back_to_the_shipped_font() {
    let data_folder = test_folder::empty();
    write_config_file(
        &data_folder,
        "reading_font = \"A Font Of The System\"\ncode_font = \"No Such Font\"\n",
    );
    let session = session_started_with(Start::LastBook, &data_folder);
    let settings = session.view().settings;
    assert_eq!(settings.reading_font.0, "A Font Of The System");
    assert_eq!(settings.code_font.0, "JetBrains Mono");
    assert_eq!(
        error_in_the_command_box(&session),
        Some("config.toml line 2: the system has no font No Such Font")
    );
}

#[test]
fn one_notch_of_the_wheel_turns_one_page() {
    let mut reader = Reader::open();
    let first_page = reader.lines();
    reader.press("j");
    let second_page = reader.lines();
    reader.press("k");
    reader.turn_the_wheel(WheelDirection::TowardsTheUser, KeyHeldWithTheWheel::None);
    assert_eq!(reader.lines(), second_page);
    reader.turn_the_wheel(WheelDirection::AwayFromTheUser, KeyHeldWithTheWheel::None);
    assert_eq!(reader.lines(), first_page);
}

#[test]
fn several_notches_of_the_wheel_turn_as_many_pages() {
    let mut reader = Reader::open();
    reader.press("jj");
    let third_page = reader.lines();
    reader.press("kk");
    reader.send(Event::WheelTurned {
        direction: WheelDirection::TowardsTheUser,
        notches: NotchCount(2),
        held_key: KeyHeldWithTheWheel::None,
    });
    assert_eq!(reader.lines(), third_page);
}

#[test]
fn the_wheel_with_control_changes_the_text_size_as_plus_and_minus_do() {
    let mut reader = Reader::open();
    reader.turn_the_wheel(
        WheelDirection::AwayFromTheUser,
        KeyHeldWithTheWheel::Control,
    );
    assert_eq!(reader.text_size(), Pixels(20.0));
    reader.turn_the_wheel(WheelDirection::TowardsTheUser, KeyHeldWithTheWheel::Control);
    reader.turn_the_wheel(WheelDirection::TowardsTheUser, KeyHeldWithTheWheel::Control);
    assert_eq!(reader.text_size(), Pixels(16.0));
}

#[test]
fn the_wheel_turns_no_page_under_a_box() {
    let mut reader = Reader::open_book("nested-contents");
    let page = reader.lines();
    reader.press("t");
    reader.turn_the_wheel(WheelDirection::TowardsTheUser, KeyHeldWithTheWheel::None);
    reader.press_key(Key::Escape);
    assert_eq!(reader.lines(), page);
}

#[test]
fn capital_f_and_the_fullscreen_command_ask_to_toggle_fullscreen() {
    let mut reader = Reader::open();
    assert!(
        !reader
            .press_key(Key::Character('j'))
            .should_toggle_fullscreen
    );
    assert!(
        reader
            .press_key(Key::Character('F'))
            .should_toggle_fullscreen
    );
    assert!(reader.run("fullscreen").should_toggle_fullscreen);
}

const BOOK_OF_EMPTY_CHAPTERS: &str = "empty-chapters";
const BOOK_WHERE_EVERY_CHAPTER_IS_EMPTY: &str = "every-chapter-empty";
const CHAPTER_OF_THE_HARBOUR_AFTER_AN_EMPTY_ONE: usize = 1;
const CHAPTER_OF_THE_CROSSING_AFTER_AN_EMPTY_ONE: usize = 3;
const CHAPTER_OF_THE_ISLAND_AFTER_TWO_EMPTY_ONES: usize = 6;
const ERROR_OF_AN_EMPTY_BOOK: &str = "error: the book is empty";

fn recent_book_count(data_folder: &Path) -> usize {
    SavedState::in_folder(data_folder)
        .books_most_recent_first()
        .len()
}

#[test]
fn a_book_opens_on_its_first_page_that_shows_something() {
    let reader = Reader::open_book(BOOK_OF_EMPTY_CHAPTERS);
    assert_eq!(reader.first_line(), "The Harbour");
    assert_eq!(reader.chapter(), CHAPTER_OF_THE_HARBOUR_AFTER_AN_EMPTY_ONE);
}

#[test]
fn j_and_k_pass_over_empty_chapters() {
    let mut reader = Reader::open_book(BOOK_OF_EMPTY_CHAPTERS);
    reader.press("k");
    assert_eq!(reader.first_line(), "The Harbour");
    reader.turn_to_the_page_that_starts_with("The Crossing");
    assert_eq!(reader.chapter(), CHAPTER_OF_THE_CROSSING_AFTER_AN_EMPTY_ONE);
    reader.press("k");
    assert_eq!(reader.chapter(), CHAPTER_OF_THE_HARBOUR_AFTER_AN_EMPTY_ONE);
    reader.turn_to_the_page_that_starts_with("The Island");
    assert_eq!(reader.chapter(), CHAPTER_OF_THE_ISLAND_AFTER_TWO_EMPTY_ONES);
    reader.press("k");
    assert_eq!(reader.chapter(), CHAPTER_OF_THE_CROSSING_AFTER_AN_EMPTY_ONE);
}

#[test]
fn j_on_the_last_page_that_shows_something_does_nothing() {
    let mut reader = Reader::open_book(BOOK_OF_EMPTY_CHAPTERS);
    reader.press(&"j".repeat(MORE_TURNS_THAN_ANY_TEST_BOOK_HAS_PAGES));
    let last_page = reader.lines();
    let place_on_the_last_page = reader.place();
    assert_eq!(reader.chapter(), CHAPTER_OF_THE_ISLAND_AFTER_TWO_EMPTY_ONES);
    reader.press("j");
    assert_eq!(reader.lines(), last_page);
    reader.press("5j");
    assert_eq!(reader.lines(), last_page);
    assert_eq!(reader.place(), place_on_the_last_page);
}

#[test]
fn a_count_turns_pages_across_empty_chapters() {
    let mut reader = Reader::open_book(BOOK_OF_EMPTY_CHAPTERS);
    let mut turns_to_the_island = 0;
    while reader.first_line() != "The Island" {
        reader.press("j");
        turns_to_the_island += 1;
    }
    reader.press("gg");
    reader.press(&format!("{turns_to_the_island}j"));
    assert_eq!(reader.first_line(), "The Island");
    reader.press(&format!("{turns_to_the_island}k"));
    assert_eq!(reader.first_line(), "The Harbour");
    reader.press("9k");
    assert_eq!(reader.first_line(), "The Harbour");
}

#[test]
fn gg_and_capital_g_go_to_the_first_and_the_last_page_that_shows_something() {
    let mut reader = Reader::open_book(BOOK_OF_EMPTY_CHAPTERS);
    reader.press(&"j".repeat(MORE_TURNS_THAN_ANY_TEST_BOOK_HAS_PAGES));
    let last_page = reader.lines();
    reader.press("gg");
    assert_eq!(reader.first_line(), "The Harbour");
    reader.press("G");
    assert_eq!(reader.lines(), last_page);
    assert_ne!(reader.first_line(), "The Island");
}

#[test]
fn double_brackets_pass_over_empty_chapters_and_count_only_chapters_that_show_something() {
    let mut reader = Reader::open_book(BOOK_OF_EMPTY_CHAPTERS);
    reader.press("]]");
    assert_eq!(reader.first_line(), "The Crossing");
    reader.press("]]");
    assert_eq!(reader.first_line(), "The Island");
    reader.press("[[");
    assert_eq!(reader.first_line(), "The Crossing");
    reader.press("[[");
    assert_eq!(reader.first_line(), "The Harbour");
    reader.press("2]]");
    assert_eq!(reader.first_line(), "The Island");
    reader.press("2[[");
    assert_eq!(reader.first_line(), "The Harbour");
    reader.press("9]]");
    assert_eq!(reader.first_line(), "The Island");
    reader.press("9[[");
    assert_eq!(reader.first_line(), "The Harbour");
}

#[test]
fn double_brackets_do_nothing_where_only_empty_chapters_follow() {
    let mut reader = Reader::open_book(BOOK_OF_EMPTY_CHAPTERS);
    reader.press("]]j");
    let second_page_of_the_crossing = reader.first_line();
    reader.press("]]j");
    let second_page_of_the_island = reader.first_line();
    reader.press("]]");
    assert_eq!(reader.first_line(), second_page_of_the_island);
    reader.press_control('o');
    assert_eq!(reader.first_line(), second_page_of_the_crossing);
    reader.press("gg");
    reader.press("[[");
    assert_eq!(reader.first_line(), "The Harbour");
    reader.press_control('o');
    assert_eq!(reader.first_line(), second_page_of_the_crossing);
}

#[test]
fn an_entry_of_the_table_of_contents_for_an_empty_chapter_lands_on_the_next_that_shows_something() {
    let mut reader = Reader::open_book(BOOK_OF_EMPTY_CHAPTERS);
    reader.press("G");
    let last_page_of_the_book = reader.lines();
    reader.press("gg");
    reader.press("t");
    assert_eq!(
        shown_rows_of_the_table_of_contents(&reader),
        [
            "> The Harbour",
            "The Crossing",
            "A Blank Leaf",
            "The Island",
            "The Back Leaf"
        ]
    );
    reader.press("2j");
    reader.press_key(Key::Enter);
    assert_eq!(reader.first_line(), "The Island");
    reader.press("t4j");
    reader.press_key(Key::Enter);
    assert_eq!(reader.lines(), last_page_of_the_book);
}

#[test]
fn a_saved_place_and_a_mark_in_an_empty_chapter_land_on_the_next_that_shows_something() {
    let mut reader = Reader::open();
    reader.press("Gmaggq");
    let book_of_empty_chapters = test_book::zipped(BOOK_OF_EMPTY_CHAPTERS);
    std::fs::copy(&book_of_empty_chapters, &reader.book_path).unwrap();
    let mut with_the_place_in_an_empty_chapter = reader.start_again();
    assert_eq!(
        with_the_place_in_an_empty_chapter.first_line(),
        "The Harbour"
    );
    with_the_place_in_an_empty_chapter.press("'a");
    assert_eq!(
        with_the_place_in_an_empty_chapter.first_line(),
        "The Crossing"
    );
    with_the_place_in_an_empty_chapter.press("Gq");
    reader.press("G");
    std::fs::copy(test_book::zipped("three-chapters"), &reader.book_path).unwrap();
    std::fs::copy(&book_of_empty_chapters, &reader.book_path).unwrap();
    assert_eq!(
        reader.start_again().chapter(),
        CHAPTER_OF_THE_ISLAND_AFTER_TWO_EMPTY_ONES
    );
}

#[test]
fn a_motion_of_visual_mode_passes_over_empty_chapters_and_stays_in_the_book() {
    let mut reader = Reader::open_book(BOOK_OF_EMPTY_CHAPTERS);
    reader.press("vk");
    assert_eq!(reader.word_under_the_cursor().as_deref(), Some("The"));
    assert_eq!(reader.first_line(), "The Harbour");
    reader.press("999j");
    assert_eq!(reader.first_line(), "The Crossing");
    assert_eq!(reader.word_under_the_cursor().as_deref(), Some("The"));
    reader.press("h");
    assert_eq!(reader.chapter(), CHAPTER_OF_THE_HARBOUR_AFTER_AN_EMPTY_ONE);
    assert_eq!(reader.character_under_the_cursor().as_deref(), Some("."));
    reader.press_key(Key::Escape);
    reader.press("Gv999j");
    let last_page = reader.lines();
    let last_word = reader.word_under_the_cursor();
    assert_ne!(last_word, None);
    reader.press("999j");
    assert_eq!(reader.lines(), last_page);
    assert_eq!(reader.word_under_the_cursor(), last_word);
}

#[test]
fn gg_and_capital_g_of_visual_mode_land_on_the_ends_of_the_text_that_shows() {
    let mut reader = Reader::open_book(BOOK_OF_EMPTY_CHAPTERS);
    reader.press("G");
    let last_page = reader.lines();
    reader.press("ggvG");
    assert_eq!(reader.lines(), last_page);
    let cursor = reader.session.view().cursor;
    assert_ne!(cursor, None);
    reader.press("l");
    assert_eq!(reader.session.view().cursor, cursor);
    reader.press("gg");
    assert_eq!(reader.chapter(), CHAPTER_OF_THE_HARBOUR_AFTER_AN_EMPTY_ONE);
    assert_eq!(reader.first_line(), "The Harbour");
    assert_eq!(reader.character_under_the_cursor().as_deref(), Some("T"));
}

#[test]
fn a_book_where_every_chapter_is_empty_gives_the_empty_window_and_never_enters_the_saved_state() {
    let data_folder = test_folder::empty();
    let mut reader = Reader::open_at(
        &test_book::zipped(BOOK_WHERE_EVERY_CHAPTER_IS_EMPTY),
        &data_folder,
        time_of_the_test(),
    );
    assert_eq!(reader.command_box(), ERROR_OF_AN_EMPTY_BOOK);
    assert!(reader.session.view().hints_of_the_empty_window.is_some());
    assert!(reader.session.view().page.is_none());
    assert_eq!(reader.session.view().title, "lege");
    reader.press("q");
    assert_eq!(recent_book_count(&data_folder), 0);
}

#[test]
fn an_empty_book_opened_from_the_command_box_leaves_the_book_behind_untouched() {
    let mut reader = Reader::open();
    reader.press("j");
    let page_before = reader.lines();
    let place_before = reader.place();
    let empty_book = test_book::zipped(BOOK_WHERE_EVERY_CHAPTER_IS_EMPTY);
    let typed = format!("open {}", empty_book.display());
    reader.run(&typed);
    assert_eq!(
        reader.command_box(),
        format!(":{typed}, {ERROR_OF_AN_EMPTY_BOOK}")
    );
    assert_eq!(reader.session.view().title, "Three Chapters");
    assert_eq!(reader.lines(), page_before);
    assert_eq!(reader.place(), place_before);
    reader.press("j");
    assert_ne!(reader.lines(), page_before);
    reader.press("q");
    assert_eq!(recent_book_count(&reader.data_folder), 1);
    assert_eq!(last_book(&reader.data_folder), Some(reader.book_path));
}

#[test]
fn a_last_book_that_became_empty_starts_on_recent_books_and_keeps_its_row() {
    let mut reader = Reader::open();
    reader.press("jq");
    let place_before = reader.place();
    std::fs::copy(
        test_book::zipped(BOOK_WHERE_EVERY_CHAPTER_IS_EMPTY),
        &reader.book_path,
    )
    .unwrap();
    let (session, work) =
        session_and_its_work_started_at(Start::LastBook, &reader.data_folder, time_of_the_test());
    let mut started_again = Reader {
        session,
        work,
        book_path: reader.book_path.clone(),
        data_folder: reader.data_folder.clone(),
        now: reader.now,
        wake_at: None,
    };
    started_again.send(Event::Resized(WINDOW));
    assert_eq!(started_again.command_box(), ERROR_OF_AN_EMPTY_BOOK);
    assert!(matches!(
        started_again.session.view().shown_box,
        Some(ShownBox::RecentBooks(_))
    ));
    started_again.press("q");
    let saved_book = SavedState::in_folder(&reader.data_folder)
        .last_book()
        .unwrap();
    assert_eq!(saved_book.path, reader.book_path);
    assert_eq!(saved_book.place, place_before);
}

fn session_on_its_first_page(test_book_name: &str, now: Time) -> (Session, WorkByHand) {
    let (mut session, work) = session_and_its_work_started_at(
        Start::Path(test_book::zipped(test_book_name)),
        &test_folder::empty(),
        now,
    );
    session.handle(Event::Resized(WINDOW), now);
    assert_eq!(work.do_the_next_piece(), PieceOfWork::Done);
    assert!(work.take_the_signal());
    let response = session.handle(Event::LaidOutBookHasSomethingNew, now);
    assert_eq!(response.view_change, ViewChange::Changed);
    (session, work)
}

#[test]
fn a_signal_for_a_chapter_that_is_not_shown_changes_nothing_to_draw() {
    let now = time_of_the_test();
    let (mut session, work) = session_on_its_first_page("three-chapters", now);
    assert_eq!(work.do_the_next_piece(), PieceOfWork::Done);
    assert!(work.take_the_signal());
    let response = session.handle(Event::LaidOutBookHasSomethingNew, now);
    assert_eq!(response.view_change, ViewChange::Unchanged);
}

#[test]
fn a_signal_that_completes_the_percent_of_the_shown_position_box_changes_the_view() {
    let now = time_of_the_test();
    let (mut session, work) = session_on_its_first_page("three-chapters", now);
    session.handle(Event::Key(Key::Control('g')), now);
    while work.do_the_next_piece() == PieceOfWork::Done {}
    assert!(work.take_the_signal());
    let response = session.handle(Event::LaidOutBookHasSomethingNew, now);
    assert_eq!(response.view_change, ViewChange::Changed);
    let Some(ShownBox::Position(position_box)) = session.view().shown_box else {
        panic!("the position box does not show");
    };
    assert!(position_box.percent.is_some());
}

#[test]
fn a_key_that_does_nothing_changes_nothing_to_draw() {
    let now = time_of_the_test();
    let (mut session, _work) = session_on_its_first_page("three-chapters", now);
    let response = session.handle(Event::Key(Key::Escape), now);
    assert_eq!(response.view_change, ViewChange::Unchanged);
}

#[test]
fn a_page_turn_changes_the_view() {
    let now = time_of_the_test();
    let (mut session, _work) = session_on_its_first_page("three-chapters", now);
    let response = session.handle(Event::Key(Key::Character('j')), now);
    assert_eq!(response.view_change, ViewChange::Changed);
}

#[test]
fn a_wake_that_writes_the_saved_state_changes_nothing_to_draw() {
    let now = time_of_the_test();
    let (mut session, _work) = session_on_its_first_page("three-chapters", now);
    let response = session.handle(Event::Key(Key::Character('j')), now);
    let wake_at = response.wake_at.expect("the saved state is not due");
    let later = Time {
        monotonic: wake_at,
        wall_clock: now.wall_clock + wake_at.saturating_duration_since(now.monotonic),
    };
    let response = session.handle(Event::Wake, later);
    assert_eq!(response.view_change, ViewChange::Unchanged);
}

#[test]
fn a_switch_of_the_theme_changes_the_view() {
    let now = time_of_the_test();
    let (mut session, _work) = session_on_its_first_page("three-chapters", now);
    let response = session.handle(Event::Key(Key::Control('r')), now);
    assert_eq!(response.view_change, ViewChange::Changed);
}
