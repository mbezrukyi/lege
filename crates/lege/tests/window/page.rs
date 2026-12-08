use crate::reference_picture::assert_matches_reference;
use crate::test_reader::TestReader;

#[test]
fn a_page_keeps_the_structure_of_the_book() {
    let mut reader = TestReader::open("page-structure");
    let first_page = reader.lines_of_the_page();
    reader.press("j");
    insta::assert_snapshot!(format!("{first_page}\n{}", reader.lines_of_the_page()));
}

#[test]
fn a_justified_page_is_drawn_as_its_reference_image() {
    let mut reader = TestReader::open("page-structure");
    assert_matches_reference("a-justified-page", &reader.picture_of_the_window());
}
