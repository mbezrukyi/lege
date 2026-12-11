use crate::test_book;
use crate::test_reader::TestReader;

#[test]
fn the_window_title_is_the_name_of_the_book() {
    let mut reader = TestReader::open("three-chapters");
    assert_eq!(reader.title(), "Three Chapters");
}

#[test]
fn the_window_title_follows_the_book_that_is_opened() {
    let mut reader = TestReader::open("three-chapters");
    reader.open_by_its_typed_path(&test_book::zipped("no-contents"));
    assert_eq!(reader.title(), "No Contents");
}
