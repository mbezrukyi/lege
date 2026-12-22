use crate::reference_picture::assert_matches_reference;
use crate::test_window::TestWindow;

const BOOK: &str = "lined-tables";

#[test]
fn tables_show_their_lines_and_grounds_in_greys_of_dark_theme() {
    let mut window = TestWindow::open(BOOK);
    assert_matches_reference("lined-tables", &window.picture());
}

#[test]
fn tables_show_their_lines_and_grounds_in_greys_of_light_theme() {
    let mut window = TestWindow::open(BOOK);
    window.press("ctrl-r");
    assert_matches_reference("lined-tables-in-light-theme", &window.picture());
}

#[test]
fn link_picture_keeps_ground_of_its_cell_on_dimmed_page() {
    let mut window = TestWindow::open(BOOK);
    window.press("f");
    assert_matches_reference("lined-tables-link-labels", &window.picture());
}

#[test]
fn lines_are_drawn_in_every_style() {
    let mut window = TestWindow::open(BOOK);
    window.type_keys("]]");
    assert_matches_reference("lined-tables-in-every-style", &window.picture());
}

#[test]
fn lines_and_grounds_move_with_wide_table_and_stay_open_at_page_end() {
    let mut window = TestWindow::open(BOOK);
    window.type_keys("]]]]l");
    assert_matches_reference("lined-tables-scrolled", &window.picture());
}
