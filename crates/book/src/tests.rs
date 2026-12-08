#[path = "../../../tests/test_book.rs"]
mod test_book;

use content::ChapterIndex;

use crate::{Book, resolve_href};

#[test]
fn a_test_book_opens_with_its_title_and_chapters() {
    let book = Book::open(&test_book::zipped("three-chapters")).unwrap();
    assert_eq!(book.title().as_deref(), Some("Three Chapters"));
    assert_eq!(book.chapter_count(), 3);
}

#[test]
fn a_chapter_leaves_the_book_as_content() {
    let book = Book::open(&test_book::zipped("three-chapters")).unwrap();
    let chapter = book.chapter(ChapterIndex(2)).unwrap();
    insta::assert_debug_snapshot!(chapter);
}

#[test]
fn a_file_that_is_no_book_gives_an_error() {
    assert!(Book::open(std::path::Path::new("Cargo.toml")).is_err());
}

#[test]
fn an_href_resolves_against_the_folder_of_the_chapter() {
    assert_eq!(
        resolve_href("/EPUB/text/one.xhtml", "../css/style.css"),
        "/EPUB/css/style.css"
    );
    assert_eq!(
        resolve_href("/EPUB/one.xhtml", "style.css"),
        "/EPUB/style.css"
    );
}
