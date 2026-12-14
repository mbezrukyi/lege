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

const SHARE_OF_THE_WINDOW_THAT_THE_FRAME_OF_THE_SIGNAL_FLAG_LIGHTS: f32 = 0.05;

#[test]
fn an_svg_file_shows_as_a_picture_in_the_text_and_as_a_chapter_of_its_own() {
    let mut reader = TestReader::open("svg-pictures");
    let page_with_svg_files_in_the_text = reader.lines_of_the_page();
    reader.press("j");
    let page_of_a_chapter_whose_one_picture_is_an_svg_file = reader.lines_of_the_page();
    reader.press("j");
    let page_of_the_svg_file_in_the_reading_order = reader.lines_of_the_page();
    assert!(
        reader.share_of_pixels_lighter_than_the_ground()
            > SHARE_OF_THE_WINDOW_THAT_THE_FRAME_OF_THE_SIGNAL_FLAG_LIGHTS
    );
    insta::assert_snapshot!(format!(
        "{page_with_svg_files_in_the_text}\n\
         {page_of_a_chapter_whose_one_picture_is_an_svg_file}\n\
         {page_of_the_svg_file_in_the_reading_order}"
    ));
}
