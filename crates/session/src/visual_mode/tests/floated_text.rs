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
