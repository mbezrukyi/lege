use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;

use session::Start;

use crate::reference_picture::assert_matches_reference;
use crate::test_reader::TestReader;
use crate::{test_book, test_folder};

const HINTS_OF_THE_EMPTY_WINDOW: &str = "\
o  open a book
:  type a command
q  quit
?  show the keys
";

fn empty_window_with_error(error: &str) -> String {
    format!("{HINTS_OF_THE_EMPTY_WINDOW}command box, error: {error}\n")
}

fn file_that_is_not_an_epub() -> PathBuf {
    let path = test_folder::empty().join("notes.txt");
    std::fs::write(&path, "notes of a reader\n").unwrap();
    path
}

fn book_with_no_permission_to_read_it() -> PathBuf {
    let path = test_book::zipped("three-chapters");
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o000)).unwrap();
    path
}

fn assert_does_not_open(path: PathBuf, error: &str) {
    let mut reader = TestReader::start(Start::Path(path));
    assert_eq!(reader.words_of_the_window(), empty_window_with_error(error));
    assert_eq!(reader.title(), "lege");
    reader.press("q");
    assert!(!reader.is_open());
    assert!(!reader.has_saved_state());
}

#[test]
fn with_no_last_book_the_empty_window_shows_its_four_hints() {
    let mut reader = TestReader::start(Start::LastBook);
    assert_eq!(reader.words_of_the_window(), HINTS_OF_THE_EMPTY_WINDOW);
    assert_eq!(reader.title(), "lege");
    assert!(reader.share_of_pixels_lighter_than_the_ground() > 0.0);
}

#[test]
fn q_quits_from_the_empty_window() {
    let mut reader = TestReader::start(Start::LastBook);
    reader.press("q");
    assert!(!reader.is_open());
}

#[test]
fn a_file_that_is_not_an_epub_shows_that_lege_opens_only_epub_books() {
    assert_does_not_open(file_that_is_not_an_epub(), "lege opens only EPUB books");
}

#[test]
fn a_book_with_no_container_file_shows_that_it_is_damaged() {
    assert_does_not_open(test_book::zipped("no-container"), "the book is damaged");
}

#[test]
fn a_book_where_no_chapter_can_be_read_shows_that_it_is_damaged() {
    assert_does_not_open(
        test_book::zipped("no-chapter-can-be-read"),
        "the book is damaged",
    );
}

#[test]
fn a_book_with_a_locked_chapter_shows_that_it_is_locked_by_drm() {
    assert_does_not_open(
        test_book::zipped("locked-by-drm"),
        "the book is locked by DRM",
    );
}

#[test]
fn a_book_with_no_permission_to_read_it_shows_that_the_file_cannot_be_read() {
    assert_does_not_open(
        book_with_no_permission_to_read_it(),
        "the file cannot be read",
    );
}

#[test]
fn a_path_that_does_not_exist_shows_no_such_file() {
    assert_does_not_open(test_folder::empty().join("missing.epub"), "no such file");
}

#[test]
fn a_book_with_obfuscated_fonts_and_a_locked_picture_opens_with_no_message() {
    let mut reader = TestReader::open("obfuscated-font-and-locked-picture");
    assert_eq!(reader.words_of_the_window(), "a page\n");
    assert_eq!(reader.title(), "Obfuscated Font and Locked Picture");
}

#[test]
fn an_error_is_drawn_in_the_command_box_under_the_hints() {
    let mut reader = TestReader::start(Start::Path(test_book::zipped("locked-by-drm")));
    assert_matches_reference(
        "the-empty-window-with-an-error",
        &reader.picture_of_the_window(),
    );
}

#[test]
fn an_error_goes_away_on_the_next_key() {
    let mut reader = TestReader::start(Start::Path(test_book::zipped("locked-by-drm")));
    reader.press("j");
    assert_eq!(reader.words_of_the_window(), HINTS_OF_THE_EMPTY_WINDOW);
}

#[test]
fn a_book_that_does_not_open_hides_the_last_book_and_does_not_replace_it() {
    let mut reader = TestReader::open("three-chapters");
    reader.press("q");
    let mut started_with_a_damaged_book =
        reader.start_again_with(Start::Path(test_book::zipped("no-container")));
    assert_eq!(
        started_with_a_damaged_book.words_of_the_window(),
        empty_window_with_error("the book is damaged")
    );
    started_with_a_damaged_book.press("q");
    let mut started_with_no_argument = reader.start_again_with(Start::LastBook);
    assert_eq!(started_with_no_argument.title(), "Three Chapters");
    assert_eq!(started_with_no_argument.words_of_the_window(), "a page\n");
}
