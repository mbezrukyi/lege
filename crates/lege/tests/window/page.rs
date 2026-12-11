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
const PIXELS_OF_THE_PICTURE_FOR_A_PIXEL_OF_THE_WINDOW: usize = 2;

#[test]
fn a_horizontal_rule_between_two_scenes_is_drawn_as_one_thin_grey_line() {
    let mut reader = TestReader::open("horizontal-rules");
    let page = reader.lines_of_the_page();
    assert_eq!(page.matches("horizontal rule").count(), 1);
    let width = reader.width_of_the_only_horizontal_rule();
    assert!(width > 0);
    assert_eq!(
        reader.pixel_count_of_the_grey_text(),
        width * PIXELS_OF_THE_PICTURE_FOR_A_PIXEL_OF_THE_WINDOW.pow(2)
    );
    insta::assert_snapshot!(page);
}

#[test]
fn a_justified_page_is_drawn_as_its_reference_image() {
    let mut reader = TestReader::open("page-structure");
    assert_matches_reference("a-justified-page", &reader.picture_of_the_window());
}
