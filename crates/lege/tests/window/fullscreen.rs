use crate::test_window::TestWindow;

#[test]
fn capital_f_toggles_fullscreen() {
    let mut window = TestWindow::open("three-chapters");
    assert!(!window.is_fullscreen());
    window.press("shift-f");
    assert!(window.is_fullscreen());
    window.press("shift-f");
    assert!(!window.is_fullscreen());
}

#[test]
fn fullscreen_command_toggles_fullscreen() {
    let mut window = TestWindow::open("three-chapters");
    window.type_keys(":fullscreen");
    window.press("enter");
    assert!(window.is_fullscreen());
}
