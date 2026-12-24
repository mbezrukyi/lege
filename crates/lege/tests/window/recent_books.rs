use std::fs;
use std::path::{Path, PathBuf};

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

struct Shelf {
    folder: PathBuf,
    three_chapters: PathBuf,
    harbour: PathBuf,
    no_contents: PathBuf,
    harbour_page: String,
}

fn book_in(folder: &Path, test_book_name: &str, file_name: &str) -> PathBuf {
    fs::create_dir_all(folder).unwrap();
    let path = folder.join(file_name);
    fs::copy(test_book::zipped(test_book_name), &path).unwrap();
    path
}

fn window_with_three_books() -> (TestWindow, Shelf) {
    let folder = fs::canonicalize(test_folder::empty()).unwrap();
    let three_chapters = book_in(&folder, "three-chapters", "three.epub");
    let harbour = book_in(&folder.join("lent"), "nested-contents", "harbour.epub");
    let no_contents = book_in(&folder, "no-contents", "plain.epub");
    let mut window = TestWindow::start(Start::Path(three_chapters.clone()));
    window.press("shift-g");
    window.open_typed_path(&harbour);
    window.type_keys("]]]]jma");
    let harbour_page = window.page_lines();
    window.open_typed_path(&no_contents);
    (
        window,
        Shelf {
            folder,
            three_chapters,
            harbour,
            no_contents,
            harbour_page,
        },
    )
}

fn rows(window: &mut TestWindow) -> Vec<String> {
    window
        .words()
        .lines()
        .skip_while(|line| *line != "recent books" && !line.starts_with("file picker"))
        .skip(1)
        .map(str::to_string)
        .collect()
}

#[test]
fn b_opens_recent_books_most_recent_first_with_state_mark_for_each_book() {
    let (mut window, _) = window_with_three_books();
    window.press("b");
    insta::assert_snapshot!(window.words());
}

#[test]
fn enter_replaces_open_book_with_selected_book_at_its_saved_place() {
    let (mut window, shelf) = window_with_three_books();
    window.type_keys("bj");
    window.press("enter");
    assert_eq!(window.words(), "a page\n");
    assert_eq!(window.title(), "A Year at the Harbour");
    assert_eq!(window.page_lines(), shelf.harbour_page);
    window.press("b");
    assert!(rows(&mut window)[0].starts_with("> A Year at the Harbour, read to "));
}

#[test]
fn enter_on_open_book_only_closes_recent_books() {
    let (mut window, _) = window_with_three_books();
    let page = window.page_lines();
    window.press("b");
    window.press("enter");
    assert_eq!(window.words(), "a page\n");
    assert_eq!(window.title(), "No Contents");
    assert_eq!(window.page_lines(), page);
}

#[test]
fn dd_removes_row_and_leaves_file_which_opens_as_new_book_next_time() {
    let (mut window, shelf) = window_with_three_books();
    window.type_keys("bjdd");
    assert_eq!(
        rows(&mut window),
        ["  No Contents, not started", "> Three Chapters, finished"]
    );
    assert!(shelf.harbour.exists());
    window.press("escape");
    window.open_typed_path(&shelf.harbour);
    assert_ne!(window.page_lines(), shelf.harbour_page);
    window.press("b");
    assert_eq!(rows(&mut window)[0], "> A Year at the Harbour, not started");
    window.press("escape");
    window.type_keys("'a");
    assert_eq!(
        window.words(),
        "a page\ncommand box: 'a, error: mark not set\n"
    );
}

#[test]
fn dd_on_open_book_keeps_its_row_and_says_why() {
    let (mut window, _) = window_with_three_books();
    window.type_keys("bdd");
    assert_eq!(
        window.words().lines().nth(1),
        Some("command box: dd, error: the open book stays in recent books")
    );
    assert_eq!(rows(&mut window).len(), 3);
}

#[test]
fn slash_narrows_recent_books_by_name_and_shows_typed_text_on_top() {
    let (mut window, _) = window_with_three_books();
    window.type_keys("b/ch");
    assert_eq!(
        rows(&mut window),
        ["narrowed by: ch|", "> Three Chapters, finished"]
    );
    window.press("enter");
    assert_eq!(
        rows(&mut window),
        ["narrowed by: ch", "> Three Chapters, finished"]
    );
    window.press("enter");
    assert_eq!(window.words(), "a page\n");
    assert_eq!(window.title(), "Three Chapters");
}

#[test]
fn escape_while_typing_brings_every_row_back_and_second_escape_closes_recent_books() {
    let (mut window, _) = window_with_three_books();
    window.type_keys("b/ch");
    window.press("escape");
    assert_eq!(rows(&mut window).len(), 3);
    window.press("escape");
    assert_eq!(window.words(), "a page\n");
}

#[test]
fn only_escape_closes_recent_books_over_book() {
    let (mut window, _) = window_with_three_books();
    window.press("b");
    let open_recent_books = window.words();
    window.type_keys("bt?q:o");
    assert!(window.is_open());
    assert_eq!(window.words(), open_recent_books);
    window.press("escape");
    assert_eq!(window.words(), "a page\n");
}

#[test]
fn recent_books_opens_by_its_command_name() {
    let (mut window, _) = window_with_three_books();
    window.type_keys(":recent");
    window.press("enter");
    assert_eq!(rows(&mut window).len(), 3);
}

#[test]
fn with_no_book_ever_opened_b_shows_message_and_no_box() {
    let mut window = TestWindow::start(Start::LastBook);
    window.press("b");
    assert_eq!(
        window.words(),
        format!("{EMPTY_WINDOW_HINTS}command box, message: there are no recent books\n")
    );
}

#[test]
fn enter_on_moved_book_opens_file_picker_in_its_old_folder_and_picked_file_takes_its_place_and_marks()
 {
    let (mut window, shelf) = window_with_three_books();
    let new_path = shelf.folder.join("lent/year.epub");
    fs::rename(&shelf.harbour, &new_path).unwrap();
    fs::copy(
        &shelf.three_chapters,
        shelf.folder.join("lent/another.epub"),
    )
    .unwrap();
    window.type_keys("bj");
    assert_eq!(
        rows(&mut window),
        [
            "  No Contents, not started",
            "> A Year at the Harbour, moved",
            "  Three Chapters, finished"
        ]
    );
    window.press("enter");
    assert_eq!(
        window.words(),
        format!(
            "a page\nfile picker in {}\n> another.epub\n  year.epub\n",
            shelf.folder.join("lent").display()
        )
    );
    window.press("j");
    window.press("enter");
    assert_eq!(window.words(), "a page\n");
    assert_eq!(window.page_lines(), shelf.harbour_page);
    window.type_keys("gg'a");
    assert_eq!(window.page_lines(), shelf.harbour_page);
    window.press("b");
    assert_eq!(rows(&mut window).len(), 3);
    assert!(rows(&mut window)[0].starts_with("> A Year at the Harbour, read to "));
}

#[test]
fn picked_file_with_another_book_replaces_moved_book_and_place_past_its_end_is_its_last_page() {
    let (mut window, shelf) = window_with_three_books();
    let mut last_page_window = TestWindow::start(Start::Path(shelf.three_chapters.clone()));
    last_page_window.press("shift-g");
    let three_chapters_last_page = last_page_window.page_lines();
    fs::remove_file(&shelf.harbour).unwrap();
    fs::copy(
        &shelf.three_chapters,
        shelf.folder.join("lent/another.epub"),
    )
    .unwrap();
    window.type_keys("bj");
    window.press("enter");
    window.press("enter");
    assert_eq!(window.title(), "Three Chapters");
    assert_eq!(window.page_lines(), three_chapters_last_page);
    window.press("b");
    assert_eq!(
        rows(&mut window),
        [
            "> Three Chapters, finished",
            "  No Contents, not started",
            "  Three Chapters, finished"
        ]
    );
}

#[test]
fn file_picker_for_moved_book_opens_in_nearest_folder_above_that_still_exists() {
    let (mut window, shelf) = window_with_three_books();
    fs::remove_dir_all(shelf.folder.join("lent")).unwrap();
    window.type_keys("bj");
    window.press("enter");
    assert_eq!(
        window.words(),
        format!(
            "a page\nfile picker in {}\n> plain.epub\n  three.epub\n",
            shelf.folder.display()
        )
    );
}

#[test]
fn escape_in_file_picker_for_moved_book_goes_back_to_recent_books() {
    let (mut window, shelf) = window_with_three_books();
    fs::remove_file(&shelf.harbour).unwrap();
    window.type_keys("bj");
    let recent_books = window.words();
    window.press("enter");
    window.press("escape");
    assert_eq!(window.words(), recent_books);
}

#[test]
fn file_picker_for_moved_book_replaces_recent_books_with_no_animation() {
    let (window, shelf) = window_with_three_books();
    fs::remove_file(&shelf.harbour).unwrap();
    let mut window = window.animated();
    window.type_keys("bj");
    window.wait_until_box_is_open();
    window.press("enter");
    let first_frame = window.picture();
    window.wait_until_box_is_open();
    assert!(window.picture() == first_frame);
}

#[test]
fn when_last_book_has_moved_lege_starts_on_recent_books_with_next_book_selected() {
    let (mut window, shelf) = window_with_three_books();
    window.press("q");
    fs::remove_file(&shelf.no_contents).unwrap();
    let mut started_again = window.start_again_with(Start::LastBook);
    let recent_books_with_no_book_behind = started_again.words();
    assert!(
        recent_books_with_no_book_behind.starts_with(&format!(
            "{EMPTY_WINDOW_HINTS}recent books\n  No Contents, moved\n> A Year at the Harbour, read to "
        )),
        "{recent_books_with_no_book_behind}"
    );
    assert_eq!(started_again.title(), "lege");
    started_again.press("enter");
    assert_eq!(started_again.words(), "a page\n");
    assert_eq!(started_again.page_lines(), shelf.harbour_page);
    started_again.press("b");
    started_again.press("escape");
    assert_eq!(started_again.words(), "a page\n");
}

#[test]
fn escape_on_recent_books_with_no_book_behind_shows_empty_window() {
    let (mut window, shelf) = window_with_three_books();
    window.press("q");
    fs::remove_file(&shelf.no_contents).unwrap();
    let mut started_again = window.start_again_with(Start::LastBook);
    started_again.press("escape");
    assert_eq!(started_again.words(), EMPTY_WINDOW_HINTS);
    started_again.press("q");
    assert!(!started_again.is_open());
}

#[test]
fn when_last_book_fails_lege_starts_on_recent_books_with_error_and_failed_book_keeps_box_open() {
    let (mut window, shelf) = window_with_three_books();
    window.press("q");
    fs::write(&shelf.no_contents, "notes\n").unwrap();
    let mut started_again = window.start_again_with(Start::LastBook);
    let words = started_again.words();
    assert!(
        words.starts_with(&format!(
            "{EMPTY_WINDOW_HINTS}command box, error: lege opens only EPUB books\n\
             recent books\n  No Contents, not started\n> A Year at the Harbour, read to "
        )),
        "{words}"
    );
    started_again.press("k");
    let recent_books_with_no_error = started_again.words();
    assert!(!recent_books_with_no_error.contains("error"));
    started_again.press("enter");
    assert_eq!(
        started_again.words(),
        recent_books_with_no_error.replace(
            "recent books\n",
            "command box, error: lege opens only EPUB books\nrecent books\n"
        )
    );
}

#[test]
fn book_that_fails_to_open_from_recent_books_leaves_book_behind_untouched() {
    let (mut window, shelf) = window_with_three_books();
    let page = window.page_lines();
    fs::write(&shelf.harbour, "notes\n").unwrap();
    window.type_keys("bj");
    window.press("enter");
    assert_eq!(
        window.words().lines().take(3).collect::<Vec<_>>(),
        [
            "a page",
            "command box, error: lege opens only EPUB books",
            "recent books"
        ]
    );
    assert!(rows(&mut window)[1].starts_with("> A Year at the Harbour, read to "));
    window.press("escape");
    assert_eq!(window.title(), "No Contents");
    assert_eq!(window.page_lines(), page);
}

#[test]
fn recent_books_is_drawn_with_every_state_mark_as_its_reference_picture() {
    let (mut window, shelf) = window_with_three_books();
    let links = book_in(&shelf.folder, "links", "links.epub");
    window.open_typed_path(&links);
    window.open_typed_path(&shelf.no_contents);
    fs::remove_file(&links).unwrap();
    window.type_keys("bj");
    assert_matches_reference("recent-books-with-every-state-mark", &window.picture());
}

#[test]
fn state_mark_for_book_in_progress_is_drawn_in_accent() {
    let mut window = TestWindow::open("nested-contents");
    window.press("b");
    assert!(rows(&mut window)[0].ends_with(", not started"));
    assert_eq!(window.accent_pixel_count(), 0);
    window.press("escape");
    window.type_keys("]]]]jb");
    assert!(rows(&mut window)[0].contains(", read to "));
    assert!(window.accent_pixel_count() > 0);
}

#[test]
fn typed_text_that_narrows_recent_books_is_drawn_as_its_reference_picture() {
    let (mut window, _) = window_with_three_books();
    window.type_keys("b/h");
    assert_matches_reference("recent-books-narrowed-by-typed-text", &window.picture());
}
#[test]
fn book_opened_after_moved_last_book_was_removed_is_last_book_at_next_start() {
    let (mut window, shelf) = window_with_three_books();
    window.press("q");
    fs::remove_file(&shelf.no_contents).unwrap();
    let mut started_again = window.start_again_with(Start::LastBook);
    started_again.type_keys("kdd");
    started_again.press("enter");
    assert_eq!(started_again.words(), "a page\n");
    let title = started_again.title();
    started_again.press("q");
    let mut started_once_more = window.start_again_with(Start::LastBook);
    assert_eq!(started_once_more.words(), "a page\n");
    assert_eq!(started_once_more.title(), title);
}

#[test]
fn long_narrowing_text_shows_its_end_while_typed() {
    let mut window = TestWindow::open("three-chapters");
    window.type_keys("b/");
    window.type_text(&"The Collected Works of Somebody ".repeat(4));
    assert_matches_reference("recent-books-with-long-narrowing-text", &window.picture());
}
