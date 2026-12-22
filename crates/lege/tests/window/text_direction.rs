use crate::reference_picture::assert_matches_reference;
use crate::test_window::TestWindow;

const BOOK: &str = "text-direction";
const BOOK_WITH_NAMES_FROM_RIGHT_TO_LEFT: &str = "names-from-right-to-left";

fn window_at_english_chapter() -> TestWindow {
    let mut window = TestWindow::open(BOOK);
    window.type_keys("4]]");
    window
}

#[test]
fn chapter_from_right_to_left_starts_every_line_marker_and_table_at_right() {
    let mut window = window_at_english_chapter();
    assert_matches_reference("text-direction", &window.picture());
}

#[test]
fn h_moves_table_from_right_to_left_to_its_hidden_part_at_left() {
    let mut window = window_at_english_chapter();
    window.type_keys("9h");
    assert_matches_reference("text-direction-scrolled", &window.picture());
}

#[test]
fn contents_entry_from_right_to_left_stands_at_right_and_lower_level_is_set_in_from_there() {
    let mut window = TestWindow::open(BOOK_WITH_NAMES_FROM_RIGHT_TO_LEFT);
    window.press("t");
    assert_matches_reference("table-of-contents-from-right-to-left", &window.picture());
}

#[test]
fn name_from_right_to_left_in_recent_books_stands_at_left() {
    let mut window = TestWindow::open(BOOK_WITH_NAMES_FROM_RIGHT_TO_LEFT);
    window.press("q");
    let mut started_again = window.start_again();
    started_again.press("b");
    assert_matches_reference("recent-books-from-right-to-left", &started_again.picture());
}

#[test]
fn name_from_right_to_left_in_position_box_stands_in_middle() {
    let mut window = TestWindow::open(BOOK_WITH_NAMES_FROM_RIGHT_TO_LEFT);
    window.press("ctrl-g");
    assert_matches_reference("position-box-from-right-to-left", &window.picture());
}

#[test]
fn name_from_right_to_left_in_position_box_with_marks_stands_at_left() {
    let mut window = TestWindow::open(BOOK_WITH_NAMES_FROM_RIGHT_TO_LEFT);
    window.type_keys("ma]]mb'");
    assert_matches_reference(
        "position-box-with-marks-from-right-to-left",
        &window.picture(),
    );
}
