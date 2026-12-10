use std::time::Duration;

use session::Theme;

use crate::reference_picture::assert_matches_reference;
use crate::test_reader::TestReader;

const SHORTER_THAN_THE_WAIT_BEFORE_A_WRITE: Duration = Duration::from_millis(900);
const REST_OF_THE_WAIT_BEFORE_A_WRITE: Duration = Duration::from_millis(100);

#[test]
fn the_place_survives_a_quit_and_a_new_start() {
    let mut reader = TestReader::open("three-chapters");
    let first_page = reader.lines_of_the_page();
    reader.press("j");
    reader.press("j");
    let third_page = reader.lines_of_the_page();
    assert_ne!(third_page, first_page);
    reader.press("q");
    assert!(!reader.is_open());
    assert_eq!(reader.start_again().lines_of_the_page(), third_page);
}

#[test]
fn the_place_is_written_a_second_after_the_last_key_with_no_quit() {
    let mut reader = TestReader::open("three-chapters");
    let first_page = reader.lines_of_the_page();
    reader.press("j");
    reader.wait(SHORTER_THAN_THE_WAIT_BEFORE_A_WRITE);
    reader.press("j");
    let third_page = reader.lines_of_the_page();
    reader.wait(SHORTER_THAN_THE_WAIT_BEFORE_A_WRITE);
    assert_eq!(reader.start_again().lines_of_the_page(), first_page);
    reader.wait(REST_OF_THE_WAIT_BEFORE_A_WRITE);
    assert_eq!(reader.start_again().lines_of_the_page(), third_page);
}

#[test]
fn plus_and_minus_change_the_text_size_and_a_new_start_keeps_it() {
    let mut reader = TestReader::open("three-chapters");
    let page_at_the_default_size = reader.lines_of_the_page();
    reader.press("+");
    let page_at_a_larger_size = reader.lines_of_the_page();
    assert_ne!(page_at_a_larger_size, page_at_the_default_size);
    reader.press("q");
    let mut started_again = reader.start_again();
    assert_eq!(started_again.lines_of_the_page(), page_at_a_larger_size);
    started_again.press("-");
    assert_eq!(started_again.lines_of_the_page(), page_at_the_default_size);
}

#[test]
fn ctrl_r_switches_to_the_light_theme_and_a_new_start_keeps_it() {
    let mut reader = TestReader::open("page-structure");
    assert_eq!(reader.theme(), Theme::Dark);
    reader.press("ctrl-r");
    assert_eq!(reader.theme(), Theme::Light);
    assert_matches_reference(
        "a-justified-page-in-the-light-theme",
        &reader.picture_of_the_window(),
    );
    reader.press("q");
    let mut started_again = reader.start_again();
    assert_eq!(started_again.theme(), Theme::Light);
    started_again.press("ctrl-r");
    assert_matches_reference("a-justified-page", &started_again.picture_of_the_window());
}
