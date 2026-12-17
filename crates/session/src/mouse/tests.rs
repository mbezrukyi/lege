use layout::Pixels;

use super::{Gesture, Mouse, PressCount};
use crate::test_session::TestSession;
use crate::{Key, PointInTheWindow};

const ONCE: PressCount = PressCount(1);
const TWICE: PressCount = PressCount(2);
const THREE_TIMES: PressCount = PressCount(3);
const PRESS: PointInTheWindow = PointInTheWindow {
    left: Pixels(40.0),
    top: Pixels(50.0),
};
const POINTER: PointInTheWindow = PointInTheWindow {
    left: Pixels(90.0),
    top: Pixels(70.0),
};
const KEYS_THAT_COVER_PAGE: [&str; 4] = ["t", "b", "?", ":"];

#[test]
fn press_and_release_is_click() {
    let mut mouse = Mouse::default();
    assert_eq!(mouse.press(PRESS, ONCE), None);
    assert_eq!(mouse.move_to(PRESS), None);
    assert_eq!(mouse.release(PRESS), Some(Gesture::Click(PRESS)));
    assert_eq!(mouse.release(PRESS), None);
}

#[test]
fn second_press_is_double_click_and_starts_no_drag() {
    let mut mouse = Mouse::default();
    assert_eq!(mouse.press(PRESS, TWICE), Some(Gesture::DoubleClick(PRESS)));
    assert_eq!(mouse.move_to(POINTER), None);
    assert_eq!(mouse.release(POINTER), None);
}

#[test]
fn third_press_is_no_gesture() {
    let mut mouse = Mouse::default();
    assert_eq!(mouse.press(PRESS, THREE_TIMES), None);
    assert_eq!(mouse.move_to(POINTER), None);
    assert_eq!(mouse.release(POINTER), None);
}

#[test]
fn drag_goes_on_back_to_its_press_and_ends_in_no_click() {
    let mut mouse = Mouse::default();
    mouse.press(PRESS, ONCE);
    for pointer in [POINTER, PRESS] {
        assert_eq!(
            mouse.move_to(pointer),
            Some(Gesture::Drag {
                press: PRESS,
                pointer
            })
        );
    }
    assert_eq!(mouse.release(PRESS), None);
    assert_eq!(mouse.move_to(POINTER), None);
}

#[test]
fn a_double_click_selects_the_word_and_enters_visual_mode() {
    let mut session = TestSession::open();
    session.double_click_on_the_word("gulls");
    assert_eq!(session.selected_on_the_page().as_deref(), Some("gulls"));
    assert_eq!(session.character_under_the_cursor().as_deref(), Some("s"));
    session.press("e");
    assert_eq!(session.copy().as_deref(), Some("gulls walked"));
}

#[test]
fn a_drag_selects_from_the_character_of_the_press_to_the_character_under_the_pointer() {
    let mut session = TestSession::open();
    session.drag_from_the_word_to_the_word("boy", "rope");
    assert_eq!(
        session.selected_on_the_page().as_deref(),
        Some("oy sat on a coil of rop")
    );
    assert_eq!(session.character_under_the_cursor().as_deref(), Some("p"));
    session.press("l");
    assert_eq!(session.copy().as_deref(), Some("oy sat on a coil of rope"));
}

#[test]
fn a_click_outside_a_selection_drops_it_and_a_click_inside_keeps_it() {
    let mut session = TestSession::open();
    session.drag_from_the_word_to_the_word("boy", "rope");
    session.click_on_the_word("coil");
    assert_ne!(session.selected_on_the_page(), None);
    session.click_on_the_word("masts,");
    assert_eq!(session.selected_on_the_page(), None);
    assert_eq!(session.word_under_the_cursor(), None);
}

#[test]
fn a_plain_click_on_text_does_nothing() {
    let mut session = TestSession::open();
    session.click_on_the_word("masts,");
    assert_eq!(session.word_under_the_cursor(), None);
    session.press("v");
    session.click_on_the_word("masts,");
    assert_eq!(session.word_under_the_cursor().as_deref(), Some("The"));
}

#[test]
fn drag_goes_on_after_key_closes_box() {
    for key in KEYS_THAT_COVER_PAGE {
        let mut session = TestSession::open();
        let pointer = session.point_on_the_word("rope");
        session.press_mouse_at(session.point_on_the_word("boy"));
        session.press(key);
        session.move_pressed_mouse_to(pointer);
        session.press_key(Key::Escape);
        assert_eq!(session.selected_on_the_page(), None, "{key}");
        session.move_pressed_mouse_to(pointer);
        assert_eq!(
            session.selected_on_the_page().as_deref(),
            Some("oy sat on a coil of rop"),
            "{key}"
        );
    }
}

#[test]
fn press_on_box_starts_drag_once_key_closes_it() {
    for key in KEYS_THAT_COVER_PAGE {
        let mut session = TestSession::open();
        session.press(key);
        session.press_mouse_at(session.point_on_the_word("boy"));
        session.press_key(Key::Escape);
        session.move_pressed_mouse_to(session.point_on_the_word("rope"));
        assert_eq!(
            session.selected_on_the_page().as_deref(),
            Some("oy sat on a coil of rop"),
            "{key}"
        );
    }
}

#[test]
fn double_click_on_box_selects_nothing() {
    for key in KEYS_THAT_COVER_PAGE {
        let mut session = TestSession::open();
        session.press(key);
        session.double_click_on_the_word("gulls");
        session.press_key(Key::Escape);
        assert_eq!(session.selected_on_the_page(), None, "{key}");
    }
}

#[test]
fn drag_through_book_switch_selects_from_its_press_on_new_page() {
    let mut session = TestSession::open();
    let press = session.point_on_the_word("boy");
    let pointer = session.point_on_the_word("rope");
    let mut other_session = TestSession::open_book("page-structure");
    other_session.press_mouse_at(press);
    other_session.move_pressed_mouse_to(pointer);
    let selected = other_session.selected_on_the_page();
    assert_ne!(selected, None);

    session.press_mouse_at(press);
    session.run(&format!("open {}", other_session.book_path().display()));
    session.move_pressed_mouse_to(pointer);
    assert_eq!(session.lines(), other_session.lines());
    assert_eq!(session.selected_on_the_page(), selected);
}
