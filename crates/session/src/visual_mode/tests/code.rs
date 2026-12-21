use crate::Key;
use crate::test_session::TestSession;

const BOOK_WITH_CODE: &str = "code-tables-pictures";
const CODE_START: &str = "fn evening";
const FIRST_WORD: &str = "fn ";
const INDENTED_LINE: &str = "    lamp.trim_the_wick();";
const LAST_LETTER: usize = INDENTED_LINE.len() - 1;

fn session_after_search_for(text: &str) -> TestSession {
    let mut session = TestSession::open_book(BOOK_WITH_CODE);
    session.search(text);
    session
}

#[test]
fn w_and_e_select_code_word_by_word() {
    let mut session = session_after_search_for(CODE_START);
    session.press("vwve");
    assert_eq!(session.selected_on_page().as_deref(), Some("evening(lamp:"));
    session.press("w");
    assert_eq!(session.copy().as_deref(), Some("evening(lamp: &"));
}

#[test]
fn capital_v_copies_line_of_code_with_its_indentation() {
    let mut session = session_after_search_for("trim");
    session.press("vV");
    assert_eq!(session.copy().as_deref(), Some(INDENTED_LINE));
}

#[test]
fn double_click_selects_word_of_code_and_nothing_on_space() {
    let mut session = session_after_search_for(CODE_START);
    session.double_click_on_word(INDENTED_LINE);
    assert_eq!(
        session.selected_on_page().as_deref(),
        Some(INDENTED_LINE.trim_start())
    );
    session.press_key(Key::Escape);
    session.double_click_at(session.point_on_character(INDENTED_LINE, 0));
    assert_eq!(session.selected_on_page(), None);
}

#[test]
fn drag_from_indentation_holds_its_spaces() {
    let mut session = session_after_search_for(CODE_START);
    session.drag(
        session.point_on_character(INDENTED_LINE, 0),
        session.point_on_character(INDENTED_LINE, LAST_LETTER),
    );
    assert_eq!(session.copy().as_deref(), Some(INDENTED_LINE));
}

#[test]
fn drag_to_space_in_code_puts_cursor_on_nearest_letter() {
    let mut session = session_after_search_for(CODE_START);
    session.drag(
        session.point_on_character(FIRST_WORD, 0),
        session.point_on_character(FIRST_WORD, FIRST_WORD.len() - 1),
    );
    assert_eq!(session.copy().as_deref(), Some(FIRST_WORD.trim_end()));
    session.drag(
        session.point_on_character(INDENTED_LINE, LAST_LETTER),
        session.point_on_character(INDENTED_LINE, 0),
    );
    assert_eq!(session.copy().as_deref(), Some(INDENTED_LINE.trim_start()));
}
