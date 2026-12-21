use crate::Event;
use crate::test_session::{BOOK_WITH_WIDE_TABLES, TestSession};

const TABLE_AT_ITS_START: &str = "Boat Harbourmaster Registration Departure Destination \u{203a}";
const TABLE_ONE_COLUMN_FROM_ITS_START: &str =
    "Harbourmaster Registration Departure Destination Passengers \u{2039} \u{203a}";
const TABLE_ONE_COLUMN_FROM_ITS_END: &str =
    "Registration Departure Destination Passengers Lighthouse \u{2039} \u{203a}";
const TABLE_AT_ITS_END: &str = "Departure Destination Passengers Lighthouse Breakwater \u{2039}";

fn open() -> TestSession {
    TestSession::open_book(BOOK_WITH_WIDE_TABLES)
}

fn first_table(session: &TestSession) -> String {
    session.whole_words_beside("Boat")
}

fn session_on_first_word_of_table() -> TestSession {
    let mut session = open();
    session.press("v");
    for _ in 0..30 {
        if session.word_under_cursor().as_deref() == Some("Boat") {
            return session;
        }
        session.press("w");
    }
    panic!("no word Boat on the page");
}

#[test]
fn cursor_brings_its_table_column_and_no_more() {
    let mut session = session_on_first_word_of_table();
    assert_eq!(first_table(&session), TABLE_AT_ITS_START);
    session.press("4w");
    assert_eq!(session.word_under_cursor().as_deref(), Some("Destination"));
    assert_eq!(first_table(&session), TABLE_AT_ITS_START);
    session.press("2w");
    assert_eq!(session.word_under_cursor().as_deref(), Some("Lighthouse"));
    assert_eq!(first_table(&session), TABLE_ONE_COLUMN_FROM_ITS_END);
    session.press("w");
    assert_eq!(session.word_under_cursor().as_deref(), Some("Breakwater"));
    assert_eq!(first_table(&session), TABLE_AT_ITS_END);
    session.press("7b");
    assert_eq!(session.word_under_cursor().as_deref(), Some("Boat"));
    assert_eq!(first_table(&session), TABLE_AT_ITS_START);
}

#[test]
fn line_keys_of_visual_mode_go_down_hidden_table_column() {
    let mut session = session_on_first_word_of_table();
    session.press("7w");
    session.press("j");
    assert_eq!(session.word_under_cursor().as_deref(), Some("1,280,000"));
    session.press("j");
    assert_eq!(session.word_under_cursor().as_deref(), Some("316,540"));
}

#[test]
fn copy_holds_hidden_cells() {
    let mut session = session_on_first_word_of_table();
    session.press("v7we");
    assert_eq!(first_table(&session), TABLE_AT_ITS_END);
    assert_eq!(
        session.copy().as_deref(),
        Some(
            "Boat\nHarbourmaster\nRegistration\nDeparture\nDestination\nPassengers\nLighthouse\nBreakwater"
        )
    );
}

#[test]
fn v_lands_on_first_word_that_shows_whole() {
    let mut session = open();
    session.press("]]jll");
    let first_row = session.first_line();
    let shown_before = session.whole_words_beside(&first_row);
    session.press("v");
    let word_under_cursor = session.word_under_cursor().unwrap();
    assert_eq!(
        Some(word_under_cursor.as_str()),
        shown_before.split(' ').next()
    );
    assert_eq!(session.whole_words_beside(&first_row), shown_before);
}

#[test]
fn table_keeps_its_position_after_visual_mode() {
    let mut session = session_on_first_word_of_table();
    session.press("7w");
    session.press("v");
    session.copy();
    assert_eq!(first_table(&session), TABLE_AT_ITS_END);
}

#[test]
fn double_click_selects_word_that_scrolled_table_shows() {
    let mut session = open();
    session.press("3l");
    session.double_click_on_word("Breakwater");
    assert_eq!(session.selected_on_page().as_deref(), Some("Breakwater"));
    assert_eq!(first_table(&session), TABLE_AT_ITS_END);
}

#[test]
fn drag_selects_from_word_to_word_that_scrolled_table_shows() {
    let mut session = open();
    session.press("3l");
    session.drag_from_word_to_word("Passengers", "Breakwater");
    assert_eq!(
        session.selected_on_page().as_deref(),
        Some("ngers Lighthouse Breakw")
    );
    assert_eq!(first_table(&session), TABLE_AT_ITS_END);
}

#[test]
fn table_scrolls_to_cursor_once_mouse_button_is_released() {
    let mut session = open();
    let press = session.point_on_character("Destination", 6);
    let pointer = session.point_on_character("Passengers", 2);
    session.press_mouse_at(press);
    session.move_pressed_mouse_to(pointer);
    assert_eq!(session.selected_on_page().as_deref(), Some("ation Pas"));
    assert_eq!(first_table(&session), TABLE_AT_ITS_START);
    session.send(Event::MouseReleased(pointer));
    assert_eq!(session.selected_on_page().as_deref(), Some("ation Pas"));
    assert_eq!(first_table(&session), TABLE_ONE_COLUMN_FROM_ITS_START);
}

#[test]
fn double_click_on_word_that_edge_cuts_selects_it_and_brings_it_whole() {
    let mut session = open();
    session.double_click_at(session.point_on_character("Passengers", 2));
    assert_eq!(session.selected_on_page().as_deref(), Some("Passengers"));
    assert_eq!(first_table(&session), TABLE_ONE_COLUMN_FROM_ITS_START);
}

#[test]
fn j_goes_from_text_into_table_column_that_shows_below_it() {
    let mut session = open();
    session.press("3lvjjj");
    assert_eq!(session.word_under_cursor().as_deref(), Some("Registration"));
    assert_eq!(first_table(&session), TABLE_ONE_COLUMN_FROM_ITS_END);
}
