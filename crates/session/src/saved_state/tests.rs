use std::cell::Cell;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use book::Fingerprint;
use content::{ChapterIndex, CharacterCount, Name, Place, TextDirection};
use layout::Pixels;

use super::{Cause, Current, CurrentBook, ForAllBooks, SavedBook, SavedState, WAIT_AFTER_LAST_KEY};
use crate::mark::{MarkLetter, Marks};
use crate::percent::Percent;
use crate::test_session::{TestSession, test_book, test_folder, test_time};
use crate::{Event, Theme, Time, view};

const SAVED_CHAPTER: ChapterIndex = ChapterIndex(2);
const SAVED_DISTANCE_FROM_CHAPTER_START: CharacterCount = CharacterCount(1530);
const SAVED_LAST_READ_SINCE_1970: Duration = Duration::from_secs(1_800_000_000);
const SHORTER_THAN_WAIT_BEFORE_WRITE: Duration = Duration::from_millis(900);
const REMAINING_WAIT_BEFORE_WRITE: Duration = Duration::from_millis(100);

fn fingerprint(text: &str) -> Fingerprint {
    Fingerprint(text.to_string())
}

fn title() -> Name {
    Name::new("The Harbour".to_string(), None)
}

fn counted_percent() -> Percent {
    Percent::of(42).unwrap()
}

fn files_in(folder: &Path) -> Vec<PathBuf> {
    let mut files: Vec<PathBuf> = fs::read_dir(folder)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .collect();
    files.sort();
    files
}

fn write_book_with_place(folder: &Path, book_path: &Path, fingerprint_text: &str) {
    let saved_state = SavedState::in_folder(folder);
    let mut book = saved_state.book(book_path, &fingerprint(fingerprint_text), &title());
    book.place = Place {
        chapter: SAVED_CHAPTER,
        distance_from_chapter_start: SAVED_DISTANCE_FROM_CHAPTER_START,
    };
    book.last_read = SystemTime::UNIX_EPOCH + SAVED_LAST_READ_SINCE_1970;
    saved_state.write_book(&book).unwrap();
}

#[test]
fn book_file_is_toml_that_person_can_read() {
    let folder = test_folder::empty();
    write_book_with_place(
        &folder,
        Path::new("/books/harbour.epub"),
        "00aa11bb22cc33dd",
    );
    let book_file = folder.join("books/00aa11bb22cc33dd.toml");
    insta::assert_snapshot!(fs::read_to_string(book_file).unwrap(), @r#"
    path = "/books/harbour.epub"
    fingerprint = "00aa11bb22cc33dd"
    title = "The Harbour"
    title_text_direction = "left-to-right"
    last_read = 1800000000
    progress = 0

    [place]
    chapter = 2
    distance_from_chapter_start = 1530
    "#);
}

#[test]
fn written_book_is_read_back_as_it_was() {
    let folder = test_folder::empty();
    let saved_state = SavedState::in_folder(&folder);
    let path = Path::new("/books/harbour.epub");
    write_book_with_place(&folder, path, "00aa");
    let book = saved_state.book(path, &fingerprint("00aa"), &title());
    assert_eq!(book.place.chapter, SAVED_CHAPTER);
    assert_eq!(
        book.place.distance_from_chapter_start,
        SAVED_DISTANCE_FROM_CHAPTER_START
    );
    assert_eq!(
        book.last_read,
        SystemTime::UNIX_EPOCH + SAVED_LAST_READ_SINCE_1970
    );
}

#[test]
fn title_is_read_back_with_text_direction_that_book_set() {
    let folder = test_folder::empty();
    let saved_state = SavedState::in_folder(&folder);
    let path = Path::new("/books/harbour.epub");
    for text_direction in [TextDirection::LeftToRight, TextDirection::RightToLeft] {
        for text in ["Harbour, נמל.", "נמל, Harbour."] {
            let title = Name::new(text.to_string(), Some(text_direction));
            let book = saved_state.book(path, &fingerprint("00aa"), &title);
            saved_state.write_book(&book).unwrap();
            assert_eq!(saved_state.last_book().unwrap().title, title);
        }
    }
}

#[test]
fn title_in_book_file_with_no_text_direction_runs_by_its_first_letter() {
    let folder = test_folder::empty();
    fs::create_dir(folder.join("books")).unwrap();
    fs::write(
        folder.join("books/00aa.toml"),
        r#"
            path = "/books/harbour.epub"
            fingerprint = "00aa"
            title = "נמל, Harbour."
            last_read = 0
            place = { chapter = 0, distance_from_chapter_start = 0 }
        "#,
    )
    .unwrap();
    let book = SavedState::in_folder(&folder).last_book().unwrap();
    assert_eq!(book.title.text_direction, TextDirection::RightToLeft);
}

#[test]
fn book_file_is_replaced_in_one_step_and_leaves_no_other_file() {
    let folder = test_folder::empty();
    let path = Path::new("/books/harbour.epub");
    write_book_with_place(&folder, path, "00aa");
    write_book_with_place(&folder, path, "00aa");
    assert_eq!(
        files_in(&folder.join("books")),
        vec![folder.join("books/00aa.toml")]
    );
}

#[test]
fn book_is_recognised_by_its_path_first_and_its_fingerprint_is_refreshed() {
    let folder = test_folder::empty();
    let saved_state = SavedState::in_folder(&folder);
    let path = Path::new("/books/harbour.epub");
    write_book_with_place(&folder, path, "00aa");
    let new_title = Name::new("A New Title".to_string(), None);
    let book = saved_state.book(path, &fingerprint("99ff"), &new_title);
    assert_eq!(book.place.chapter, SAVED_CHAPTER);
    assert_eq!(book.fingerprint, fingerprint("99ff"));
    assert_eq!(book.title, new_title);
    saved_state.write_book(&book).unwrap();
    assert_eq!(files_in(&folder.join("books")).len(), 1);
}

#[test]
fn book_at_unknown_path_is_recognised_by_its_fingerprint_when_saved_path_is_gone() {
    let folder = test_folder::empty();
    let saved_state = SavedState::in_folder(&folder);
    write_book_with_place(&folder, &folder.join("gone.epub"), "00aa");
    let new_path = folder.join("moved.epub");
    let book = saved_state.book(&new_path, &fingerprint("00aa"), &title());
    assert_eq!(book.place.chapter, SAVED_CHAPTER);
    assert_eq!(book.path, new_path);
    saved_state.write_book(&book).unwrap();
    assert_eq!(files_in(&folder.join("books")).len(), 1);
    assert_eq!(
        saved_state.last_book().map(|book| book.path),
        Some(new_path)
    );
}

#[test]
fn book_with_known_fingerprint_is_new_book_while_saved_path_exists() {
    let folder = test_folder::empty();
    let saved_state = SavedState::in_folder(&folder);
    let original = folder.join("original.epub");
    fs::write(&original, "a book").unwrap();
    write_book_with_place(&folder, &original, "00aa");
    let copy = saved_state.book(&folder.join("copy.epub"), &fingerprint("00aa"), &title());
    assert_eq!(copy.place, Place::default());
    saved_state.write_book(&copy).unwrap();
    assert_eq!(
        files_in(&folder.join("books")),
        vec![
            folder.join("books/00aa-2.toml"),
            folder.join("books/00aa.toml")
        ]
    );
    let original_again = saved_state.book(&original, &fingerprint("00aa"), &title());
    assert_eq!(original_again.place.chapter, SAVED_CHAPTER);
}

#[test]
fn book_file_that_cannot_be_read_is_ignored() {
    let folder = test_folder::empty();
    let saved_state = SavedState::in_folder(&folder);
    let path = Path::new("/books/harbour.epub");
    write_book_with_place(&folder, path, "00aa");
    fs::write(folder.join("books/00aa.toml"), "path = [not toml").unwrap();
    assert_eq!(saved_state.last_book(), None);
    let book = saved_state.book(path, &fingerprint("00aa"), &title());
    assert_eq!(book.place, Place::default());
}

#[test]
fn book_file_with_progress_above_100_fails_to_read() {
    let folder = test_folder::empty();
    let saved_state = SavedState::in_folder(&folder);
    write_book_with_place(&folder, Path::new("/books/harbour.epub"), "00aa");
    let book_file = folder.join("books/00aa.toml");
    let written = fs::read_to_string(&book_file).unwrap();
    for (progress, is_read) in [(100, true), (101, false)] {
        let edited = written.replace("progress = 0", &format!("progress = {progress}"));
        assert_ne!(edited, written);
        fs::write(&book_file, edited).unwrap();
        assert_eq!(saved_state.last_book().is_some(), is_read);
    }
}

#[test]
fn text_size_and_theme_are_defaults_until_they_are_written() {
    let folder = test_folder::empty();
    let mut saved_state = SavedState::in_folder(&folder);
    assert_eq!(saved_state.for_all_books(), ForAllBooks::default());
    assert_eq!(ForAllBooks::default().theme, Theme::Dark);
    let chosen = ForAllBooks {
        text_size: Pixels(21.0),
        theme: Theme::Light,
    };
    saved_state.write_for_all_books(chosen).unwrap();
    assert_eq!(SavedState::in_folder(&folder).for_all_books(), chosen);
    insta::assert_snapshot!(fs::read_to_string(folder.join("all-books.toml")).unwrap(), @r#"
    text_size = 21.0
    theme = "light"
    "#);
}

#[test]
fn file_for_all_books_that_cannot_be_read_gives_defaults() {
    let folder = test_folder::empty();
    fs::write(folder.join("all-books.toml"), "text_size = \"large\"").unwrap();
    assert_eq!(
        SavedState::in_folder(&folder).for_all_books(),
        ForAllBooks::default()
    );
}

#[test]
fn missing_entry_for_all_books_keeps_its_default() {
    let folder = test_folder::empty();
    fs::write(folder.join("all-books.toml"), "theme = \"light\"").unwrap();
    assert_eq!(
        SavedState::in_folder(&folder).for_all_books(),
        ForAllBooks {
            theme: Theme::Light,
            ..ForAllBooks::default()
        }
    );
}

#[test]
fn marks_are_in_book_file_and_come_back() {
    let folder = test_folder::empty();
    let saved_state = SavedState::in_folder(&folder);
    let book_path = Path::new("/books/harbour.epub");
    let mut book = saved_state.book(book_path, &fingerprint("00aa11bb22cc33dd"), &title());
    let mark_place = Place {
        chapter: SAVED_CHAPTER,
        distance_from_chapter_start: SAVED_DISTANCE_FROM_CHAPTER_START,
    };
    book.marks.insert(MarkLetter::of('h').unwrap(), mark_place);
    book.marks
        .insert(MarkLetter::of('a').unwrap(), Place::default());
    saved_state.write_book(&book).unwrap();
    let book_file = folder.join("books/00aa11bb22cc33dd.toml");
    insta::assert_snapshot!(fs::read_to_string(&book_file).unwrap(), @r#"
    path = "/books/harbour.epub"
    fingerprint = "00aa11bb22cc33dd"
    title = "The Harbour"
    title_text_direction = "left-to-right"
    last_read = 0
    progress = 0

    [place]
    chapter = 0
    distance_from_chapter_start = 0

    [marks.a]
    chapter = 0
    distance_from_chapter_start = 0

    [marks.h]
    chapter = 2
    distance_from_chapter_start = 1530
    "#);
    let read_again = saved_state.book(book_path, &fingerprint("00aa11bb22cc33dd"), &title());
    assert_eq!(read_again.marks, book.marks);
}

#[test]
fn mark_in_book_file_with_no_lowercase_letter_is_left_out() {
    let folder = test_folder::empty();
    let saved_state = SavedState::in_folder(&folder);
    let book_path = Path::new("/books/harbour.epub");
    let book = saved_state.book(book_path, &fingerprint("00aa11bb22cc33dd"), &title());
    saved_state.write_book(&book).unwrap();
    let book_file = folder.join("books/00aa11bb22cc33dd.toml");
    let mut text = fs::read_to_string(&book_file).unwrap();
    text.push_str(
        "\n[marks.A]\nchapter = 1\ndistance_from_chapter_start = 2\n\n[marks.b]\nchapter = 1\ndistance_from_chapter_start = 2\n",
    );
    fs::write(&book_file, text).unwrap();
    let read_again = saved_state.book(book_path, &fingerprint("00aa11bb22cc33dd"), &title());
    let letters: String = read_again
        .marks
        .keys()
        .map(|letter| letter.character())
        .collect();
    assert_eq!(letters, "b");
}

#[test]
fn text_size_outside_its_limits_is_read_as_nearest_limit_and_counts_as_written() {
    for (written, read) in [(4.0, 10.0), (100.0, 40.0)] {
        let folder = test_folder::empty();
        fs::write(
            folder.join("all-books.toml"),
            format!("text_size = {written:?}"),
        )
        .unwrap();
        let mut saved_state = SavedState::in_folder(&folder);
        let for_all_books = saved_state.for_all_books();
        assert_eq!(for_all_books.text_size, Pixels(read));
        let current = Current {
            book: None,
            for_all_books,
        };
        let wake_at = saved_state.after_event(test_time(), Cause::Key, &current);
        assert_eq!(wake_at, None);
    }
}

#[test]
fn text_size_that_is_no_number_gives_defaults() {
    let folder = test_folder::empty();
    fs::write(folder.join("all-books.toml"), "text_size = nan").unwrap();
    assert_eq!(
        SavedState::in_folder(&folder).for_all_books(),
        ForAllBooks::default()
    );
}

struct BookInHand {
    found: SavedBook,
    place: Place,
    marks: Marks,
    percent_counts: Cell<usize>,
}

impl BookInHand {
    fn new(saved_state: &SavedState, fingerprint_text: &str) -> BookInHand {
        let path = Path::new("/books/harbour.epub");
        let found = saved_state.book(path, &fingerprint(fingerprint_text), &title());
        BookInHand {
            place: found.place,
            marks: found.marks.clone(),
            found,
            percent_counts: Cell::new(0),
        }
    }

    fn current(&self) -> Current<'_> {
        Current {
            book: Some(CurrentBook {
                found: &self.found,
                place: self.place,
                marks: &self.marks,
                count_percent: Box::new(|| {
                    self.percent_counts.set(self.percent_counts.get() + 1);
                    counted_percent()
                }),
            }),
            for_all_books: ForAllBooks::default(),
        }
    }

    fn move_to(&mut self, characters: usize) {
        self.place.distance_from_chapter_start = CharacterCount(characters);
    }
}

fn later(now: Time, duration: Duration) -> Time {
    Time {
        monotonic: now.monotonic + duration,
        wall_clock: now.wall_clock + duration,
    }
}

fn saved_place(folder: &Path) -> Option<Place> {
    SavedState::in_folder(folder)
        .last_book()
        .map(|book| book.place)
}

#[test]
fn key_starts_wait_again_and_other_event_does_not() {
    let folder = test_folder::empty();
    let mut saved_state = SavedState::in_folder(&folder);
    let mut book = BookInHand::new(&saved_state, "00aa");
    let start = test_time();
    book.move_to(10);
    let first_due = saved_state.after_event(start, Cause::Key, &book.current());
    assert_eq!(first_due, Some(start.monotonic + WAIT_AFTER_LAST_KEY));
    let half_way = later(start, WAIT_AFTER_LAST_KEY / 2);
    book.move_to(20);
    let after_other_event = saved_state.after_event(half_way, Cause::Other, &book.current());
    assert_eq!(after_other_event, first_due);
    let after_key = saved_state.after_event(half_way, Cause::Key, &book.current());
    assert_eq!(after_key, Some(half_way.monotonic + WAIT_AFTER_LAST_KEY));
    let at_first_due = later(start, WAIT_AFTER_LAST_KEY);
    let still_due = saved_state.after_event(at_first_due, Cause::Other, &book.current());
    assert_eq!(still_due, after_key);
    assert_eq!(saved_place(&folder), None);
    let at_second_due = later(half_way, WAIT_AFTER_LAST_KEY);
    let after_write = saved_state.after_event(at_second_due, Cause::Other, &book.current());
    assert_eq!(after_write, None);
    assert_eq!(saved_place(&folder), Some(book.place));
}

#[test]
fn values_changed_back_to_written_ones_wait_for_no_write() {
    let mut saved_state = SavedState::in_folder(&test_folder::empty());
    let mut book = BookInHand::new(&saved_state, "00aa");
    let now = test_time();
    book.move_to(10);
    saved_state.write_now(now, &book.current());
    book.move_to(20);
    assert!(
        saved_state
            .after_event(now, Cause::Key, &book.current())
            .is_some()
    );
    book.move_to(10);
    assert_eq!(
        saved_state.after_event(now, Cause::Key, &book.current()),
        None
    );
}

#[test]
fn percent_is_counted_only_once_place_moved() {
    let mut saved_state = SavedState::in_folder(&test_folder::empty());
    let mut book = BookInHand::new(&saved_state, "00aa");
    let now = test_time();
    saved_state.write_now(now, &book.current());
    book.marks.insert(MarkLetter::of('a').unwrap(), book.place);
    saved_state.write_now(now, &book.current());
    assert_eq!(book.percent_counts.get(), 0);
    book.move_to(10);
    saved_state.write_now(now, &book.current());
    saved_state.write_now(now, &book.current());
    assert_eq!(book.percent_counts.get(), 1);
    assert_eq!(saved_state.last_book().unwrap().progress, counted_percent());
}

#[test]
fn percent_is_counted_once_for_written_book_whose_file_changed() {
    let mut saved_state = SavedState::in_folder(&test_folder::empty());
    let now = test_time();
    saved_state.write_now(now, &BookInHand::new(&saved_state, "00aa").current());
    let changed = BookInHand::new(&saved_state, "99ff");
    saved_state.write_now(now, &changed.current());
    saved_state.write_now(now, &changed.current());
    assert_eq!(changed.percent_counts.get(), 1);
}

#[test]
fn book_written_last_is_last_book_though_clock_went_back() {
    let folder = test_folder::empty();
    write_book_with_place(&folder, Path::new("/books/island.epub"), "11bb");
    let mut saved_state = SavedState::in_folder(&folder);
    let before_other_book = Time {
        wall_clock: SystemTime::UNIX_EPOCH,
        ..test_time()
    };
    let book = BookInHand::new(&saved_state, "00aa");
    saved_state.write_now(before_other_book, &book.current());
    assert_eq!(saved_state.last_book().unwrap().path, book.found.path);
}

#[test]
fn mark_set_and_nothing_else_is_written_after_wait() {
    let mut session = TestSession::open();
    let saved_marks = |session: &TestSession| {
        let book = SavedState::in_folder(&session.data_folder).last_book();
        book.unwrap().marks.len()
    };
    session.press("ma");
    session.wait(SHORTER_THAN_WAIT_BEFORE_WRITE);
    assert_eq!(saved_marks(&session), 0);
    session.wait(REMAINING_WAIT_BEFORE_WRITE);
    assert_eq!(saved_marks(&session), 1);
    assert!(session.wake_at.is_none());
}

#[test]
fn place_survives_restart() {
    let mut session = TestSession::open();
    session.press("jj");
    let third_page = session.first_line();
    session.press("q");
    assert_eq!(session.start_again().first_line(), third_page);
}

#[test]
fn place_in_later_chapter_survives_restart() {
    let mut session = TestSession::open();
    session.turn_to_page_starting_with("The Crossing");
    session.press("j");
    let page_in_second_chapter = session.first_line();
    session.send(Event::CloseRequested);
    assert_eq!(session.start_again().first_line(), page_in_second_chapter);
}

#[test]
fn place_is_written_one_second_after_last_key() {
    let mut session = TestSession::open();
    session.press("j");
    session.wait(SHORTER_THAN_WAIT_BEFORE_WRITE);
    session.press("j");
    let third_page = session.first_line();
    session.wait(SHORTER_THAN_WAIT_BEFORE_WRITE);
    assert_eq!(session.start_again().first_line(), "The Harbour");
    session.wait(REMAINING_WAIT_BEFORE_WRITE);
    assert_eq!(session.start_again().first_line(), third_page);
}

#[test]
fn session_asks_for_no_wake_when_nothing_is_unsaved() {
    let mut session = TestSession::open();
    assert!(session.wake_at.is_none());
    session.press("j");
    assert!(session.wake_at.is_some());
    session.wait(SHORTER_THAN_WAIT_BEFORE_WRITE + REMAINING_WAIT_BEFORE_WRITE);
    assert!(session.wake_at.is_none());
}

#[test]
fn ctrl_r_switches_theme_for_all_books() {
    let mut session = TestSession::open();
    assert_eq!(session.view().theme, Theme::Dark);
    session.press_control('r');
    assert_eq!(session.view().theme, Theme::Light);
    session.wait(SHORTER_THAN_WAIT_BEFORE_WRITE + REMAINING_WAIT_BEFORE_WRITE);
    let other_book = session.open_another_book(&test_book::zipped("page-structure"));
    assert_eq!(other_book.view().theme, Theme::Light);
    session.press_control('r');
    assert_eq!(session.view().theme, Theme::Dark);
}

#[test]
fn marks_are_saved_for_each_book() {
    let mut session = TestSession::open();
    session.press("jjma]]mb");
    session.wait(Duration::from_secs(1));
    let mut started_again = session.start_again();
    assert_eq!(started_again.marks(), "ab");
    started_again.press("'a");
    session.press("'a");
    assert_eq!(started_again.place(), session.place());
    let mut another_book = session.open_another_book(&test_book::zipped("page-structure"));
    assert_eq!(another_book.marks(), "");
}

#[test]
fn deleted_mark_is_gone_after_restart() {
    let mut session = TestSession::open();
    session.press("mamb");
    session.run("delmarks a");
    session.press("q");
    assert_eq!(session.start_again().marks(), "b");
}

#[test]
fn wake_that_writes_saved_state_changes_nothing_to_draw() {
    let mut session = TestSession::open();
    session.press("j");
    let response = session
        .wait(SHORTER_THAN_WAIT_BEFORE_WRITE + REMAINING_WAIT_BEFORE_WRITE)
        .expect("the saved state is not due");
    assert_eq!(response.view_change, view::Change::Unchanged);
}
