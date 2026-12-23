use crate::test_session::TestSession;

const BOOK_WITH_PICTURES_THAT_CANNOT_BE_SHOWN: &str = "pictures-that-cannot-be-shown";
const FRAME: &str = "frame";

fn session_on_first_paragraph() -> TestSession {
    let mut session = TestSession::open_book(BOOK_WITH_PICTURES_THAT_CANNOT_BE_SHOWN);
    session.press("v}");
    assert_eq!(session.word_under_cursor().as_deref(), Some("A"));
    session
}

#[test]
fn cursor_stands_on_frame_and_on_rectangle_as_on_letter() {
    let mut session = session_on_first_paragraph();
    session.press("2w");
    assert_eq!(session.picture_under_cursor().as_deref(), Some(FRAME));
    session.press("4w");
    assert_eq!(session.character_under_cursor().as_deref(), Some("a"));
    session.press("l");
    assert_eq!(session.picture_under_cursor().as_deref(), Some(FRAME));
    session.press("l");
    assert_eq!(session.character_under_cursor().as_deref(), Some("b"));
}

#[test]
fn copy_holds_nothing_for_frame_or_rectangle() {
    let mut session = session_on_first_paragraph();
    session.press("v3we");
    assert_eq!(session.copy().as_deref(), Some("A frame  and"));
    let mut session = session_on_first_paragraph();
    session.press("6wve");
    assert_eq!(session.copy().as_deref(), Some("ab"));
}

#[test]
fn search_finds_grey_words_as_ordinary_words() {
    let mut session = TestSession::open_book(BOOK_WITH_PICTURES_THAT_CANNOT_BE_SHOWN);
    session.search("axorb");
    assert_eq!(session.command_box(), "/axorb, match 1 of 1");
    session.search("chart of the whole");
    assert_eq!(session.command_box(), "/chart of the whole, match 1 of 1");
}

#[test]
fn no_match_runs_across_frame_or_rectangle_and_one_runs_across_what_shows_nothing() {
    let mut session = TestSession::open_book(BOOK_WITH_PICTURES_THAT_CANNOT_BE_SHOWN);
    for found in ["Closed ab", "Gap ab", "Tall ab"] {
        session.search(found);
        assert_eq!(session.command_box(), format!("/{found}, match 1 of 1"));
    }
    for not_found in ["Framed ab", "Spaced ab", "Marked ab"] {
        session.search(not_found);
        assert_eq!(
            session.command_box(),
            format!("/{not_found}, error: not found")
        );
    }
}
