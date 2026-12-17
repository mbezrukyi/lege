use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;

use session::Start;

use crate::reference_picture::assert_matches_reference;
use crate::test_window::TestWindow;
use crate::{test_book, test_folder};

const EMPTY_WINDOW_HINTS: &str = "\
o  open a book
:  type a command
q  quit
?  show the keys
";

fn empty_window_with_error(error: &str) -> String {
    format!("{EMPTY_WINDOW_HINTS}command box, error: {error}\n")
}

fn file_that_is_not_epub() -> PathBuf {
    let path = test_folder::empty().join("notes.txt");
    std::fs::write(&path, "notes\n").unwrap();
    path
}

fn book_with_no_read_permission() -> PathBuf {
    let path = test_book::zipped("three-chapters");
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o000)).unwrap();
    path
}

fn assert_does_not_open(path: PathBuf, error: &str) {
    let mut window = TestWindow::start(Start::Path(path));
    assert_eq!(window.words(), empty_window_with_error(error));
    assert_eq!(window.title(), "lege");
    window.press("q");
    assert!(!window.is_open());
    assert!(!window.has_saved_state());
}

#[test]
fn with_no_last_book_empty_window_shows_its_four_hints() {
    let mut window = TestWindow::start(Start::LastBook);
    assert_eq!(window.words(), EMPTY_WINDOW_HINTS);
    assert_eq!(window.title(), "lege");
    assert!(window.light_pixel_share() > 0.0);
}

#[test]
fn q_quits_from_empty_window() {
    let mut window = TestWindow::start(Start::LastBook);
    window.press("q");
    assert!(!window.is_open());
}

#[test]
fn file_that_is_not_epub_shows_that_lege_opens_only_epub_books() {
    assert_does_not_open(file_that_is_not_epub(), "lege opens only EPUB books");
}

#[test]
fn book_with_no_container_file_shows_that_it_is_damaged() {
    assert_does_not_open(test_book::zipped("no-container"), "the book is damaged");
}

#[test]
fn book_where_no_chapter_can_be_read_shows_that_it_is_damaged() {
    assert_does_not_open(
        test_book::zipped("no-chapter-can-be-read"),
        "the book is damaged",
    );
}

#[test]
fn book_with_locked_chapter_shows_that_it_is_locked_by_drm() {
    assert_does_not_open(
        test_book::zipped("locked-by-drm"),
        "the book is locked by DRM",
    );
}

#[test]
fn book_with_no_read_permission_shows_that_file_cannot_be_read() {
    assert_does_not_open(book_with_no_read_permission(), "the file cannot be read");
}

#[test]
fn path_that_does_not_exist_shows_no_such_file() {
    assert_does_not_open(test_folder::empty().join("missing.epub"), "no such file");
}

#[test]
fn book_with_obfuscated_fonts_and_locked_picture_opens_with_no_message() {
    let mut window = TestWindow::open("obfuscated-font-and-locked-picture");
    assert_eq!(window.words(), "a page\n");
    assert_eq!(window.title(), "Obfuscated Font and Locked Picture");
}

#[test]
fn error_is_drawn_in_command_box_under_hints() {
    let mut window = TestWindow::start(Start::Path(test_book::zipped("locked-by-drm")));
    assert_matches_reference("empty-window-with-error", &window.picture());
}

#[test]
fn error_goes_away_on_next_key() {
    let mut window = TestWindow::start(Start::Path(test_book::zipped("locked-by-drm")));
    window.press("j");
    assert_eq!(window.words(), EMPTY_WINDOW_HINTS);
}

#[test]
fn book_that_does_not_open_hides_last_book_and_does_not_replace_it() {
    let mut window = TestWindow::open("three-chapters");
    window.press("q");
    let mut started_with_damaged_book =
        window.start_again_with(Start::Path(test_book::zipped("no-container")));
    assert_eq!(
        started_with_damaged_book.words(),
        empty_window_with_error("the book is damaged")
    );
    started_with_damaged_book.press("q");
    let mut started_with_no_argument = window.start_again_with(Start::LastBook);
    assert_eq!(started_with_no_argument.title(), "Three Chapters");
    assert_eq!(started_with_no_argument.words(), "a page\n");
}
