use crate::reference_picture::assert_matches_reference;
use crate::test_window::TestWindow;

const BOOK: &str = "text-direction";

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
