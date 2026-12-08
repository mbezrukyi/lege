#[path = "../../../tests/test_book.rs"]
mod test_book;

use content::{Block, ChapterIndex, PictureHref};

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

const BOOK_OF_EVERY_KIND_OF_BLOCK: &str = "code-tables-pictures";
const CHAPTER_OF_PICTURES: ChapterIndex = ChapterIndex(0);
const CHAPTER_OF_CODE_AND_A_TABLE: ChapterIndex = ChapterIndex(1);
const CHAPTER_MISSING_FROM_THE_ARCHIVE: ChapterIndex = ChapterIndex(2);
const CHAPTER_THAT_IS_NOT_TEXT: ChapterIndex = ChapterIndex(4);

fn blocks_that_are_not_text(chapter: ChapterIndex) -> Vec<Block> {
    Book::open(&test_book::zipped(BOOK_OF_EVERY_KIND_OF_BLOCK))
        .unwrap()
        .chapter(chapter)
        .unwrap()
        .blocks
        .into_iter()
        .filter(|block| !matches!(block, Block::Paragraph(_) | Block::Heading(_)))
        .collect()
}

#[test]
fn a_picture_leaves_the_book_with_its_size_or_with_only_its_description() {
    insta::assert_debug_snapshot!(blocks_that_are_not_text(CHAPTER_OF_PICTURES));
}

#[test]
fn a_code_block_and_a_table_leave_the_book_as_content() {
    insta::assert_debug_snapshot!(blocks_that_are_not_text(CHAPTER_OF_CODE_AND_A_TABLE));
}

#[test]
fn the_bytes_of_a_picture_are_read_by_its_href() {
    let book = Book::open(&test_book::zipped(BOOK_OF_EVERY_KIND_OF_BLOCK)).unwrap();
    let Block::Picture(picture) = &blocks_that_are_not_text(CHAPTER_OF_PICTURES)[0] else {
        panic!("the first block that is not text is no picture");
    };
    let bytes = book.picture(&picture.file.as_ref().unwrap().href).unwrap();
    assert_eq!(&bytes[1..4], b"PNG");
    assert!(
        book.picture(&PictureHref("/EPUB/none.png".to_string()))
            .is_none()
    );
}

#[test]
fn a_chapter_that_is_missing_or_is_not_text_cannot_be_read() {
    let book = Book::open(&test_book::zipped(BOOK_OF_EVERY_KIND_OF_BLOCK)).unwrap();
    assert!(book.chapter(CHAPTER_MISSING_FROM_THE_ARCHIVE).is_err());
    assert!(book.chapter(CHAPTER_THAT_IS_NOT_TEXT).is_err());
    assert!(book.chapter(CHAPTER_OF_PICTURES).is_ok());
}
