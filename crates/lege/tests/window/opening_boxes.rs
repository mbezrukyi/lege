use std::time::Duration;

use image::RgbaImage;

use crate::test_window::TestWindow;

const BOOK: &str = "nested-contents";
const HALF_OF_OPENING: Duration = Duration::from_millis(60);

fn picture_with_no_animation(keys: &'static str) -> RgbaImage {
    let mut window = TestWindow::open(BOOK);
    window.type_keys(keys);
    window.picture()
}

#[test]
fn box_shows_in_first_frame_and_changes_until_it_is_open() {
    let mut window = TestWindow::open(BOOK).animated();
    let page = window.picture();
    window.press("t");
    let first_frame = window.picture();
    assert!(first_frame != page);
    window.wait(HALF_OF_OPENING);
    let middle_frame = window.picture();
    assert!(middle_frame != first_frame);
    window.wait_until_box_is_open();
    let last_frame = window.picture();
    assert!(last_frame != middle_frame);
    assert!(last_frame == picture_with_no_animation("t"));
}

#[test]
fn window_asks_for_frames_only_while_box_opens() {
    let mut window = TestWindow::open(BOOK).animated();
    window.asks_for_next_frame();
    assert!(!window.asks_for_next_frame());
    window.press("t");
    assert!(window.asks_for_next_frame());
    window.wait_until_box_is_open();
    window.asks_for_next_frame();
    assert!(!window.asks_for_next_frame());
}

#[test]
fn closed_box_is_gone_in_first_frame() {
    let mut window = TestWindow::open(BOOK).animated();
    let page = window.picture();
    window.press("t");
    window.wait_until_box_is_open();
    window.press("escape");
    assert!(window.picture() == page);
}

#[test]
fn keys_act_while_box_still_opens() {
    let mut window_with_no_animation = TestWindow::open(BOOK);
    let mut window = TestWindow::open(BOOK).animated();
    window_with_no_animation.type_keys("t5j");
    window.type_keys("t5j");
    assert_eq!(window.words(), window_with_no_animation.words());
    assert!(window.picture() != window_with_no_animation.picture());
    window_with_no_animation.press("enter");
    window.press("enter");
    assert_eq!(window.page_lines(), window_with_no_animation.page_lines());
    assert!(window.picture() == window_with_no_animation.picture());
}

#[test]
fn box_opened_again_is_animated_again() {
    let mut window = TestWindow::open(BOOK).animated();
    window.press("t");
    window.wait_until_box_is_open();
    let open_box = window.picture();
    window.press("escape");
    window.press("t");
    assert!(window.picture() != open_box);
}

#[test]
fn command_box_is_not_animated() {
    let mut window = TestWindow::open(BOOK).animated();
    window.type_keys(":se");
    let first_frame = window.picture();
    window.wait_until_box_is_open();
    assert!(window.picture() == first_frame);
}
