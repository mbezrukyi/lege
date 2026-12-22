use crate::test_session::{BOOK_WITH_FLOATED_PICTURES, TestSession};

const DRAWN_FIRST_LETTER: &str = "w.png";

fn session_on_drawn_first_letter() -> TestSession {
    let mut session = TestSession::open_book(BOOK_WITH_FLOATED_PICTURES);
    session.press("v");
    assert_eq!(
        session.picture_under_cursor().as_deref(),
        Some(DRAWN_FIRST_LETTER)
    );
    session
}

#[test]
fn drawn_first_letter_is_one_word_with_letters_after_it() {
    let mut session = session_on_drawn_first_letter();
    session.press("e");
    assert_eq!(session.word_under_cursor().as_deref(), Some("hen"));
    assert_eq!(session.character_under_cursor().as_deref(), Some("n"));
    session.press("b");
    assert_eq!(
        session.picture_under_cursor().as_deref(),
        Some(DRAWN_FIRST_LETTER)
    );
    session.press("w");
    assert_eq!(session.word_under_cursor().as_deref(), Some("I"));
}

#[test]
fn copy_holds_drawn_first_letter_with_no_break_before_its_word() {
    let mut session = session_on_drawn_first_letter();
    session.press("v4e");
    assert_eq!(session.copy().as_deref(), Some("When I showed up,"));
}

#[test]
fn copied_line_holds_description_where_floated_picture_stands() {
    let mut session = TestSession::open_book(BOOK_WITH_FLOATED_PICTURES);
    session.press("v}V");
    assert_eq!(
        session.copy().as_deref(),
        Some("He came A gullback at noon.")
    );
}

#[test]
fn copy_holds_floated_photo_and_its_caption_on_their_own_lines() {
    let mut session = TestSession::open_book(BOOK_WITH_FLOATED_PICTURES);
    session.press("]]vv}}e");
    assert_eq!(
        session.copy().as_deref(),
        Some("The keeper\nThe keeper in his boat\nEvery")
    );
}

#[test]
fn search_finds_letters_after_drawn_first_letter_and_never_letter_itself() {
    let mut session = TestSession::open_book(BOOK_WITH_FLOATED_PICTURES);
    session.search("hen I showed up");
    assert_eq!(session.command_box(), "/hen I showed up, match 1 of 1");
    session.search("When I showed up");
    assert_eq!(session.command_box(), "/When I showed up, error: not found");
}
