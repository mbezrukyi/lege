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
const FOLDER_OF_THE_REFERENCE_IMAGE: &str = "lege-test-folder-of-the-file-picker-image";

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
    fs::write(folder.join("notes.txt"), "notes of a reader\n").unwrap();
    fs::write(folder.join("broken.epub"), "notes of a reader\n").unwrap();
}

fn folder_of_books() -> PathBuf {
    let folder = fs::canonicalize(test_folder::empty()).unwrap();
    fill_with_folders_books_and_other_files(&folder);
    folder
}

fn file_picker_in(folder: &Path, rows: &str) -> String {
    format!("file picker in {}\n{rows}", folder.display())
}

const ROWS_OF_THE_FOLDER: &str = "\
> Atlas/
  novels/
  broken.epub
  three.epub
  UPPER.EPUB
";

#[test]
fn started_with_a_folder_lege_opens_the_file_picker_there_over_the_empty_window() {
    let folder = folder_of_books();
    let mut reader = TestReader::start(Start::Path(folder.clone()));
    assert_eq!(
        reader.words_of_the_window(),
        format!(
            "{HINTS_OF_THE_EMPTY_WINDOW}{}",
            file_picker_in(&folder, ROWS_OF_THE_FOLDER)
        )
    );
    reader.press("escape");
    assert_eq!(reader.words_of_the_window(), HINTS_OF_THE_EMPTY_WINDOW);
    assert!(!reader.has_saved_state());
}

#[test]
fn l_and_enter_go_into_a_folder_and_h_goes_up_with_the_folder_left_selected() {
    let folder = folder_of_books();
    let mut reader = TestReader::start(Start::Path(folder.clone()));
    reader.type_keys("jl");
    assert_eq!(
        reader.words_of_the_window(),
        format!(
            "{HINTS_OF_THE_EMPTY_WINDOW}{}",
            file_picker_in(&folder.join("novels"), "> harbour.epub\n")
        )
    );
    reader.press("h");
    assert_eq!(
        reader.words_of_the_window(),
        format!(
            "{HINTS_OF_THE_EMPTY_WINDOW}{}",
            file_picker_in(
                &folder,
                "  Atlas/\n> novels/\n  broken.epub\n  three.epub\n  UPPER.EPUB\n"
            )
        )
    );
    reader.press("k");
    reader.press("enter");
    assert_eq!(
        reader.words_of_the_window(),
        format!(
            "{HINTS_OF_THE_EMPTY_WINDOW}{}",
            file_picker_in(&folder.join("Atlas"), "")
        )
    );
    reader.press("enter");
    reader.press("h");
    assert_eq!(
        reader.words_of_the_window(),
        format!(
            "{HINTS_OF_THE_EMPTY_WINDOW}{}",
            file_picker_in(&folder, ROWS_OF_THE_FOLDER)
        )
    );
}

#[test]
fn enter_on_a_book_opens_it_and_closes_the_file_picker() {
    let folder = folder_of_books();
    let mut reader = TestReader::start(Start::Path(folder));
    reader.type_keys("3j");
    reader.press("enter");
    assert_eq!(reader.words_of_the_window(), "a page\n");
    assert_eq!(reader.title(), "Three Chapters");
}

#[test]
fn slash_narrows_the_file_picker_by_name_in_any_case() {
    let folder = folder_of_books();
    let mut reader = TestReader::start(Start::Path(folder.clone()));
    reader.type_keys("/.ep");
    assert_eq!(
        reader.words_of_the_window(),
        format!(
            "{HINTS_OF_THE_EMPTY_WINDOW}{}",
            file_picker_in(
                &folder,
                "narrowed by: .ep|\n> broken.epub\n  three.epub\n  UPPER.EPUB\n"
            )
        )
    );
    reader.press("enter");
    reader.type_keys("2j");
    reader.press("l");
    assert_eq!(reader.title(), "No Contents");
}

#[test]
fn going_into_a_folder_drops_the_typed_text_that_narrowed_the_list() {
    let folder = folder_of_books();
    let mut reader = TestReader::start(Start::Path(folder.clone()));
    reader.type_keys("/nov");
    reader.press("enter");
    reader.press("enter");
    assert_eq!(
        reader.words_of_the_window(),
        format!(
            "{HINTS_OF_THE_EMPTY_WINDOW}{}",
            file_picker_in(&folder.join("novels"), "> harbour.epub\n")
        )
    );
}

#[test]
fn o_opens_the_file_picker_in_the_folder_of_the_open_book() {
    let folder = folder_of_books();
    let mut reader = TestReader::start(Start::Path(folder.join("novels/harbour.epub")));
    reader.press("o");
    assert_eq!(
        reader.words_of_the_window(),
        format!(
            "a page\n{}",
            file_picker_in(&folder.join("novels"), "> harbour.epub\n")
        )
    );
    reader.press("escape");
    assert_eq!(reader.words_of_the_window(), "a page\n");
}

#[test]
fn a_book_that_fails_to_open_keeps_the_file_picker_open_with_the_error_and_the_book_behind() {
    let folder = folder_of_books();
    let mut reader = TestReader::start(Start::Path(folder.join("three.epub")));
    let page = reader.lines_of_the_page();
    reader.type_keys("o2j");
    reader.press("enter");
    assert_eq!(
        reader.words_of_the_window(),
        format!(
            "a page\ncommand box, error: lege opens only EPUB books\n{}",
            file_picker_in(
                &folder,
                "  Atlas/\n  novels/\n> broken.epub\n  three.epub\n  UPPER.EPUB\n"
            )
        )
    );
    reader.press("escape");
    assert_eq!(reader.title(), "Three Chapters");
    assert_eq!(reader.lines_of_the_page(), page);
    reader.press("b");
    assert_eq!(
        reader.words_of_the_window(),
        "a page\nrecent books\n> Three Chapters, not started\n"
    );
}

#[test]
fn the_open_command_opens_a_typed_path() {
    let folder = folder_of_books();
    let mut reader = TestReader::start(Start::Path(folder.join("three.epub")));
    reader.open_by_its_typed_path(&folder.join("novels/harbour.epub"));
    assert_eq!(reader.words_of_the_window(), "a page\n");
    assert_eq!(reader.title(), "A Year at the Harbour");
}

#[test]
fn a_typed_path_that_does_not_open_stays_on_the_left_with_the_reason_on_the_right() {
    let folder = folder_of_books();
    let mut reader = TestReader::start(Start::Path(folder.join("three.epub")));
    let missing = folder.join("missing.epub");
    reader.open_by_its_typed_path(&missing);
    assert_eq!(
        reader.words_of_the_window(),
        format!(
            "a page\ncommand box: :open {}, error: no such file\n",
            missing.display()
        )
    );
    let broken = folder.join("broken.epub");
    reader.open_by_its_typed_path(&broken);
    assert_eq!(
        reader.words_of_the_window(),
        format!(
            "a page\ncommand box: :open {}, error: lege opens only EPUB books\n",
            broken.display()
        )
    );
    assert_eq!(reader.title(), "Three Chapters");
}

#[test]
fn the_open_command_with_a_folder_or_with_no_path_opens_the_file_picker() {
    let folder = folder_of_books();
    let mut reader = TestReader::start(Start::Path(folder.join("three.epub")));
    reader.open_by_its_typed_path(&folder.join("novels"));
    assert_eq!(
        reader.words_of_the_window(),
        format!(
            "a page\n{}",
            file_picker_in(&folder.join("novels"), "> harbour.epub\n")
        )
    );
    reader.press("escape");
    reader.type_keys(":open");
    reader.press("enter");
    assert_eq!(
        reader.words_of_the_window(),
        format!("a page\n{}", file_picker_in(&folder, ROWS_OF_THE_FOLDER))
    );
}

#[test]
fn the_file_picker_is_drawn_with_its_folder_and_book_icons_as_its_reference_image() {
    let folder = std::env::temp_dir().join(FOLDER_OF_THE_REFERENCE_IMAGE);
    fs::remove_dir_all(&folder).ok();
    fill_with_folders_books_and_other_files(&folder);
    let mut reader = TestReader::start(Start::Path(folder.join("three.epub")));
    reader.type_keys("o3j");
    assert_matches_reference(
        "the-file-picker-with-folders-and-books",
        &reader.picture_of_the_window(),
    );
}
