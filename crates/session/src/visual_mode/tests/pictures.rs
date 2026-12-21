use crate::test_session::TestSession;

const BOOK_WITH_PICTURES_IN_TEXT: &str = "pictures-in-text";
const SIGN: &str = "sign.png";
const TERRA: &str = "terra.png";
const HARBOUR: &str = "harbour.png";

fn session_on_formula() -> TestSession {
    let mut session = TestSession::open_book(BOOK_WITH_PICTURES_IN_TEXT);
    session.press("v}w");
    assert_eq!(session.character_under_cursor().as_deref(), Some("a"));
    session
}

#[test]
fn cursor_stands_on_picture_in_line_as_on_letter() {
    let mut session = session_on_formula();
    assert_eq!(session.picture_under_cursor(), None);
    session.press("l");
    assert_eq!(session.picture_under_cursor().as_deref(), Some(SIGN));
    session.press("l");
    assert_eq!(session.character_under_cursor().as_deref(), Some("b"));
    session.press("2h");
    assert_eq!(session.character_under_cursor().as_deref(), Some("a"));
}

#[test]
fn picture_that_touches_letters_belongs_to_their_word() {
    let mut session = session_on_formula();
    session.press("e");
    assert_eq!(session.character_under_cursor().as_deref(), Some("b"));
    session.press("b");
    assert_eq!(session.character_under_cursor().as_deref(), Some("a"));
    session.press("w");
    assert_eq!(session.word_under_cursor().as_deref(), Some("holds"));
    session.press("b");
    assert_eq!(session.character_under_cursor().as_deref(), Some("a"));
}

#[test]
fn picture_can_be_selected_alone() {
    let mut session = TestSession::open_book(BOOK_WITH_PICTURES_IN_TEXT);
    session.press("v}}4w");
    assert_eq!(session.picture_under_cursor().as_deref(), Some(TERRA));
    session.press("v");
    assert_eq!(session.copy().as_deref(), Some("terra over terror"));
}

#[test]
fn copy_holds_nothing_for_picture_with_no_description() {
    let mut session = session_on_formula();
    session.press("ve");
    assert_eq!(session.copy().as_deref(), Some("ab"));
}

#[test]
fn copy_holds_description_of_picture_where_it_stands() {
    let mut session = TestSession::open_book(BOOK_WITH_PICTURES_IN_TEXT);
    session.press("v}}v$");
    assert_eq!(
        session.copy().as_deref(),
        Some("A coast maintained through terra over terror, a reality of its own.")
    );
}

#[test]
fn cursor_stops_on_picture_alone_on_its_line() {
    let mut session = TestSession::open_book(BOOK_WITH_PICTURES_IN_TEXT);
    session.press("v}}}");
    assert_eq!(session.picture_under_cursor().as_deref(), Some(HARBOUR));
    assert_eq!(session.word_under_cursor(), None);
    session.press("j");
    assert_eq!(session.picture_under_cursor().as_deref(), Some(HARBOUR));
    session.press("}");
    assert_eq!(session.word_under_cursor().as_deref(), Some("The"));
    session.press("k");
    assert_eq!(session.picture_under_cursor().as_deref(), Some(HARBOUR));
}

#[test]
fn picture_alone_gives_line_of_its_own_and_none_with_no_description() {
    let mut session = TestSession::open_book(BOOK_WITH_PICTURES_IN_TEXT);
    session.press("v}}v}}}$");
    assert_eq!(
        session.copy().as_deref(),
        Some(
            "A coast maintained through terra over terror, a reality of its own.\n\
             The harbour at dawn\n\
             The keeper went home."
        )
    );
}

#[test]
fn search_never_finds_picture_and_no_match_runs_across_one() {
    let mut session = TestSession::open_book(BOOK_WITH_PICTURES_IN_TEXT);
    session.search("ab");
    assert_eq!(session.command_box(), "/ab, error: not found");
    session.search("terror");
    assert_eq!(session.command_box(), "/terror, error: not found");
    session.search("harbour");
    assert_eq!(session.command_box(), "/harbour, error: not found");
}
