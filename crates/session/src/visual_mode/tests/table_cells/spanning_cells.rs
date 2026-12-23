use super::words_after_each;
use crate::test_session::{BOOK_WITH_SPANNING_CELLS, TestSession};

fn session_on(text: &str) -> TestSession {
    let mut session = TestSession::open_book(BOOK_WITH_SPANNING_CELLS);
    session.search(text);
    session.press("v");
    session
}

#[test]
fn w_and_b_meet_words_in_spanning_cell_once_in_text_order() {
    let mut session = session_on("Night 30");
    assert_eq!(
        words_after_each(&mut session, "wwwwwwwww"),
        [
            "30.", "Calm.", "Boats", "None.", "One", "whale.", "Birds", "Gulls.", "The"
        ]
    );
    assert_eq!(
        words_after_each(&mut session, "bbbbbbb"),
        [
            "Gulls.", "Birds", "whale.", "One", "None.", "Boats", "Calm."
        ]
    );
}

#[test]
fn j_and_k_go_through_spanning_cells_in_one_table_column() {
    let mut session = session_on("North");
    assert_eq!(
        words_after_each(&mut session, "jkk"),
        ["South", "North", "Pier"]
    );
    let mut session = session_on("Birds");
    assert_eq!(
        words_after_each(&mut session, "jkk"),
        ["thing.", "Birds", "Boats"]
    );
}

#[test]
fn k_goes_from_each_table_column_to_title_over_them() {
    for title_below in ["dawn", "dusk"] {
        let mut session = session_on(title_below);
        assert_eq!(words_after_each(&mut session, "k"), ["Wind"]);
    }
}

#[test]
fn copy_holds_text_in_spanning_cell_once_in_text_order() {
    let mut session = session_on("Pier");
    session.press("v");
    session.search("Every bird");
    assert_eq!(
        session.copy().as_deref(),
        Some(
            "Pier\nWind\nBoats\nAt dawn\nAt dusk\nNorth\nup\nright\nTwelve\nCalm for a whole week\n\
             Seven\nSouth\nright\nup\nGull\nAuk\nTern\nOne\nTwo\nThree\nE"
        )
    );
}
