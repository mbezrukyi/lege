use gpui::px;

use crate::reference_picture::assert_matches_reference;
use crate::test_window::TestWindow;

const BOOK: &str = "wide-tables";

#[test]
fn wheel_with_shift_moves_wide_table_60_pixels_a_notch() {
    let mut window = TestWindow::open(BOOK);
    let page_before = window.page_lines();
    let left_before = window.left_of_word("Boat");
    window.turn_wheel_with_shift(-1.0);
    assert_eq!(window.left_of_word("Boat"), left_before - px(60.0));
    window.turn_wheel_with_shift(0.5);
    assert_eq!(window.left_of_word("Boat"), left_before - px(30.0));
    window.turn_wheel_with_shift(1.0);
    assert_eq!(window.page_lines(), page_before);
}

#[test]
fn two_fingers_sideways_move_wide_table_as_far_as_they_go() {
    let mut window = TestWindow::open(BOOK);
    let left_before = window.left_of_word("Boat");
    window.move_two_fingers_left(px(17.0), px(4.0));
    window.move_two_fingers_left(px(5.0), px(-3.0));
    assert_eq!(window.left_of_word("Boat"), left_before - px(22.0));
}

#[test]
fn scrolled_tables_show_arrows_and_stay_in_column() {
    let mut window = TestWindow::open(BOOK);
    window.type_keys("l");
    assert_matches_reference("wide-tables-scrolled", &window.picture());
}

#[test]
fn label_of_cut_link_stands_past_edge_of_column_and_past_arrow() {
    let mut window = TestWindow::open(BOOK);
    window.press("f");
    assert_matches_reference("wide-tables-link-labels", &window.picture());
}
