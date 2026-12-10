#[path = "../../../tests/test_book.rs"]
mod test_book;

use content::{Block, ChapterIndex, PictureHref};

use crate::{Book, Column, resolve_href};

const COLUMN: Column = Column {
    width_in_pixels: 600.0,
    text_size_in_pixels: 18.0,
};

#[test]
fn a_test_book_opens_with_its_title_and_chapters() {
    let book = Book::open(&test_book::zipped("three-chapters")).unwrap();
    assert_eq!(book.title().as_deref(), Some("Three Chapters"));
    assert_eq!(book.chapter_count(), 3);
}

#[test]
fn a_chapter_leaves_the_book_as_content() {
    let book = Book::open(&test_book::zipped("three-chapters")).unwrap();
    let chapter = book.chapter(ChapterIndex(2), COLUMN).unwrap();
    insta::assert_debug_snapshot!(chapter);
}

#[test]
fn a_copy_of_a_book_has_its_fingerprint_and_another_book_has_another() {
    let path = test_book::zipped("three-chapters");
    let path_of_copy = path.with_extension("copy.epub");
    std::fs::copy(&path, &path_of_copy).unwrap();
    let book = Book::open(&path).unwrap();
    let copy = Book::open(&path_of_copy).unwrap();
    let other_book = Book::open(&test_book::zipped("page-structure")).unwrap();
    assert_eq!(book.fingerprint(), copy.fingerprint());
    assert_ne!(book.fingerprint(), other_book.fingerprint());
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
const CHAPTER_THAT_IS_A_PICTURE: ChapterIndex = ChapterIndex(5);

fn blocks_that_are_not_text(chapter: ChapterIndex) -> Vec<Block> {
    Book::open(&test_book::zipped(BOOK_OF_EVERY_KIND_OF_BLOCK))
        .unwrap()
        .chapter(chapter, COLUMN)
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
    assert!(
        book.chapter(CHAPTER_MISSING_FROM_THE_ARCHIVE, COLUMN)
            .is_err()
    );
    assert!(book.chapter(CHAPTER_THAT_IS_NOT_TEXT, COLUMN).is_err());
    assert!(book.chapter(CHAPTER_OF_PICTURES, COLUMN).is_ok());
}

#[test]
fn the_stylesheets_of_a_book_are_read_with_their_imports_and_their_media() {
    let book = Book::open(&test_book::zipped("css-short-list")).unwrap();
    insta::assert_debug_snapshot!(book.chapter(ChapterIndex(0), COLUMN).unwrap().blocks);
}

#[test]
fn a_picture_in_the_reading_order_is_a_chapter_of_that_picture() {
    let blocks = blocks_that_are_not_text(CHAPTER_THAT_IS_A_PICTURE);
    let [Block::Picture(picture)] = blocks.as_slice() else {
        panic!("the chapter is not one picture: {blocks:?}");
    };
    assert!(
        picture
            .file
            .as_ref()
            .is_some_and(|file| file.href.0.ends_with("pictures/harbour.jpg"))
    );
}
