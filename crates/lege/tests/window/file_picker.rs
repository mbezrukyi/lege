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
const PICTURED_FOLDER_NAME: &str = "lege-test-folder-of-the-file-picker-image";

fn book_in(folder: &Path, test_book_name: &str, file_name: &str) -> PathBuf {
    fs::create_dir_all(folder).unwrap();
    let path = folder.join(file_name);
    fs::copy(test_book::zipped(test_book_name), &path).unwrap();
    path
}

fn fill_with_folders_books_and_other_files(folder: &Path) {
    fs::create_dir_all(folder.join("Atlas")).unwrap();
    book_in(&folder.join("novels"), "nested-contents", "harbour.epub");
    book_in(folder, "three-chapters", "three.epub");
    book_in(folder, "no-contents", "UPPER.EPUB");
    book_in(folder, "three-chapters", ".hidden.epub");
    fs::write(folder.join("notes.txt"), "notes\n").unwrap();
    fs::write(folder.join("broken.epub"), "notes\n").unwrap();
}

fn folder_with_books() -> PathBuf {
    let folder = fs::canonicalize(test_folder::empty()).unwrap();
    fill_with_folders_books_and_other_files(&folder);
    folder
}

fn file_picker_in(folder: &Path, rows: &str) -> String {
    format!("file picker in {}\n{rows}", folder.display())
}

const FOLDER_ROWS: &str = "\
> Atlas/
  novels/
  broken.epub
  three.epub
  UPPER.EPUB
";

#[test]
fn started_with_folder_lege_opens_file_picker_there_over_empty_window() {
    let folder = folder_with_books();
    let mut window = TestWindow::start(Start::Path(folder.clone()));
    assert_eq!(
        window.words(),
        format!(
            "{EMPTY_WINDOW_HINTS}{}",
            file_picker_in(&folder, FOLDER_ROWS)
        )
    );
    window.press("escape");
    assert_eq!(window.words(), EMPTY_WINDOW_HINTS);
    assert!(!window.has_saved_state());
}

#[test]
fn l_and_enter_go_into_folder_and_h_goes_up_and_selects_that_folder() {
    let folder = folder_with_books();
    let mut window = TestWindow::start(Start::Path(folder.clone()));
    window.type_keys("jl");
    assert_eq!(
        window.words(),
        format!(
            "{EMPTY_WINDOW_HINTS}{}",
            file_picker_in(&folder.join("novels"), "> harbour.epub\n")
        )
    );
    window.press("h");
    assert_eq!(
        window.words(),
        format!(
            "{EMPTY_WINDOW_HINTS}{}",
            file_picker_in(
                &folder,
                "  Atlas/\n> novels/\n  broken.epub\n  three.epub\n  UPPER.EPUB\n"
            )
        )
    );
    window.press("k");
    window.press("enter");
    assert_eq!(
        window.words(),
        format!(
            "{EMPTY_WINDOW_HINTS}{}",
            file_picker_in(&folder.join("Atlas"), "")
        )
    );
    window.press("enter");
    window.press("h");
    assert_eq!(
        window.words(),
        format!(
            "{EMPTY_WINDOW_HINTS}{}",
            file_picker_in(&folder, FOLDER_ROWS)
        )
    );
}

#[test]
fn enter_on_book_opens_it_and_closes_file_picker() {
    let folder = folder_with_books();
    let mut window = TestWindow::start(Start::Path(folder));
    window.type_keys("3j");
    window.press("enter");
    assert_eq!(window.words(), "a page\n");
    assert_eq!(window.title(), "Three Chapters");
}

#[test]
fn slash_narrows_file_picker_by_name_in_any_case() {
    let folder = folder_with_books();
    let mut window = TestWindow::start(Start::Path(folder.clone()));
    window.type_keys("/.ep");
    assert_eq!(
        window.words(),
        format!(
            "{EMPTY_WINDOW_HINTS}{}",
            file_picker_in(
                &folder,
                "narrowed by: .ep|\n> broken.epub\n  three.epub\n  UPPER.EPUB\n"
            )
        )
    );
    window.press("enter");
    window.type_keys("2j");
    window.press("l");
    assert_eq!(window.title(), "No Contents");
}

#[test]
fn going_into_folder_drops_typed_text_that_narrowed_list() {
    let folder = folder_with_books();
    let mut window = TestWindow::start(Start::Path(folder.clone()));
    window.type_keys("/nov");
    window.press("enter");
    window.press("enter");
    assert_eq!(
        window.words(),
        format!(
            "{EMPTY_WINDOW_HINTS}{}",
            file_picker_in(&folder.join("novels"), "> harbour.epub\n")
        )
    );
}

#[test]
fn o_opens_file_picker_in_open_book_folder() {
    let folder = folder_with_books();
    let mut window = TestWindow::start(Start::Path(folder.join("novels/harbour.epub")));
    window.press("o");
    assert_eq!(
        window.words(),
        format!(
            "a page\n{}",
            file_picker_in(&folder.join("novels"), "> harbour.epub\n")
        )
    );
    window.press("escape");
    assert_eq!(window.words(), "a page\n");
}

#[test]
fn book_that_fails_to_open_keeps_file_picker_open_with_error_and_book_behind() {
    let folder = folder_with_books();
    let mut window = TestWindow::start(Start::Path(folder.join("three.epub")));
    let page = window.page_lines();
    window.type_keys("o2j");
    window.press("enter");
    assert_eq!(
        window.words(),
        format!(
            "a page\ncommand box, error: lege opens only EPUB books\n{}",
            file_picker_in(
                &folder,
                "  Atlas/\n  novels/\n> broken.epub\n  three.epub\n  UPPER.EPUB\n"
            )
        )
    );
    window.press("escape");
    assert_eq!(window.title(), "Three Chapters");
    assert_eq!(window.page_lines(), page);
    window.press("b");
    assert_eq!(
        window.words(),
        "a page\nrecent books\n> Three Chapters, not started\n"
    );
}

#[test]
fn open_command_opens_typed_path() {
    let folder = folder_with_books();
    let mut window = TestWindow::start(Start::Path(folder.join("three.epub")));
    window.open_typed_path(&folder.join("novels/harbour.epub"));
    assert_eq!(window.words(), "a page\n");
    assert_eq!(window.title(), "A Year at the Harbour");
}

#[test]
fn typed_path_that_does_not_open_stays_on_left_with_reason_on_right() {
    let folder = folder_with_books();
    let mut window = TestWindow::start(Start::Path(folder.join("three.epub")));
    let missing = folder.join("missing.epub");
    window.open_typed_path(&missing);
    assert_eq!(
        window.words(),
        format!(
            "a page\ncommand box: :open {}, error: no such file\n",
            missing.display()
        )
    );
    let broken = folder.join("broken.epub");
    window.open_typed_path(&broken);
    assert_eq!(
        window.words(),
        format!(
            "a page\ncommand box: :open {}, error: lege opens only EPUB books\n",
            broken.display()
        )
    );
    assert_eq!(window.title(), "Three Chapters");
}

#[test]
fn open_command_with_folder_or_with_no_path_opens_file_picker() {
    let folder = folder_with_books();
    let mut window = TestWindow::start(Start::Path(folder.join("three.epub")));
    window.open_typed_path(&folder.join("novels"));
    assert_eq!(
        window.words(),
        format!(
            "a page\n{}",
            file_picker_in(&folder.join("novels"), "> harbour.epub\n")
        )
    );
    window.press("escape");
    window.type_keys(":open");
    window.press("enter");
    assert_eq!(
        window.words(),
        format!("a page\n{}", file_picker_in(&folder, FOLDER_ROWS))
    );
}

#[test]
fn file_picker_is_drawn_with_its_folder_and_book_icons_as_its_reference_picture() {
    let folder = std::env::temp_dir().join(PICTURED_FOLDER_NAME);
    fs::remove_dir_all(&folder).ok();
    fill_with_folders_books_and_other_files(&folder);
    let mut window = TestWindow::start(Start::Path(folder.join("three.epub")));
    window.type_keys("o3j");
    assert_matches_reference("file-picker-with-folders-and-books", &window.picture());
}
