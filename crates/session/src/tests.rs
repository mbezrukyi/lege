#[path = "../../../tests/test_book.rs"]
mod test_book;
#[path = "../../../tests/test_folder.rs"]
pub(crate) mod test_folder;

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime};

use layout::{FixedWidthMeasurer, Pixels};

use crate::saved_state::SavedState;
use crate::{CommandBox, Event, Key, Response, Session, Start, Theme, Time, WindowSize};

const WINDOW: WindowSize = WindowSize {
    width: Pixels(900.0),
    height: Pixels(700.0),
};

struct Reader {
    session: Session,
    book_path: PathBuf,
    data_folder: PathBuf,
    now: Time,
    wake_at: Option<Instant>,
}

fn time_of_the_test() -> Time {
    Time {
        monotonic: Instant::now(),
        wall_clock: SystemTime::now(),
    }
}

fn session_with_no_window(test_book_name: &str) -> Session {
    Session::start(
        Start::Path(test_book::zipped(test_book_name)),
        &test_folder::empty(),
        time_of_the_test(),
    )
}

fn last_book(data_folder: &Path) -> Option<PathBuf> {
    SavedState::in_folder(data_folder).last_book()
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
        let mut reader = Reader {
            session: Session::start(Start::Path(book_path.to_path_buf()), data_folder, now),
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
        let mut response = self.session.handle(event, self.now);
        self.wake_at = response.wake_at;
        let mut jobs = std::mem::take(&mut response.jobs);
        while let Some(job) = jobs.pop() {
            let result = job.run(&FixedWidthMeasurer);
            let response_to_result = self.session.handle(Event::WorkFinished(result), self.now);
            self.wake_at = response_to_result.wake_at;
            jobs.extend(response_to_result.jobs);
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

#[test]
fn a_result_laid_out_for_an_old_window_size_is_dropped() {
    let mut session = session_with_no_window("three-chapters");
    let now = time_of_the_test();
    let mut first = session.handle(Event::Resized(WINDOW), now);
    let mut second = session.handle(
        Event::Resized(WindowSize {
            width: Pixels(500.0),
            height: Pixels(400.0),
        }),
        now,
    );
    let stale = first.jobs.remove(0).run(&FixedWidthMeasurer);
    session.handle(Event::WorkFinished(stale), now);
    assert!(session.view().page.is_none());
    let fresh = second.jobs.remove(0).run(&FixedWidthMeasurer);
    session.handle(Event::WorkFinished(fresh), now);
    assert!(session.view().page.is_some());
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
fn a_held_plus_shows_each_layout_that_finishes_and_then_the_newest_text_size() {
    let mut reader = Reader::open();
    let now = reader.now;
    let plus = || Event::Key(Key::Character('+'));
    let mut first = reader.session.handle(plus(), now);
    assert_eq!(first.jobs.len(), 1);
    assert!(reader.session.handle(plus(), now).jobs.is_empty());
    assert!(reader.session.handle(plus(), now).jobs.is_empty());
    let first_result = first.jobs.remove(0).run(&FixedWidthMeasurer);
    let mut second = reader
        .session
        .handle(Event::WorkFinished(first_result), now);
    assert_eq!(
        smallest_text_size_on_the_page(&reader.session),
        Pixels(20.0)
    );
    assert_eq!(second.jobs.len(), 1);
    let second_result = second.jobs.remove(0).run(&FixedWidthMeasurer);
    let third = reader
        .session
        .handle(Event::WorkFinished(second_result), now);
    assert_eq!(
        smallest_text_size_on_the_page(&reader.session),
        Pixels(24.0)
    );
    assert!(third.jobs.is_empty());
}

fn error_in_the_command_box(session: &Session) -> Option<&str> {
    session
        .view()
        .command_box
        .map(|CommandBox::Error(words)| words)
}

fn session_started_with(start: Start, data_folder: &Path) -> Session {
    Session::start(start, data_folder, time_of_the_test())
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
fn a_last_book_that_was_deleted_gives_the_empty_window_with_no_such_file() {
    let mut reader = Reader::open();
    reader.press("q");
    std::fs::remove_file(&reader.book_path).unwrap();
    let session = session_started_with(Start::LastBook, &reader.data_folder);
    assert!(session.view().hints_of_the_empty_window.is_some());
    assert_eq!(error_in_the_command_box(&session), Some("no such file"));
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
