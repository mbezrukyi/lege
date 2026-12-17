use std::fs;
use std::path::{Path, PathBuf};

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

struct Shelf {
    folder: PathBuf,
    three_chapters: PathBuf,
    harbour: PathBuf,
    no_contents: PathBuf,
    page_of_the_harbour: String,
}

fn book_in(folder: &Path, test_book_name: &str, file_name: &str) -> PathBuf {
    fs::create_dir_all(folder).unwrap();
    let path = folder.join(file_name);
    fs::copy(test_book::zipped(test_book_name), &path).unwrap();
    path
}

fn reader_of_three_books() -> (TestReader, Shelf) {
    let folder = fs::canonicalize(test_folder::empty()).unwrap();
    let three_chapters = book_in(&folder, "three-chapters", "three.epub");
    let harbour = book_in(&folder.join("lent"), "nested-contents", "harbour.epub");
    let no_contents = book_in(&folder, "no-contents", "plain.epub");
    let mut reader = TestReader::start(Start::Path(three_chapters.clone()));
    reader.press("shift-g");
    reader.open_by_its_typed_path(&harbour);
    reader.type_keys("]]]]jma");
    let page_of_the_harbour = reader.lines_of_the_page();
    reader.open_by_its_typed_path(&no_contents);
    (
        reader,
        Shelf {
            folder,
            three_chapters,
            harbour,
            no_contents,
            page_of_the_harbour,
        },
    )
}

fn rows(reader: &mut TestReader) -> Vec<String> {
    reader
        .words_of_the_window()
        .lines()
        .skip_while(|line| *line != "recent books" && !line.starts_with("file picker"))
        .skip(1)
        .map(str::to_string)
        .collect()
}

#[test]
fn b_opens_recent_books_most_recent_first_with_the_state_mark_of_each_book() {
    let (mut reader, _) = reader_of_three_books();
    reader.press("b");
    insta::assert_snapshot!(reader.words_of_the_window());
}

#[test]
fn enter_opens_the_selected_book_at_its_saved_place_in_place_of_the_open_book() {
    let (mut reader, shelf) = reader_of_three_books();
    reader.type_keys("bj");
    reader.press("enter");
    assert_eq!(reader.words_of_the_window(), "a page\n");
    assert_eq!(reader.title(), "A Year at the Harbour");
    assert_eq!(reader.lines_of_the_page(), shelf.page_of_the_harbour);
    reader.press("b");
    assert!(rows(&mut reader)[0].starts_with("> A Year at the Harbour, read to "));
}

#[test]
fn enter_on_the_open_book_only_closes_recent_books() {
    let (mut reader, _) = reader_of_three_books();
    let page = reader.lines_of_the_page();
    reader.press("b");
    reader.press("enter");
    assert_eq!(reader.words_of_the_window(), "a page\n");
    assert_eq!(reader.title(), "No Contents");
    assert_eq!(reader.lines_of_the_page(), page);
}

#[test]
fn dd_removes_the_row_and_leaves_the_file_which_opens_as_a_new_book_next_time() {
    let (mut reader, shelf) = reader_of_three_books();
    reader.type_keys("bjdd");
    assert_eq!(
        rows(&mut reader),
        ["  No Contents, not started", "> Three Chapters, finished"]
    );
    assert!(shelf.harbour.exists());
    reader.press("escape");
    reader.open_by_its_typed_path(&shelf.harbour);
    assert_ne!(reader.lines_of_the_page(), shelf.page_of_the_harbour);
    reader.press("b");
    assert_eq!(rows(&mut reader)[0], "> A Year at the Harbour, not started");
    reader.press("escape");
    reader.type_keys("'a");
    assert_eq!(
        reader.words_of_the_window(),
        "a page\ncommand box: 'a, error: mark not set\n"
    );
}

#[test]
fn dd_on_the_open_book_keeps_its_row_and_says_why() {
    let (mut reader, _) = reader_of_three_books();
    reader.type_keys("bdd");
    assert_eq!(
        reader.words_of_the_window().lines().nth(1),
        Some("command box: dd, error: the open book stays in recent books")
    );
    assert_eq!(rows(&mut reader).len(), 3);
}

#[test]
fn slash_narrows_recent_books_by_name_and_shows_the_typed_text_on_top() {
    let (mut reader, _) = reader_of_three_books();
    reader.type_keys("b/ch");
    assert_eq!(
        rows(&mut reader),
        ["narrowed by: ch|", "> Three Chapters, finished"]
    );
    reader.press("enter");
    assert_eq!(
        rows(&mut reader),
        ["narrowed by: ch", "> Three Chapters, finished"]
    );
    reader.press("enter");
    assert_eq!(reader.words_of_the_window(), "a page\n");
    assert_eq!(reader.title(), "Three Chapters");
}

#[test]
fn escape_while_typing_brings_every_row_back_and_a_second_escape_closes_recent_books() {
    let (mut reader, _) = reader_of_three_books();
    reader.type_keys("b/ch");
    reader.press("escape");
    assert_eq!(rows(&mut reader).len(), 3);
    reader.press("escape");
    assert_eq!(reader.words_of_the_window(), "a page\n");
}

#[test]
fn only_escape_closes_recent_books_over_a_book() {
    let (mut reader, _) = reader_of_three_books();
    reader.press("b");
    let open_recent_books = reader.words_of_the_window();
    reader.type_keys("bt?q:o");
    assert!(reader.is_open());
    assert_eq!(reader.words_of_the_window(), open_recent_books);
    reader.press("escape");
    assert_eq!(reader.words_of_the_window(), "a page\n");
}

#[test]
fn recent_books_opens_by_the_name_of_its_command() {
    let (mut reader, _) = reader_of_three_books();
    reader.type_keys(":recent");
    reader.press("enter");
    assert_eq!(rows(&mut reader).len(), 3);
}

#[test]
fn with_no_book_ever_opened_b_shows_a_message_and_no_box() {
    let mut reader = TestReader::start(Start::LastBook);
    reader.press("b");
    assert_eq!(
        reader.words_of_the_window(),
        format!("{HINTS_OF_THE_EMPTY_WINDOW}command box, message: there are no recent books\n")
    );
}

#[test]
fn enter_on_a_moved_book_opens_the_file_picker_in_its_old_folder_and_the_picked_file_takes_its_place_and_marks()
 {
    let (mut reader, shelf) = reader_of_three_books();
    let new_path = shelf.folder.join("lent/year.epub");
    fs::rename(&shelf.harbour, &new_path).unwrap();
    fs::copy(
        &shelf.three_chapters,
        shelf.folder.join("lent/another.epub"),
    )
    .unwrap();
    reader.type_keys("bj");
    assert_eq!(
        rows(&mut reader),
        [
            "  No Contents, not started",
            "> A Year at the Harbour, moved",
            "  Three Chapters, finished"
        ]
    );
    reader.press("enter");
    assert_eq!(
        reader.words_of_the_window(),
        format!(
            "a page\nfile picker in {}\n> another.epub\n  year.epub\n",
            shelf.folder.join("lent").display()
        )
    );
    reader.press("j");
    reader.press("enter");
    assert_eq!(reader.words_of_the_window(), "a page\n");
    assert_eq!(reader.lines_of_the_page(), shelf.page_of_the_harbour);
    reader.type_keys("gg'a");
    assert_eq!(reader.lines_of_the_page(), shelf.page_of_the_harbour);
    reader.press("b");
    assert_eq!(rows(&mut reader).len(), 3);
    assert!(rows(&mut reader)[0].starts_with("> A Year at the Harbour, read to "));
}

#[test]
fn a_file_of_another_book_takes_the_place_of_a_moved_book_and_a_place_past_its_end_is_its_last_page()
 {
    let (mut reader, shelf) = reader_of_three_books();
    let mut reader_of_the_last_page = TestReader::start(Start::Path(shelf.three_chapters.clone()));
    reader_of_the_last_page.press("shift-g");
    let last_page_of_three_chapters = reader_of_the_last_page.lines_of_the_page();
    fs::remove_file(&shelf.harbour).unwrap();
    fs::copy(
        &shelf.three_chapters,
        shelf.folder.join("lent/another.epub"),
    )
    .unwrap();
    reader.type_keys("bj");
    reader.press("enter");
    reader.press("enter");
    assert_eq!(reader.title(), "Three Chapters");
    assert_eq!(reader.lines_of_the_page(), last_page_of_three_chapters);
    reader.press("b");
    assert_eq!(
        rows(&mut reader),
        [
            "> Three Chapters, finished",
            "  No Contents, not started",
            "  Three Chapters, finished"
        ]
    );
}

#[test]
fn the_file_picker_for_a_moved_book_opens_in_the_nearest_folder_above_that_still_exists() {
    let (mut reader, shelf) = reader_of_three_books();
    fs::remove_dir_all(shelf.folder.join("lent")).unwrap();
    reader.type_keys("bj");
    reader.press("enter");
    assert_eq!(
        reader.words_of_the_window(),
        format!(
            "a page\nfile picker in {}\n> plain.epub\n  three.epub\n",
            shelf.folder.display()
        )
    );
}

#[test]
fn escape_in_the_file_picker_for_a_moved_book_goes_back_to_recent_books() {
    let (mut reader, shelf) = reader_of_three_books();
    fs::remove_file(&shelf.harbour).unwrap();
    reader.type_keys("bj");
    let recent_books = reader.words_of_the_window();
    reader.press("enter");
    reader.press("escape");
    assert_eq!(reader.words_of_the_window(), recent_books);
}

#[test]
fn when_the_last_book_has_moved_lege_starts_on_recent_books_with_the_next_book_selected() {
    let (mut reader, shelf) = reader_of_three_books();
    reader.press("q");
    fs::remove_file(&shelf.no_contents).unwrap();
    let mut started_again = reader.start_again_with(Start::LastBook);
    let recent_books_with_no_book_behind = started_again.words_of_the_window();
    assert!(
        recent_books_with_no_book_behind.starts_with(&format!(
            "{HINTS_OF_THE_EMPTY_WINDOW}recent books\n  No Contents, moved\n> A Year at the Harbour, read to "
        )),
        "{recent_books_with_no_book_behind}"
    );
    assert_eq!(started_again.title(), "lege");
    started_again.press("enter");
    assert_eq!(started_again.words_of_the_window(), "a page\n");
    assert_eq!(started_again.lines_of_the_page(), shelf.page_of_the_harbour);
    started_again.press("b");
    started_again.press("escape");
    assert_eq!(started_again.words_of_the_window(), "a page\n");
}

#[test]
fn escape_on_recent_books_with_no_book_behind_shows_empty_window() {
    let (mut reader, shelf) = reader_of_three_books();
    reader.press("q");
    fs::remove_file(&shelf.no_contents).unwrap();
    let mut started_again = reader.start_again_with(Start::LastBook);
    started_again.press("escape");
    assert_eq!(
        started_again.words_of_the_window(),
        HINTS_OF_THE_EMPTY_WINDOW
    );
    started_again.press("q");
    assert!(!started_again.is_open());
}

#[test]
fn when_the_last_book_fails_lege_starts_on_recent_books_with_the_error_and_a_failed_book_keeps_the_box_open()
 {
    let (mut reader, shelf) = reader_of_three_books();
    reader.press("q");
    fs::write(&shelf.no_contents, "notes of a reader\n").unwrap();
    let mut started_again = reader.start_again_with(Start::LastBook);
    let words = started_again.words_of_the_window();
    assert!(
        words.starts_with(&format!(
            "{HINTS_OF_THE_EMPTY_WINDOW}command box, error: lege opens only EPUB books\n\
             recent books\n  No Contents, not started\n> A Year at the Harbour, read to "
        )),
        "{words}"
    );
    started_again.press("k");
    let recent_books_with_no_error = started_again.words_of_the_window();
    assert!(!recent_books_with_no_error.contains("error"));
    started_again.press("enter");
    assert_eq!(
        started_again.words_of_the_window(),
        recent_books_with_no_error.replace(
            "recent books\n",
            "command box, error: lege opens only EPUB books\nrecent books\n"
        )
    );
}

#[test]
fn a_book_that_fails_to_open_from_recent_books_leaves_the_book_behind_untouched() {
    let (mut reader, shelf) = reader_of_three_books();
    let page = reader.lines_of_the_page();
    fs::write(&shelf.harbour, "notes of a reader\n").unwrap();
    reader.type_keys("bj");
    reader.press("enter");
    assert_eq!(
        reader
            .words_of_the_window()
            .lines()
            .take(3)
            .collect::<Vec<_>>(),
        [
            "a page",
            "command box, error: lege opens only EPUB books",
            "recent books"
        ]
    );
    assert!(rows(&mut reader)[1].starts_with("> A Year at the Harbour, read to "));
    reader.press("escape");
    assert_eq!(reader.title(), "No Contents");
    assert_eq!(reader.lines_of_the_page(), page);
}

#[test]
fn recent_books_is_drawn_with_every_state_mark_as_its_reference_image() {
    let (mut reader, shelf) = reader_of_three_books();
    let links = book_in(&shelf.folder, "links", "links.epub");
    reader.open_by_its_typed_path(&links);
    reader.open_by_its_typed_path(&shelf.no_contents);
    fs::remove_file(&links).unwrap();
    reader.type_keys("bj");
    assert_matches_reference(
        "recent-books-with-every-state-mark",
        &reader.picture_of_the_window(),
    );
}

#[test]
fn the_state_mark_of_a_book_in_progress_is_drawn_in_the_accent() {
    let mut reader = TestReader::open("nested-contents");
    reader.press("b");
    assert!(rows(&mut reader)[0].ends_with(", not started"));
    assert_eq!(reader.pixel_count_of_the_accent(), 0);
    reader.press("escape");
    reader.type_keys("]]]]jb");
    assert!(rows(&mut reader)[0].contains(", read to "));
    assert!(reader.pixel_count_of_the_accent() > 0);
}

#[test]
fn the_typed_text_that_narrows_recent_books_is_drawn_as_its_reference_image() {
    let (mut reader, _) = reader_of_three_books();
    reader.type_keys("b/h");
    assert_matches_reference(
        "recent-books-narrowed-by-typed-text",
        &reader.picture_of_the_window(),
    );
}
#[test]
fn a_book_opened_after_the_moved_last_book_was_removed_is_the_last_book_at_the_next_start() {
    let (mut reader, shelf) = reader_of_three_books();
    reader.press("q");
    fs::remove_file(&shelf.no_contents).unwrap();
    let mut started_again = reader.start_again_with(Start::LastBook);
    started_again.type_keys("kdd");
    started_again.press("enter");
    assert_eq!(started_again.words_of_the_window(), "a page\n");
    let title = started_again.title();
    started_again.press("q");
    let mut started_once_more = reader.start_again_with(Start::LastBook);
    assert_eq!(started_once_more.words_of_the_window(), "a page\n");
    assert_eq!(started_once_more.title(), title);
}
