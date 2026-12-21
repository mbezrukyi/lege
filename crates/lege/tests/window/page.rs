use content::Pixels;

use crate::reference_picture::assert_matches_reference;
use crate::test_window::TestWindow;

#[test]
fn page_keeps_book_structure() {
    let mut window = TestWindow::open("page-structure");
    let first_page = window.page_lines();
    window.press("j");
    insta::assert_snapshot!(format!("{first_page}\n{}", window.page_lines()));
}

#[test]
fn pictures_code_and_table_keep_their_position_on_page() {
    let mut window = TestWindow::open("code-tables-pictures");
    let mut pages = Vec::new();
    for _ in 0..PAGES_WITH_PICTURES_CODE_AND_TABLE {
        pages.push(window.page_lines());
        window.press("j");
    }
    insta::assert_snapshot!(pages.join("\n"));
}

#[test]
fn picture_is_dimmed_in_dark_theme_as_its_reference_picture() {
    let mut window = TestWindow::open("code-tables-pictures");
    assert_matches_reference("dimmed-picture", &window.picture());
}

const BOOK_WITH_PICTURES_THAT_CANNOT_BE_SHOWN: &str = "pictures-that-cannot-be-shown";

#[test]
fn frame_and_rectangle_in_line_are_drawn_as_their_reference_picture() {
    let mut window = TestWindow::open(BOOK_WITH_PICTURES_THAT_CANNOT_BE_SHOWN);
    assert_matches_reference("frame-and-rectangle-in-line", &window.picture());
}

#[test]
fn half_picture_file_is_drawn_grey_where_unread_as_its_reference_picture() {
    let mut window = TestWindow::open(BOOK_WITH_PICTURES_THAT_CANNOT_BE_SHOWN);
    window.press("]");
    window.press("]");
    assert_matches_reference("half-picture-file", &window.picture());
}

const PAGES_WITH_PICTURES_CODE_AND_TABLE: usize = 4;
const PICTURE_PIXELS_PER_WINDOW_PIXEL: usize = 2;

#[test]
fn every_horizontal_rule_is_drawn_as_thin_grey_line_across_its_block() {
    let mut window = TestWindow::open("horizontal-rules");
    let page = window.page_lines();
    let widths = window.horizontal_rule_widths();
    assert_eq!(widths.len(), HORIZONTAL_RULES_IN_BOOK);
    assert!(widths.iter().all(|width| *width > Pixels::ZERO));
    let width_sum: usize = widths.iter().map(|width| width.0.round() as usize).sum();
    assert_eq!(
        window.grey_text_pixel_count(),
        width_sum * PICTURE_PIXELS_PER_WINDOW_PIXEL.pow(2)
    );
    insta::assert_snapshot!(page);
}

const HORIZONTAL_RULES_IN_BOOK: usize = 4;

#[test]
fn sign_in_line_is_drawn_as_its_reference_picture() {
    let mut window = TestWindow::open("inline-pictures");
    assert_matches_reference("sign-in-line", &window.picture());
}

#[test]
fn page_is_drawn_as_its_reference_picture() {
    let mut window = TestWindow::open("page-structure");
    assert_matches_reference("page-structure", &window.picture());
}

const SIGNAL_FLAG_FRAME_LIGHT_SHARE: f32 = 0.05;

#[test]
fn svg_file_shows_as_picture_in_text_and_as_its_own_chapter() {
    let mut window = TestWindow::open("svg-pictures");
    let page_with_svg_files_in_text = window.page_lines();
    window.press("j");
    let page_with_only_svg_picture = window.page_lines();
    window.press("j");
    let svg_chapter_page = window.page_lines();
    assert!(window.light_pixel_share() > SIGNAL_FLAG_FRAME_LIGHT_SHARE);
    insta::assert_snapshot!(format!(
        "{page_with_svg_files_in_text}\n\
         {page_with_only_svg_picture}\n\
         {svg_chapter_page}"
    ));
}
