use crate::test_book;
use crate::test_window::TestWindow;

#[test]
fn window_title_is_book_name() {
    let mut window = TestWindow::open("three-chapters");
    assert_eq!(window.title(), "Three Chapters");
}

#[test]
fn window_title_follows_opened_book() {
    let mut window = TestWindow::open("three-chapters");
    window.open_typed_path(&test_book::zipped("no-contents"));
    assert_eq!(window.title(), "No Contents");
}
