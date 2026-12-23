use crate::reference_picture::assert_matches_reference;
use crate::test_window::TestWindow;

const BOOK: &str = "spanning-cells";

#[test]
fn titles_stand_over_their_table_columns_and_lines_go_around_what_cell_spans() {
    let mut window = TestWindow::open(BOOK);
    assert_matches_reference("spanning-cells", &window.picture());
}

#[test]
fn spanning_cells_are_cut_at_column_edge_and_stay_open_at_page_end() {
    let mut window = TestWindow::open(BOOK);
    window.type_keys("]]]]l");
    assert_matches_reference("spanning-cells-scrolled", &window.picture());
}
