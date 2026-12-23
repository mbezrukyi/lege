use crate::reference_picture::assert_matches_reference;
use crate::test_window::TestWindow;

const BOOK: &str = "code-grounds";

#[test]
fn code_stands_on_ground_in_dark_theme() {
    let mut window = TestWindow::open(BOOK);
    assert_matches_reference("code-grounds", &window.picture());
}

#[test]
fn code_stands_on_ground_in_light_theme() {
    let mut window = TestWindow::open(BOOK);
    window.press("ctrl-r");
    assert_matches_reference("code-grounds-in-light-theme", &window.picture());
}

#[test]
fn matches_show_on_code_grounds() {
    let mut window = TestWindow::open(BOOK);
    window.type_keys("/lamp");
    window.press("enter");
    assert_matches_reference("code-grounds-with-matches", &window.picture());
}

#[test]
fn code_grounds_keep_space_that_book_gives() {
    let mut window = TestWindow::open(BOOK);
    window.type_keys("]]");
    assert_matches_reference("code-grounds-in-styled-book", &window.picture());
}
