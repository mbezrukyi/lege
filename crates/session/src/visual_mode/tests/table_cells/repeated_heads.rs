use super::words_after_each;
use crate::test_session::{BOOK_WITH_REPEATED_HEADS, TestSession};

const WATERS: [&str; 4] = ["Falling", "Low", "Rising", "High"];
const HOUR_COUNT: usize = 40;

fn session_on(text: &str) -> TestSession {
    let mut session = TestSession::open_book(BOOK_WITH_REPEATED_HEADS);
    session.search(text);
    session.press("v");
    session
}

#[test]
fn j_and_k_go_from_row_to_row_past_repeats() {
    let waters: Vec<&str> = WATERS.into_iter().cycle().take(HOUR_COUNT).collect();
    let mut session = session_on("Water");
    assert_eq!(
        words_after_each(&mut session, &"j".repeat(HOUR_COUNT)),
        waters
    );
    assert_eq!(words_after_each(&mut session, "j"), ["measured"]);
    let waters_from_last: Vec<&str> = waters.into_iter().rev().collect();
    assert_eq!(
        words_after_each(&mut session, &"k".repeat(HOUR_COUNT)),
        waters_from_last
    );
    assert_eq!(words_after_each(&mut session, "k"), ["Water"]);
}

#[test]
fn cursor_starts_on_first_row_under_repeated_head() {
    let mut session = TestSession::open_book(BOOK_WITH_REPEATED_HEADS);
    session.press("jv");
    let first_line = session.first_line();
    session.press("V");
    assert!(first_line.starts_with("Hour"));
    assert_eq!(session.copy(), Some(first_line));
}

#[test]
fn double_click_on_repeat_selects_nothing() {
    let mut session = TestSession::open_book(BOOK_WITH_REPEATED_HEADS);
    session.press("j");
    session.double_click_on_word("Water");
    assert_eq!(session.selected_on_page(), None);
}

#[test]
fn copy_over_pages_holds_head_and_foot_once() {
    let mut session = session_on("Water");
    session.press("v");
    session.search("Nobody");
    let copied = session.copy().unwrap();
    let lines: Vec<&str> = copied.lines().collect();
    assert_eq!(
        lines[..4],
        ["Water", "Keeper\u{2019}s sky", "Hour 1", "Falling"]
    );
    assert_eq!(
        lines[lines.len() - 5..],
        ["Clear", "Forty", "measured", "by hand", "N"]
    );
    let cells_in_row = 3;
    assert_eq!(
        lines.len(),
        2 + HOUR_COUNT * cells_in_row + cells_in_row + 1
    );
}
