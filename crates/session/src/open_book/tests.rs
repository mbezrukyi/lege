use std::path::{Path, PathBuf};
use std::time::Duration;

use super::WORDS_FOR_AN_EMPTY_BOOK;
use crate::percent::Percent;
use crate::saved_state::{Current, CurrentBook, SavedBook, SavedState};
use crate::test_session::{
    MORE_TURNS_THAN_ANY_TEST_BOOK_HAS_PAGES, TestSession, WINDOW, test_book, test_folder,
    time_of_the_test,
};
use crate::{Event, Key, Start, View, boxes, command_box};

const LONG_ENOUGH_TO_TELL_TWO_READINGS_APART: Duration = Duration::from_secs(5);
const BOOK_WHERE_EVERY_CHAPTER_IS_EMPTY: &str = "every-chapter-empty";
const ERROR_OF_AN_EMPTY_BOOK: &str = "error: the book is empty";

fn last_book(data_folder: &Path) -> Option<PathBuf> {
    SavedState::in_folder(data_folder)
        .last_book()
        .map(|book| book.path)
}

fn recent_book_count(data_folder: &Path) -> usize {
    SavedState::in_folder(data_folder)
        .books_most_recent_first()
        .len()
}

fn started_on_recent_books() -> TestSession {
    let mut session = TestSession::open();
    session.press("q");
    std::fs::remove_file(session.book_path()).unwrap();
    let mut started_again = TestSession::start(Start::LastBook, &session.data_folder);
    started_again.send(Event::Resized(WINDOW));
    started_again
}

#[test]
fn a_session_shows_no_page_before_it_knows_the_window() {
    let session = TestSession::start_with_no_window("three-chapters");
    assert!(session.view().page.is_none());
    assert_eq!(session.view().title, "Three Chapters");
}

#[test]
fn the_book_opens_at_its_first_page() {
    assert_eq!(TestSession::open().first_line(), "The Harbour");
}

#[test]
fn a_renamed_file_keeps_its_place() {
    let mut session = TestSession::open();
    session.press("jj");
    let third_page = session.first_line();
    session.press("q");
    let new_path = session.book_path().with_extension("renamed.epub");
    std::fs::rename(session.book_path(), &new_path).unwrap();
    assert_eq!(
        session.open_another_book(&new_path).first_line(),
        third_page
    );
}

#[test]
fn a_copy_beside_the_original_is_a_new_book() {
    let mut session = TestSession::open();
    session.press("jj");
    let third_page = session.first_line();
    session.press("q");
    let path_of_copy = session.book_path().with_extension("copy.epub");
    std::fs::copy(session.book_path(), &path_of_copy).unwrap();
    let mut copy = session.open_another_book(&path_of_copy);
    assert_eq!(copy.first_line(), "The Harbour");
    copy.press("jq");
    assert_eq!(session.start_again().first_line(), third_page);
}

#[test]
fn a_book_opened_through_a_link_is_the_same_book() {
    let mut session = TestSession::open();
    session.press("jj");
    let third_page = session.first_line();
    session.press("q");
    let link = session.data_folder.join("link-to-the-book.epub");
    std::os::unix::fs::symlink(session.book_path(), &link).unwrap();
    assert_eq!(session.open_another_book(&link).first_line(), third_page);
}

#[test]
fn a_place_past_the_end_of_a_changed_file_lands_on_the_last_page() {
    let mut last_page_of_shorter_book = TestSession::open_book("page-structure");
    last_page_of_shorter_book.press(&"j".repeat(MORE_TURNS_THAN_ANY_TEST_BOOK_HAS_PAGES));
    let mut session = TestSession::open();
    session.press(&"j".repeat(MORE_TURNS_THAN_ANY_TEST_BOOK_HAS_PAGES));
    session.press("q");
    std::fs::copy(last_page_of_shorter_book.book_path(), session.book_path()).unwrap();
    assert_eq!(
        session.start_again().lines(),
        last_page_of_shorter_book.lines()
    );
}

#[test]
fn the_last_book_is_the_book_read_most_recently() {
    let mut first = TestSession::open();
    assert_eq!(
        last_book(&first.data_folder).as_deref(),
        Some(first.book_path())
    );
    first.wait(LONG_ENOUGH_TO_TELL_TWO_READINGS_APART);
    let mut second = first.open_another_book(&test_book::zipped("page-structure"));
    assert_eq!(
        last_book(&first.data_folder).as_deref(),
        Some(second.book_path())
    );
    second.wait(LONG_ENOUGH_TO_TELL_TWO_READINGS_APART);
    first.now = second.now;
    first.press("j");
    assert_eq!(
        last_book(&first.data_folder).as_deref(),
        Some(second.book_path())
    );
    first.press("q");
    assert_eq!(
        last_book(&first.data_folder).as_deref(),
        Some(first.book_path())
    );
}

#[test]
fn there_is_no_last_book_before_any_book_was_opened() {
    assert_eq!(last_book(&test_folder::empty()), None);
}

#[test]
fn with_no_last_book_the_empty_window_shows_its_four_hints_and_no_error() {
    let session = TestSession::start(Start::LastBook, &test_folder::empty());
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
            ("o", "open a book"),
            (":", "type a command"),
            ("q", "quit"),
            ("?", "show the keys"),
        ]
    );
    assert_eq!(view.title, "lege");
    assert!(view.page.is_none());
    assert_eq!(session.command_box(), "closed");
}

#[test]
fn an_open_book_shows_no_hints() {
    let session = TestSession::start_with_no_window("three-chapters");
    assert!(session.view().hints_of_the_empty_window.is_none());
    assert_eq!(session.command_box(), "closed");
}

#[test]
fn a_path_that_does_not_exist_gives_the_empty_window_with_no_such_file() {
    let data_folder = test_folder::empty();
    let missing = data_folder.join("missing.epub");
    let session = TestSession::start(Start::Path(missing), &data_folder);
    assert!(session.view().hints_of_the_empty_window.is_some());
    assert_eq!(session.command_box(), "error: no such file");
}

#[test]
fn a_folder_gives_the_empty_window_with_no_error() {
    let data_folder = test_folder::empty();
    let session = TestSession::start(Start::Path(data_folder.clone()), &data_folder);
    assert!(session.view().hints_of_the_empty_window.is_some());
    assert_eq!(session.command_box(), "closed");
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
        let mut session = TestSession::start(Start::Path(path.clone()), &data_folder);
        assert_eq!(session.command_box(), format!("error: {words}"), "{path:?}");
        assert!(session.view().hints_of_the_empty_window.is_some());
        session.press_key(Key::Character('q'));
        assert_eq!(last_book(&data_folder), None, "{path:?}");
        assert!(!data_folder.join("books").exists(), "{path:?}");
    }
}

#[test]
fn a_book_with_obfuscated_fonts_opens_with_no_error() {
    let session = TestSession::start_with_no_window("obfuscated-font-and-locked-picture");
    assert!(session.view().hints_of_the_empty_window.is_none());
    assert_eq!(session.command_box(), "closed");
}

#[test]
fn a_last_book_that_was_deleted_starts_on_recent_books_with_no_error() {
    let mut session = TestSession::open();
    session.press("q");
    std::fs::remove_file(session.book_path()).unwrap();
    let started_again = TestSession::start(Start::LastBook, &session.data_folder);
    assert!(matches!(
        started_again.view().shown_box,
        Some(boxes::View::RecentBooks(_))
    ));
    assert_eq!(started_again.command_box(), "closed");
    assert_eq!(
        last_book(&session.data_folder).as_deref(),
        Some(session.book_path())
    );
}

#[test]
fn escape_on_recent_books_at_start_shows_empty_window() {
    let mut session = started_on_recent_books();
    session.press_key(Key::Escape);
    assert_eq!(session.view().shown_box, None);
    assert!(session.view().hints_of_the_empty_window.is_some());
    session.press("b");
    assert!(matches!(
        session.view().shown_box,
        Some(boxes::View::RecentBooks(_))
    ));
}

#[test]
fn q_on_recent_books_at_start_does_nothing() {
    let mut session = started_on_recent_books();
    let view_before = session.view();
    let response = session.press_key(Key::Character('q'));
    assert!(!response.should_quit);
    assert!(session.view() == view_before);
}

#[test]
fn with_no_argument_the_last_book_opens() {
    let mut session = TestSession::open();
    session.press("q");
    let started_again = TestSession::start(Start::LastBook, &session.data_folder);
    assert_eq!(started_again.view().title, "Three Chapters");
}

#[test]
fn new_book_shows_its_page_in_event_that_opens_it() {
    let mut session = TestSession::open();
    let first_line_of_the_book_before = session.first_line();
    let another_book = test_book::zipped("nested-contents");
    session.press(&format!(":open {}", another_book.display()));
    session.press_key(Key::Enter);
    assert_eq!(session.view().title, "A Year at the Harbour");
    assert_ne!(session.first_line(), first_line_of_the_book_before);
}

#[test]
fn a_book_where_every_chapter_is_empty_gives_the_empty_window_and_never_enters_the_saved_state() {
    let data_folder = test_folder::empty();
    let mut session = TestSession::open_at(
        &test_book::zipped(BOOK_WHERE_EVERY_CHAPTER_IS_EMPTY),
        &data_folder,
        time_of_the_test(),
    );
    assert_eq!(session.command_box(), ERROR_OF_AN_EMPTY_BOOK);
    assert!(session.view().hints_of_the_empty_window.is_some());
    assert!(session.view().page.is_none());
    assert_eq!(session.view().title, "lege");
    session.press("q");
    assert_eq!(recent_book_count(&data_folder), 0);
}

#[test]
fn empty_book_opened_from_command_box_leaves_open_book_untouched() {
    let mut session = TestSession::open();
    session.press("j");
    let page_before = session.lines();
    let place_before = session.place();
    let empty_book = test_book::zipped(BOOK_WHERE_EVERY_CHAPTER_IS_EMPTY);
    let typed = format!("open {}", empty_book.display());
    session.run(&typed);
    assert_eq!(
        session.command_box(),
        format!(":{typed}, {ERROR_OF_AN_EMPTY_BOOK}")
    );
    assert_eq!(session.view().title, "Three Chapters");
    assert_eq!(session.lines(), page_before);
    assert_eq!(session.place(), place_before);
    session.press("j");
    assert_ne!(session.lines(), page_before);
    session.press("q");
    assert_eq!(recent_book_count(&session.data_folder), 1);
    assert_eq!(
        last_book(&session.data_folder).as_deref(),
        Some(session.book_path())
    );
}

#[test]
fn a_last_book_that_became_empty_starts_on_recent_books_and_keeps_its_row() {
    let mut session = TestSession::open();
    session.press("jq");
    let place_before = session.place();
    std::fs::copy(
        test_book::zipped(BOOK_WHERE_EVERY_CHAPTER_IS_EMPTY),
        session.book_path(),
    )
    .unwrap();
    let mut started_again =
        TestSession::start_at(Start::LastBook, &session.data_folder, session.now);
    started_again.send(Event::Resized(WINDOW));
    assert_eq!(started_again.command_box(), ERROR_OF_AN_EMPTY_BOOK);
    assert!(matches!(
        started_again.view().shown_box,
        Some(boxes::View::RecentBooks(_))
    ));
    started_again.press("q");
    let saved_book = SavedState::in_folder(&session.data_folder)
        .last_book()
        .unwrap();
    assert_eq!(saved_book.path, session.book_path());
    assert_eq!(saved_book.place, place_before);
}

fn view_with_error(view: View, typed: Option<String>) -> View {
    View {
        command_box: Some(command_box::View::Error {
            typed,
            reason: WORDS_FOR_AN_EMPTY_BOOK.to_string(),
        }),
        ..view
    }
}

fn copy_test_book(test_book_name: &str, path: &Path) {
    std::fs::copy(test_book::zipped(test_book_name), path).unwrap();
}

fn saved_books(data_folder: &Path) -> Vec<SavedBook> {
    SavedState::in_folder(data_folder).books_most_recent_first()
}

#[test]
fn empty_typed_path_changes_only_command_box() {
    let mut session = TestSession::open();
    session.press("j");
    session.search("the");
    session.press_key(Key::Escape);
    let view_before = session.view();
    let typed = format!(
        "open {}",
        test_book::zipped(BOOK_WHERE_EVERY_CHAPTER_IS_EMPTY).display()
    );
    session.run(&typed);
    assert!(session.view() == view_with_error(view_before, Some(format!(":{typed}"))));
}

#[test]
fn empty_book_chosen_in_file_picker_changes_only_command_box() {
    let folder = test_folder::empty();
    let open_path = folder.join("open.epub");
    copy_test_book("three-chapters", &open_path);
    copy_test_book(
        BOOK_WHERE_EVERY_CHAPTER_IS_EMPTY,
        &folder.join("empty.epub"),
    );
    let mut session = TestSession::open_at(&open_path, &test_folder::empty(), time_of_the_test());
    session.press("jo");
    let view_before = session.view();
    assert!(matches!(
        view_before.shown_box,
        Some(boxes::View::FilePicker(_))
    ));
    session.press_key(Key::Enter);
    assert!(session.view() == view_with_error(view_before, None));
    assert_eq!(recent_book_count(&session.data_folder), 1);
}

#[test]
fn empty_book_chosen_in_recent_books_changes_only_command_box() {
    let folder = test_folder::empty();
    let data_folder = test_folder::empty();
    let emptied_path = folder.join("emptied.epub");
    copy_test_book("page-structure", &emptied_path);
    let mut emptied = TestSession::open_at(&emptied_path, &data_folder, time_of_the_test());
    emptied.press("jq");
    let mut session = emptied.open_another_book(&test_book::zipped("three-chapters"));
    copy_test_book(BOOK_WHERE_EVERY_CHAPTER_IS_EMPTY, &emptied_path);
    session.press("bj");
    let view_before = session.view();
    let saved_before = saved_books(&data_folder);
    session.press_key(Key::Enter);
    assert!(session.view() == view_with_error(view_before, None));
    assert_eq!(saved_books(&data_folder), saved_before);
}

#[test]
fn moved_book_pointed_to_empty_book_keeps_both_saved_books() {
    let folder = test_folder::empty();
    let data_folder = test_folder::empty();
    let moved_path = folder.join("moved.epub");
    let emptied_path = folder.join("emptied.epub");
    copy_test_book("three-chapters", &moved_path);
    copy_test_book("page-structure", &emptied_path);
    let mut moved = TestSession::open_at(&moved_path, &data_folder, time_of_the_test());
    moved.press("jq");
    moved.open_another_book(&emptied_path).press("jq");
    std::fs::remove_file(&moved_path).unwrap();
    copy_test_book(BOOK_WHERE_EVERY_CHAPTER_IS_EMPTY, &emptied_path);
    let saved_before = saved_books(&data_folder);
    let mut session = TestSession::start_at(Start::LastBook, &data_folder, moved.now);
    session.send(Event::Resized(WINDOW));
    session.press_key(Key::Enter);
    assert!(matches!(
        session.view().shown_box,
        Some(boxes::View::FilePicker(_))
    ));
    session.press_key(Key::Enter);
    assert_eq!(session.command_box(), ERROR_OF_AN_EMPTY_BOOK);
    assert_eq!(saved_books(&data_folder), saved_before);
}

#[test]
fn book_is_saved_at_once_when_its_first_page_shows() {
    let mut session = TestSession::start_with_no_window("three-chapters");
    assert_eq!(last_book(&session.data_folder), None);
    session.send(Event::Resized(WINDOW));
    assert_eq!(
        last_book(&session.data_folder).as_deref(),
        Some(session.book_path())
    );
    let another_book = test_book::zipped("nested-contents");
    session.run(&format!("open {}", another_book.display()));
    assert_eq!(last_book(&session.data_folder), Some(another_book));
}

#[test]
fn book_closed_before_its_first_page_is_not_saved() {
    let mut session = TestSession::start_with_no_window(BOOK_WHERE_EVERY_CHAPTER_IS_EMPTY);
    session.send(Event::CloseRequested);
    assert_eq!(recent_book_count(&session.data_folder), 0);
}

fn percent_that_no_page_gives() -> Percent {
    Percent::of(99).unwrap()
}

fn saved_percent(session: &TestSession) -> Percent {
    SavedState::in_folder(&session.data_folder)
        .last_book()
        .unwrap()
        .progress
}

fn session_closed_with_percent_that_no_page_gives() -> TestSession {
    let mut session = TestSession::open();
    session.press("jq");
    let mut saved_state = SavedState::in_folder(&session.data_folder);
    let mut found = saved_state.last_book().unwrap();
    found.is_progress_out_of_date = true;
    let current = Current {
        book: Some(CurrentBook {
            found: &found,
            place: found.place,
            marks: &found.marks,
            count_percent: Box::new(percent_that_no_page_gives),
        }),
        for_all_books: saved_state.for_all_books(),
    };
    saved_state.write_now(session.now, &current);
    session
}

#[test]
fn saved_percent_stays_until_place_moves() {
    let session = session_closed_with_percent_that_no_page_gives();
    let mut started_again = session.start_again();
    assert_eq!(saved_percent(&session), percent_that_no_page_gives());
    started_again.press("+q");
    assert_eq!(saved_percent(&session), percent_that_no_page_gives());
    session.start_again().press("jq");
    assert_ne!(saved_percent(&session), percent_that_no_page_gives());
}

#[test]
fn saved_percent_is_counted_again_for_changed_file() {
    let session = session_closed_with_percent_that_no_page_gives();
    copy_test_book("page-structure", session.book_path());
    session.start_again();
    assert_ne!(saved_percent(&session), percent_that_no_page_gives());
}

#[test]
fn open_book_opened_again_keeps_its_newest_place_and_marks() {
    let mut session = TestSession::open();
    session.press("jjma");
    let page_before = session.lines();
    session.run(&format!("open {}", session.book_path().display()));
    assert_eq!(session.lines(), page_before);
    assert_eq!(session.marks(), "a");
}
