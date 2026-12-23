use crate::reference_picture::assert_matches_reference;
use crate::test_window::TestWindow;

const BOOK: &str = "repeated-heads";

#[test]
fn head_and_foot_stand_again_around_rows_with_their_borders_and_grounds() {
    let mut window = TestWindow::open(BOOK);
    window.press("j");
    assert_matches_reference("repeated-heads", &window.picture());
}

#[test]
fn links_in_repeats_get_link_labels() {
    let mut window = TestWindow::open(BOOK);
    window.type_keys("jf");
    assert_matches_reference("repeated-heads-link-labels", &window.picture());
}

#[test]
fn repeated_head_is_cut_at_column_edge_with_arrow_beside_it() {
    let mut window = TestWindow::open(BOOK);
    window.type_keys("]]]]jl");
    assert_matches_reference("repeated-heads-scrolled", &window.picture());
}
