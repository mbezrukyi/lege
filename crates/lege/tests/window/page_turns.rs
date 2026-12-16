use crate::test_reader::TestReader;

#[test]
fn the_book_opens_at_its_first_page() {
    let mut reader = TestReader::open("three-chapters");
    insta::assert_snapshot!(reader.lines_of_the_page());
}

#[test]
fn j_turns_to_the_next_page() {
    let mut reader = TestReader::open("three-chapters");
    reader.press("j");
    insta::assert_snapshot!(reader.lines_of_the_page());
}

#[test]
fn k_turns_back_to_the_page_before() {
    let mut reader = TestReader::open("three-chapters");
    let first_page = reader.lines_of_the_page();
    reader.press("j");
    assert_ne!(reader.lines_of_the_page(), first_page);
    reader.press("k");
    assert_eq!(reader.lines_of_the_page(), first_page);
}

#[test]
fn the_page_is_drawn_in_light_text_on_the_dark_ground() {
    let mut reader = TestReader::open("three-chapters");
    let share = reader.share_of_pixels_lighter_than_the_ground();
    assert!(share > 0.01 && share < 0.5, "the share is {share}");
}

#[test]
fn q_closes_the_window() {
    let mut reader = TestReader::open("three-chapters");
    assert!(reader.is_open());
    reader.press("q");
    assert!(!reader.is_open());
}
