use crate::reference_picture::assert_matches_reference;
use crate::test_window::TestWindow;

#[test]
fn page_shows_fonts_that_book_brings_and_falls_back_from_ones_it_cannot_show() {
    let mut window = TestWindow::open("brought-fonts");
    assert_matches_reference("brought-fonts", &window.picture());
}
