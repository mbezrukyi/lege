use crate::reference_picture::assert_matches_reference;
use crate::test_window::TestWindow;

const BOOK: &str = "borders-and-grounds";

#[test]
fn blocks_show_their_borders_and_grounds_in_dark_theme_greys() {
    let mut window = TestWindow::open(BOOK);
    assert_matches_reference("borders-and-grounds", &window.picture());
}

#[test]
fn blocks_show_their_borders_and_grounds_in_light_theme_greys() {
    let mut window = TestWindow::open(BOOK);
    window.press("ctrl-r");
    assert_matches_reference("borders-and-grounds-in-light-theme", &window.picture());
}

#[test]
fn words_and_picture_show_their_borders_and_grounds_in_line() {
    let mut window = TestWindow::open(BOOK);
    window.type_keys("]]");
    assert_matches_reference("borders-and-grounds-in-line", &window.picture());
}

#[test]
fn words_and_picture_show_their_borders_and_grounds_in_line_in_light_theme() {
    let mut window = TestWindow::open(BOOK);
    window.press("ctrl-r");
    window.type_keys("]]");
    assert_matches_reference(
        "borders-and-grounds-in-line-in-light-theme",
        &window.picture(),
    );
}

#[test]
fn borders_and_grounds_stay_open_at_page_end() {
    let mut window = TestWindow::open(BOOK);
    window.type_keys("]]]]");
    assert_matches_reference("borders-and-grounds-at-page-end", &window.picture());
    window.press("j");
    assert_matches_reference("borders-and-grounds-after-page-end", &window.picture());
}
