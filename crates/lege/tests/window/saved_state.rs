use std::time::Duration;

use session::Theme;

use crate::reference_picture::assert_matches_reference;
use crate::test_window::TestWindow;

const SHORTER_THAN_WRITE_WAIT: Duration = Duration::from_millis(900);
const REMAINING_WRITE_WAIT: Duration = Duration::from_millis(100);

#[test]
fn place_survives_quit_and_new_start() {
    let mut window = TestWindow::open("three-chapters");
    let first_page = window.page_lines();
    window.press("j");
    window.press("j");
    let third_page = window.page_lines();
    assert_ne!(third_page, first_page);
    window.press("q");
    assert!(!window.is_open());
    assert_eq!(window.start_again().page_lines(), third_page);
}

#[test]
fn place_is_written_one_second_after_last_key_with_no_quit() {
    let mut window = TestWindow::open("three-chapters");
    let first_page = window.page_lines();
    window.press("j");
    window.wait(SHORTER_THAN_WRITE_WAIT);
    window.press("j");
    let third_page = window.page_lines();
    window.wait(SHORTER_THAN_WRITE_WAIT);
    assert_eq!(window.start_again().page_lines(), first_page);
    window.wait(REMAINING_WRITE_WAIT);
    assert_eq!(window.start_again().page_lines(), third_page);
}

#[test]
fn plus_and_minus_change_text_size_and_new_start_keeps_it() {
    let mut window = TestWindow::open("three-chapters");
    let page_at_default_size = window.page_lines();
    window.press("+");
    let page_at_larger_size = window.page_lines();
    assert_ne!(page_at_larger_size, page_at_default_size);
    window.press("q");
    let mut started_again = window.start_again();
    assert_eq!(started_again.page_lines(), page_at_larger_size);
    started_again.press("-");
    assert_eq!(started_again.page_lines(), page_at_default_size);
}

#[test]
fn ctrl_r_switches_to_light_theme_and_new_start_keeps_it() {
    let mut window = TestWindow::open("page-structure");
    assert_eq!(window.theme(), Theme::Dark);
    window.press("ctrl-r");
    assert_eq!(window.theme(), Theme::Light);
    assert_matches_reference("page-structure-in-light-theme", &window.picture());
    window.press("q");
    let mut started_again = window.start_again();
    assert_eq!(started_again.theme(), Theme::Light);
    started_again.press("ctrl-r");
    assert_matches_reference("page-structure", &started_again.picture());
}
