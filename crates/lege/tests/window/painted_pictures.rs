use crate::reference_picture::assert_matches_reference;
use crate::test_window::TestWindow;

const BOOK: &str = "painted-pictures";

#[test]
fn blocks_show_painted_bullets_and_pictures_dimmed_in_dark_theme() {
    let mut window = TestWindow::open(BOOK);
    assert_matches_reference("painted-pictures", &window.picture());
}

#[test]
fn blocks_show_painted_bullets_and_pictures_in_light_theme() {
    let mut window = TestWindow::open(BOOK);
    window.press("ctrl-r");
    assert_matches_reference("painted-pictures-in-light-theme", &window.picture());
}

#[test]
fn signs_and_run_show_painted_pictures_in_line() {
    let mut window = TestWindow::open(BOOK);
    window.type_keys("]]");
    assert_matches_reference("painted-pictures-in-line", &window.picture());
}
