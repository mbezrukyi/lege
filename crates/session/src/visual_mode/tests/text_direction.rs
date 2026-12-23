use crate::test_session::{BOOK_WITH_TEXT_DIRECTION, TestSession};

const HARBOUR: &str = "נמל";
const HARBOUR_LETTERS: [&str; 3] = ["נ", "מ", "ל"];
const SEA: &str = "ים";
const SHIP: &str = "ספינה";
const LIGHTHOUSE: &str = "מגדלור";
const LIGHTHOUSE_SECOND_LETTER: &str = "ג";
const FIRST_LINE: &str = "נמל ים ספינה עוגן מגדלור רוח חבל מפרש דג סירה חוף גל ספינה";

fn session_in_hebrew_paragraph() -> TestSession {
    let mut session = TestSession::open_book(BOOK_WITH_TEXT_DIRECTION);
    session.press("v");
    session
}

fn word_and_letter_after(session: &mut TestSession, keys: &str) -> (String, String) {
    session.press(keys);
    (
        session.word_under_cursor().unwrap(),
        session.character_under_cursor().unwrap(),
    )
}

fn on(word: &str, letter: &str) -> (String, String) {
    (word.to_string(), letter.to_string())
}

#[test]
fn letter_keys_follow_reading_order() {
    let mut session = session_in_hebrew_paragraph();
    let [first, second, third] = HARBOUR_LETTERS;
    assert_eq!(word_and_letter_after(&mut session, ""), on(HARBOUR, first));
    assert_eq!(
        word_and_letter_after(&mut session, "l"),
        on(HARBOUR, second)
    );
    assert_eq!(word_and_letter_after(&mut session, "e"), on(HARBOUR, third));
    assert_eq!(
        word_and_letter_after(&mut session, "h"),
        on(HARBOUR, second)
    );
    session.press("w");
    assert_eq!(session.word_under_cursor().as_deref(), Some(SEA));
    session.press("$");
    assert_eq!(session.word_under_cursor().as_deref(), Some(SHIP));
    assert_eq!(word_and_letter_after(&mut session, "0"), on(HARBOUR, first));
}

#[test]
fn j_and_k_go_to_letter_straight_below_and_above() {
    let mut session = session_in_hebrew_paragraph();
    let [_, _, third] = HARBOUR_LETTERS;
    session.press("ll");
    assert_eq!(
        word_and_letter_after(&mut session, "j"),
        on(LIGHTHOUSE, LIGHTHOUSE_SECOND_LETTER)
    );
    assert_eq!(word_and_letter_after(&mut session, "k"), on(HARBOUR, third));
}

#[test]
fn copy_holds_words_in_reading_order() {
    let mut session = session_in_hebrew_paragraph();
    session.press("v3e");
    assert_eq!(session.copy(), Some(format!("{HARBOUR} {SEA} {SHIP}")));
    let mut session = session_in_hebrew_paragraph();
    session.press("V");
    assert_eq!(session.copy().as_deref(), Some(FIRST_LINE));
}

#[test]
fn drag_selects_from_pressed_letter_to_letter_under_pointer() {
    let mut session = TestSession::open_book(BOOK_WITH_TEXT_DIRECTION);
    session.drag(
        session.point_on_character(HARBOUR, 1),
        session.point_on_character(SEA, 0),
    );
    let [_, second, third] = HARBOUR_LETTERS;
    assert_eq!(session.copy(), Some(format!("{second}{third} י")));
}

#[test]
fn cursor_brings_hidden_table_column_at_left() {
    let mut session = TestSession::open_book(BOOK_WITH_TEXT_DIRECTION);
    session.press("4]]v");
    let mut steps = 0;
    while session.word_under_cursor().as_deref() != Some("Breakwater") {
        session.press("w");
        steps += 1;
        assert!(steps < 100, "no word Breakwater on the page");
    }
    assert_eq!(
        session.whole_words_beside("Boat"),
        "Departure Destination Passengers Lighthouse Breakwater \u{203a}"
    );
    session.press("7b");
    assert_eq!(session.word_under_cursor().as_deref(), Some("Boat"));
    assert_eq!(
        session.whole_words_beside("Boat"),
        "Boat Harbourmaster Registration Departure Destination \u{2039}"
    );
}
