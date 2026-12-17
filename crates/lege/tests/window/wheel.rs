use gpui::Modifiers;

use crate::test_window::TestWindow;

const ONE_NOTCH_TOWARDS_USER: f32 = -1.0;
const ONE_NOTCH_AWAY_FROM_USER: f32 = 1.0;
const HALF_NOTCH_TOWARDS_USER: f32 = -0.5;

#[test]
fn one_wheel_notch_turns_one_page() {
    let mut window = TestWindow::open("three-chapters");
    let first_page = window.page_lines();
    window.press("j");
    let second_page = window.page_lines();
    window.press("k");

    window.turn_wheel(ONE_NOTCH_TOWARDS_USER, Modifiers::default());
    assert_eq!(window.page_lines(), second_page);
    window.turn_wheel(ONE_NOTCH_AWAY_FROM_USER, Modifiers::default());
    assert_eq!(window.page_lines(), first_page);
}

#[test]
fn two_half_notches_turn_one_page() {
    let mut window = TestWindow::open("three-chapters");
    let first_page = window.page_lines();

    window.turn_wheel(HALF_NOTCH_TOWARDS_USER, Modifiers::default());
    assert_eq!(window.page_lines(), first_page);
    window.turn_wheel(HALF_NOTCH_TOWARDS_USER, Modifiers::default());
    assert_ne!(window.page_lines(), first_page);
}

#[test]
fn control_with_wheel_changes_text_size() {
    let mut window = TestWindow::open("three-chapters");
    let height = window.tallest_line_height();

    window.turn_wheel(ONE_NOTCH_AWAY_FROM_USER, Modifiers::control());
    let taller_line = window.tallest_line_height();
    assert!(taller_line > height);
    window.turn_wheel(ONE_NOTCH_TOWARDS_USER, Modifiers::control());
    assert_eq!(window.tallest_line_height(), height);
}
