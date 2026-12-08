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
fn pictures_code_and_a_table_keep_their_place_on_the_page() {
    let mut reader = TestReader::open("code-tables-pictures");
    let mut pages = Vec::new();
    for _ in 0..PAGES_WITH_PICTURES_CODE_AND_A_TABLE {
        pages.push(reader.lines_of_the_page());
        reader.press("j");
    }
    insta::assert_snapshot!(pages.join("\n"));
}

#[test]
fn a_picture_is_dimmed_in_the_dark_theme_as_its_reference_image() {
    let mut reader = TestReader::open("code-tables-pictures");
    assert_matches_reference("a-dimmed-picture", &reader.picture_of_the_window());
}

const PAGES_WITH_PICTURES_CODE_AND_A_TABLE: usize = 4;

#[test]
fn a_justified_page_is_drawn_as_its_reference_image() {
    let mut reader = TestReader::open("page-structure");
    assert_matches_reference("a-justified-page", &reader.picture_of_the_window());
}
