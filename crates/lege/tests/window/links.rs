use gpui::{px, size};

use crate::reference_picture::assert_matches_reference;
use crate::test_window::TestWindow;

const BOOK: &str = "links";
const LIGHTHOUSE_LINK_LABEL: &str = "a";
const MISSING_CHAPTER_LINK_LABEL: &str = "c";
const GAZETTEER_LINK_LABEL: &str = "e";
const GAZETTEER_LINK_COUNT: usize = 27;
const BOOK_WITH_NO_LINK: &str = "three-chapters";
const LEAST_PIXELS_IN_SEVEN_LINK_UNDERLINES: usize = 1000;
const BOOK_WITH_LINKED_PICTURES: &str = "pictures-that-are-links";
const BOOK_WITH_LINKS_SIDE_BY_SIDE: &str = "links-side-by-side";
const HARBOUR_BOARD_PICTURE: usize = 0;
const HARBOUR_BOARD_TITLE: &str = "The Harbour Board\n";

#[test]
fn f_shows_one_letter_link_label_after_each_link() {
    let mut window = TestWindow::open(BOOK);
    assert!(window.link_labels().is_empty());
    window.press("f");
    assert_eq!(window.link_labels(), ["a", "b", "c", "d", "e", "f", "g"]);
    window.press("escape");
    assert!(window.link_labels().is_empty());
}

#[test]
fn typing_link_label_follows_link_and_ctrl_o_comes_back() {
    let mut window = TestWindow::open(BOOK);
    let index_page = window.page_lines();
    window.press("f");
    window.press(LIGHTHOUSE_LINK_LABEL);
    assert!(window.link_labels().is_empty());
    assert!(window.page_lines().contains("The Lighthouse\n"));
    window.press("ctrl-o");
    assert_eq!(window.page_lines(), index_page);
}

#[test]
fn page_with_27_links_gives_every_link_label_two_letters() {
    let mut window = TestWindow::open(BOOK);
    window.press("f");
    window.press(GAZETTEER_LINK_LABEL);
    assert!(window.page_lines().contains("The Gazetteer\n"));
    window.press("f");
    let link_labels = window.link_labels();
    assert_eq!(link_labels.len(), GAZETTEER_LINK_COUNT);
    assert_eq!(link_labels[0], "aa");
    assert_eq!(link_labels[25], "az");
    assert_eq!(link_labels[26], "ba");
    window.press("b");
    assert_eq!(window.link_labels(), ["ba"]);
    window.press("a");
    assert!(window.page_lines().contains("The Index\n"));
}

#[test]
fn link_whose_target_is_missing_shows_error_and_keeps_page() {
    let mut window = TestWindow::open(BOOK);
    let index_page = window.page_lines();
    window.press("f");
    window.press(MISSING_CHAPTER_LINK_LABEL);
    assert_eq!(
        window.words(),
        "a page\ncommand box, error: the link's target is not in the book\n"
    );
    assert_eq!(window.page_lines(), index_page);
}

#[test]
fn click_on_link_follows_it() {
    let mut window = TestWindow::open(BOOK);
    window.click_on_word("pilot");
    assert!(window.page_lines().contains("The Index\n"));
    window.click_on_word("gazetteer");
    assert!(window.page_lines().contains("The Gazetteer\n"));
}

#[test]
fn link_is_underlined_in_grey_while_reading() {
    let mut window = TestWindow::open(BOOK);
    let mut window_with_no_link = TestWindow::open(BOOK_WITH_NO_LINK);
    let grey_pixels_with_links = window.grey_text_pixel_count();
    let grey_pixels_with_no_link = window_with_no_link.grey_text_pixel_count();
    assert!(
        grey_pixels_with_links > grey_pixels_with_no_link + LEAST_PIXELS_IN_SEVEN_LINK_UNDERLINES,
        "{grey_pixels_with_links} and {grey_pixels_with_no_link}"
    );
}

#[test]
fn page_links_are_drawn_as_their_reference_picture() {
    let mut window = TestWindow::open(BOOK);
    assert_matches_reference("page-links", &window.picture());
}

#[test]
fn link_labels_grow_with_text_size() {
    let mut window = TestWindow::open(BOOK);
    window.press("f");
    let accent_pixels_at_first_text_size = window.accent_pixel_count();
    window.press("escape");
    window.type_keys("++++");
    window.press("f");
    assert!(window.accent_pixel_count() > accent_pixels_at_first_text_size * 3 / 2);
}

#[test]
fn link_labels_keep_their_size_at_every_line_spacing() {
    let accent_pixels_at = |line_spacing: &str| {
        let mut window = TestWindow::open_in_window_with_config_file(
            size(px(900.0), px(700.0)),
            BOOK,
            &format!("line_spacing = {line_spacing}\n"),
        );
        window.press("f");
        window.accent_pixel_count()
    };
    let at_smallest = accent_pixels_at("1");
    let at_largest = accent_pixels_at("3");
    assert!(at_smallest.abs_diff(at_largest) < at_smallest / 20);
}

#[test]
fn link_labels_are_drawn_as_their_reference_picture() {
    let mut window = TestWindow::open(BOOK);
    window.press("f");
    assert_matches_reference("link-labels", &window.picture());
}

#[test]
fn link_labels_side_by_side_stand_apart() {
    let mut window = TestWindow::open(BOOK_WITH_LINKS_SIDE_BY_SIDE);
    window.press("f");
    assert_matches_reference("link-labels-side-by-side", &window.picture());
}

#[test]
fn link_label_on_picture_at_page_top_stays_inside_window() {
    let mut window = TestWindow::open_in_window_with_config_file(
        size(px(900.0), px(480.0)),
        BOOK_WITH_LINKED_PICTURES,
        "vertical_margin = 0\n",
    );
    window.press("j");
    window.press("f");
    assert_matches_reference("link-label-on-picture-at-page-top", &window.picture());
}

#[test]
fn click_on_picture_in_link_follows_it() {
    let mut window = TestWindow::open(BOOK_WITH_LINKED_PICTURES);
    assert!(!window.page_lines().contains(HARBOUR_BOARD_TITLE));
    window.click_on_picture(HARBOUR_BOARD_PICTURE);
    assert!(window.page_lines().contains(HARBOUR_BOARD_TITLE));
}

#[test]
fn picture_link_labels_are_drawn_as_their_reference_picture() {
    let mut window = TestWindow::open(BOOK_WITH_LINKED_PICTURES);
    window.press("f");
    assert_matches_reference("link-labels-of-pictures", &window.picture());
}
