use crate::test_session::{BOOK_WITH_FLOATED_TEXT, TestSession};

#[test]
fn copy_holds_large_first_letter_with_no_break_before_its_word() {
    let mut session = TestSession::open_book(BOOK_WITH_FLOATED_TEXT);
    session.press("vv3e");
    assert_eq!(session.copy().as_deref(), Some("Call me Ishmael."));
}

#[test]
fn search_finds_word_with_and_without_its_large_first_letter() {
    let mut session = TestSession::open_book(BOOK_WITH_FLOATED_TEXT);
    for text in ["Call me Ishmael", "all me Ishmael"] {
        session.search(text);
        assert_eq!(session.command_box(), format!("/{text}, match 1 of 1"));
    }
}

#[test]
fn copy_holds_note_number_and_its_space() {
    let mut session = TestSession::open_book(BOOK_WITH_FLOATED_TEXT);
    session.press("]]v}v5e");
    assert_eq!(session.copy().as_deref(), Some("2. The lamps came later."));
}

#[test]
fn line_keys_take_large_first_letter_with_its_line() {
    let mut session = TestSession::open_book(BOOK_WITH_FLOATED_TEXT);
    session.press("vw");
    assert_eq!(session.word_under_cursor().as_deref(), Some("me"));
    session.press("0");
    assert_eq!(session.word_under_cursor().as_deref(), Some("C"));
    session.press("$0");
    assert_eq!(session.word_under_cursor().as_deref(), Some("C"));
    let first_line = session.lines()[1].clone();
    assert!(first_line.starts_with("all me Ishmael."), "{first_line}");
    for keys in ["V", "wV"] {
        session.press(keys);
        assert_eq!(session.copy(), Some(format!("C{first_line}")));
        session.press("v");
    }
}

#[test]
fn j_and_k_stop_on_line_beside_large_first_letter() {
    let mut session = TestSession::open_book(BOOK_WITH_FLOATED_TEXT);
    session.press("v");
    let mut word_after = |keys: &str| {
        session.press(keys);
        session.word_under_cursor().unwrap()
    };
    assert_eq!(word_after("j"), "having");
    assert_eq!(word_after("j0"), "to");
    assert_eq!(word_after("k"), "having");
    assert_eq!(word_after("k"), "all");
}

#[test]
fn line_keys_take_note_number_with_its_line() {
    let mut session = TestSession::open_book(BOOK_WITH_FLOATED_TEXT);
    session.press("]]v}w");
    assert_eq!(session.word_under_cursor().as_deref(), Some("The"));
    session.press("0");
    assert_eq!(session.word_under_cursor().as_deref(), Some("2."));
    session.press("wV");
    assert_eq!(session.copy().as_deref(), Some("2. The lamps came later."));
}

fn session_on_side_note() -> TestSession {
    let mut session = TestSession::open_book(BOOK_WITH_FLOATED_TEXT);
    session.press("]]]]v");
    assert_eq!(session.word_under_cursor().as_deref(), Some("The"));
    session
}

#[test]
fn j_and_k_go_down_and_up_side_note_and_line_keys_stay_in_it() {
    let mut session = session_on_side_note();
    let mut word_after = |keys: &str| {
        session.press(keys);
        session.word_under_cursor().unwrap()
    };
    assert_eq!(word_after("$"), "at");
    assert_eq!(word_after("0"), "The");
    assert_eq!(word_after("j"), "dusk");
    assert_eq!(word_after("$"), "dawn.");
    assert_eq!(word_after("0"), "dusk");
    assert_eq!(word_after("k"), "The");
    session.press("jV");
    assert_eq!(
        session.copy().as_deref(),
        Some("dusk and puts them out at dawn.")
    );
}

#[test]
fn j_goes_from_side_note_end_down_to_text_under_it() {
    let mut session = session_on_side_note();
    session.press("jjV");
    assert_eq!(
        session.copy().as_deref(),
        Some("cleans the glass, fills the oil and writes the hour in his book.")
    );
}

#[test]
fn j_and_k_go_down_and_up_text_beside_side_note() {
    let mut session = session_on_side_note();
    let mut word_after = |keys: &str| {
        session.press(keys);
        session.word_under_cursor().unwrap()
    };
    assert_eq!(word_after("}"), "Every");
    assert_eq!(word_after("j"), "and");
    assert_eq!(word_after("j"), "cleans");
    assert_eq!(word_after("k"), "and");
    assert_eq!(word_after("k"), "Every");
    assert_eq!(word_after("$"), "rocks");
}

fn session_on_lowered_notes() -> TestSession {
    let mut session = TestSession::open_book(BOOK_WITH_FLOATED_TEXT);
    session.press("7]]v");
    assert_eq!(session.word_under_cursor().as_deref(), Some("The"));
    session
}

#[test]
fn note_that_stands_below_its_line_takes_no_words_from_that_line() {
    let mut session = session_on_lowered_notes();
    session.search("by the");
    assert_eq!(session.word_under_cursor().as_deref(), Some("by"));
    session.press("V");
    assert_eq!(
        session.copy().as_deref(),
        Some("The keeper rows out to the rocks and looks at all the Lamps litlamps by the")
    );
    session.search("harbour.");
    session.press("vV");
    assert_eq!(session.copy().as_deref(), Some("harbour."));
}

#[test]
fn line_keys_agree_on_second_note_beside_later_line() {
    let mut session = session_on_lowered_notes();
    session.search("two");
    session.press("0");
    assert_eq!(session.word_under_cursor().as_deref(), Some("Note"));
    session.press("$");
    assert_eq!(session.word_under_cursor().as_deref(), Some("two"));
    session.press("V");
    assert_eq!(session.copy().as_deref(), Some("Note two"));
}

#[test]
fn braces_stop_at_every_paragraph_beside_lowered_notes() {
    let mut session = session_on_lowered_notes();
    let mut word_after = |keys: &str| {
        session.press(keys);
        session.word_under_cursor().unwrap()
    };
    let starts = ["The", "Second", "Third", "Note", "Note", "Every"];
    for start in starts {
        assert_eq!(word_after("}"), start);
    }
    assert_eq!(word_after("jj{"), "Every");
    for start in starts.iter().rev().skip(1) {
        assert_eq!(word_after("{"), *start);
    }
}
