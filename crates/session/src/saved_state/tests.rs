use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use book::Fingerprint;
use content::{ChapterIndex, CharacterCount, Place};

use super::{ForAllBooks, SavedState};
use crate::Theme;
use crate::mark::MarkLetter;
use crate::test_session::test_folder;

const TITLE: &str = "The Harbour";
const SAVED_CHAPTER: ChapterIndex = ChapterIndex(2);
const SAVED_CHARACTERS: CharacterCount = CharacterCount(1530);
const SAVED_SECONDS_SINCE_1970: u64 = 1_800_000_000;

fn fingerprint(text: &str) -> Fingerprint {
    Fingerprint(text.to_string())
}

fn files_in(folder: &Path) -> Vec<PathBuf> {
    let mut files: Vec<PathBuf> = fs::read_dir(folder)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .collect();
    files.sort();
    files
}

fn write_a_book_with_a_place(folder: &Path, book_path: &Path, fingerprint_text: &str) {
    let saved_state = SavedState::in_folder(folder);
    let mut book = saved_state.book(book_path, &fingerprint(fingerprint_text), TITLE);
    book.place = Place {
        chapter: SAVED_CHAPTER,
        characters_from_chapter_start: SAVED_CHARACTERS,
    };
    book.last_read = SystemTime::UNIX_EPOCH + Duration::from_secs(SAVED_SECONDS_SINCE_1970);
    saved_state.write_book(&book).unwrap();
}

#[test]
fn a_book_file_is_toml_that_a_person_can_read() {
    let folder = test_folder::empty();
    write_a_book_with_a_place(
        &folder,
        Path::new("/books/harbour.epub"),
        "00aa11bb22cc33dd",
    );
    let book_file = folder.join("books/00aa11bb22cc33dd.toml");
    insta::assert_snapshot!(fs::read_to_string(book_file).unwrap(), @r#"
    path = "/books/harbour.epub"
    fingerprint = "00aa11bb22cc33dd"
    title = "The Harbour"
    last_read = 1800000000
    progress = 0

    [place]
    chapter = 2
    characters = 1530
    "#);
}

#[test]
fn a_written_book_is_read_back_as_it_was() {
    let folder = test_folder::empty();
    let saved_state = SavedState::in_folder(&folder);
    let path = Path::new("/books/harbour.epub");
    write_a_book_with_a_place(&folder, path, "00aa");
    let book = saved_state.book(path, &fingerprint("00aa"), TITLE);
    assert_eq!(book.place.chapter, SAVED_CHAPTER);
    assert_eq!(book.place.characters_from_chapter_start, SAVED_CHARACTERS);
    assert_eq!(
        book.last_read,
        SystemTime::UNIX_EPOCH + Duration::from_secs(SAVED_SECONDS_SINCE_1970)
    );
}

#[test]
fn a_book_file_is_replaced_in_one_step_and_leaves_no_other_file() {
    let folder = test_folder::empty();
    let path = Path::new("/books/harbour.epub");
    write_a_book_with_a_place(&folder, path, "00aa");
    write_a_book_with_a_place(&folder, path, "00aa");
    assert_eq!(
        files_in(&folder.join("books")),
        vec![folder.join("books/00aa.toml")]
    );
}

#[test]
fn a_book_is_recognised_by_its_path_first_and_its_fingerprint_is_refreshed() {
    let folder = test_folder::empty();
    let saved_state = SavedState::in_folder(&folder);
    let path = Path::new("/books/harbour.epub");
    write_a_book_with_a_place(&folder, path, "00aa");
    let book = saved_state.book(path, &fingerprint("99ff"), "A New Title");
    assert_eq!(book.place.chapter, SAVED_CHAPTER);
    assert_eq!(book.fingerprint, fingerprint("99ff"));
    assert_eq!(book.title, "A New Title");
    saved_state.write_book(&book).unwrap();
    assert_eq!(files_in(&folder.join("books")).len(), 1);
}

#[test]
fn a_book_at_an_unknown_path_is_recognised_by_its_fingerprint_when_the_saved_path_is_gone() {
    let folder = test_folder::empty();
    let saved_state = SavedState::in_folder(&folder);
    write_a_book_with_a_place(&folder, &folder.join("gone.epub"), "00aa");
    let new_path = folder.join("moved.epub");
    let book = saved_state.book(&new_path, &fingerprint("00aa"), TITLE);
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
fn a_book_with_a_known_fingerprint_is_a_new_book_while_the_saved_path_exists() {
    let folder = test_folder::empty();
    let saved_state = SavedState::in_folder(&folder);
    let original = folder.join("original.epub");
    fs::write(&original, "a book").unwrap();
    write_a_book_with_a_place(&folder, &original, "00aa");
    let copy = saved_state.book(&folder.join("copy.epub"), &fingerprint("00aa"), TITLE);
    assert_eq!(copy.place, Place::default());
    saved_state.write_book(&copy).unwrap();
    assert_eq!(
        files_in(&folder.join("books")),
        vec![
            folder.join("books/00aa-2.toml"),
            folder.join("books/00aa.toml")
        ]
    );
    let original_again = saved_state.book(&original, &fingerprint("00aa"), TITLE);
    assert_eq!(original_again.place.chapter, SAVED_CHAPTER);
}

#[test]
fn a_book_file_that_cannot_be_read_is_ignored() {
    let folder = test_folder::empty();
    let saved_state = SavedState::in_folder(&folder);
    let path = Path::new("/books/harbour.epub");
    write_a_book_with_a_place(&folder, path, "00aa");
    fs::write(folder.join("books/00aa.toml"), "path = [not toml").unwrap();
    assert_eq!(saved_state.last_book(), None);
    let book = saved_state.book(path, &fingerprint("00aa"), TITLE);
    assert_eq!(book.place, Place::default());
}

#[test]
fn the_text_size_and_the_theme_are_the_defaults_until_they_are_written() {
    let folder = test_folder::empty();
    let saved_state = SavedState::in_folder(&folder);
    assert_eq!(saved_state.for_all_books(), ForAllBooks::default());
    assert_eq!(ForAllBooks::default().theme, Theme::Dark);
    let chosen = ForAllBooks {
        text_size: 21.0,
        theme: Theme::Light,
    };
    saved_state.write_for_all_books(&chosen).unwrap();
    assert_eq!(saved_state.for_all_books(), chosen);
    insta::assert_snapshot!(fs::read_to_string(folder.join("all-books.toml")).unwrap(), @r#"
    text_size = 21.0
    theme = "light"
    "#);
}

#[test]
fn a_file_for_all_books_that_cannot_be_read_gives_the_defaults() {
    let folder = test_folder::empty();
    fs::write(folder.join("all-books.toml"), "text_size = \"large\"").unwrap();
    assert_eq!(
        SavedState::in_folder(&folder).for_all_books(),
        ForAllBooks::default()
    );
}

#[test]
fn a_missing_entry_for_all_books_keeps_its_default() {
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
fn the_marks_of_a_book_are_in_its_file_and_come_back() {
    let folder = test_folder::empty();
    let saved_state = SavedState::in_folder(&folder);
    let book_path = Path::new("/books/harbour.epub");
    let mut book = saved_state.book(book_path, &fingerprint("00aa11bb22cc33dd"), TITLE);
    let place_of_the_mark = Place {
        chapter: SAVED_CHAPTER,
        characters_from_chapter_start: SAVED_CHARACTERS,
    };
    book.marks
        .insert(MarkLetter::of('h').unwrap(), place_of_the_mark);
    book.marks
        .insert(MarkLetter::of('a').unwrap(), Place::default());
    saved_state.write_book(&book).unwrap();
    let book_file = folder.join("books/00aa11bb22cc33dd.toml");
    insta::assert_snapshot!(fs::read_to_string(&book_file).unwrap(), @r#"
    path = "/books/harbour.epub"
    fingerprint = "00aa11bb22cc33dd"
    title = "The Harbour"
    last_read = 0
    progress = 0

    [place]
    chapter = 0
    characters = 0

    [marks.a]
    chapter = 0
    characters = 0

    [marks.h]
    chapter = 2
    characters = 1530
    "#);
    let read_again = saved_state.book(book_path, &fingerprint("00aa11bb22cc33dd"), TITLE);
    assert_eq!(read_again.marks, book.marks);
}

#[test]
fn a_mark_in_the_file_that_is_no_letter_from_a_to_z_is_left_out() {
    let folder = test_folder::empty();
    let saved_state = SavedState::in_folder(&folder);
    let book_path = Path::new("/books/harbour.epub");
    let book = saved_state.book(book_path, &fingerprint("00aa11bb22cc33dd"), TITLE);
    saved_state.write_book(&book).unwrap();
    let book_file = folder.join("books/00aa11bb22cc33dd.toml");
    let mut text = fs::read_to_string(&book_file).unwrap();
    text.push_str(
        "\n[marks.A]\nchapter = 1\ncharacters = 2\n\n[marks.b]\nchapter = 1\ncharacters = 2\n",
    );
    fs::write(&book_file, text).unwrap();
    let read_again = saved_state.book(book_path, &fingerprint("00aa11bb22cc33dd"), TITLE);
    let letters: String = read_again
        .marks
        .keys()
        .map(|letter| letter.character())
        .collect();
    assert_eq!(letters, "b");
}
