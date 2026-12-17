use crate::test_window::TestWindow;

#[test]
fn book_opens_at_its_first_page() {
    let mut window = TestWindow::open("three-chapters");
    insta::assert_snapshot!(window.page_lines());
}

#[test]
fn j_turns_to_next_page() {
    let mut window = TestWindow::open("three-chapters");
    window.press("j");
    insta::assert_snapshot!(window.page_lines());
}

#[test]
fn k_turns_back_to_page_before() {
    let mut window = TestWindow::open("three-chapters");
    let first_page = window.page_lines();
    window.press("j");
    assert_ne!(window.page_lines(), first_page);
    window.press("k");
    assert_eq!(window.page_lines(), first_page);
}

#[test]
fn page_is_drawn_in_light_text_on_dark_ground() {
    let mut window = TestWindow::open("three-chapters");
    let share = window.light_pixel_share();
    assert!(share > 0.01 && share < 0.5, "the share is {share}");
}

#[test]
fn q_closes_window() {
    let mut window = TestWindow::open("three-chapters");
    assert!(window.is_open());
    window.press("q");
    assert!(!window.is_open());
}
