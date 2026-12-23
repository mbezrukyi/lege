use crate::test_session::TestSession;

const BOOK_WITH_TABLE_CELLS: &str = "table-cells";
const FIRST_LINE_IN_LOG: &str = "Day";
const WORDS_BEFORE_ANY_CELL_WORD: usize = 50;

fn session_on(word_in_log: &str) -> TestSession {
    let mut session = TestSession::open_book(BOOK_WITH_TABLE_CELLS);
    session.turn_to_page_starting_with(FIRST_LINE_IN_LOG);
    session.press("v");
    for _ in 0..WORDS_BEFORE_ANY_CELL_WORD {
        if session.word_under_cursor().as_deref() == Some(word_in_log) {
            return session;
        }
        session.press("w");
    }
    panic!("no cell holds {word_in_log}");
}

fn words_after_each(session: &mut TestSession, keys: &str) -> Vec<String> {
    keys.chars()
        .map(|key| {
            session.press(&key.to_string());
            session.word_under_cursor().unwrap()
        })
        .collect()
}

#[test]
fn j_and_k_go_down_and_up_one_table_column() {
    let mut session = session_on("Wind");
    assert_eq!(
        words_after_each(&mut session, "jjjj"),
        ["Calm", "From", "north", "None"]
    );
    assert_eq!(
        words_after_each(&mut session, "kkkk"),
        ["north", "From", "Calm", "Wind"]
    );
}

#[test]
fn j_and_k_leave_cell_shorter_than_its_row_for_cell_below_and_above() {
    let mut session = session_on("Monday");
    assert_eq!(
        words_after_each(&mut session, "jjkk"),
        ["Tuesday", "Friday", "Tuesday", "Monday"]
    );
}

#[test]
fn line_keys_stay_in_cell_line() {
    let mut session = session_on("walked");
    assert_eq!(words_after_each(&mut session, "$0"), ["if", "The"]);
    session.press("V");
    assert_eq!(
        session.copy().as_deref(),
        Some("The gulls walked along the harbour wall as if")
    );
}

#[test]
fn capital_v_then_j_takes_rest_of_row_too() {
    let mut session = session_on("Tuesday");
    session.press("Vj");
    assert_eq!(
        session.copy().as_deref(),
        Some("Tuesday\nRain.\nFrom the north\nFriday")
    );
}

#[test]
fn w_and_b_go_through_cells_in_text_order() {
    let mut session = session_on("wall.");
    assert_eq!(
        words_after_each(&mut session, "wwwbbb"),
        ["Calm", "Tuesday", "Rain.", "Tuesday", "Calm", "wall."]
    );
}

#[test]
fn copy_over_several_cells_gives_each_its_own_line() {
    let mut session = session_on("Tuesday");
    session.press("v2we");
    assert_eq!(session.copy().as_deref(), Some("Tuesday\nRain.\nFrom"));
}

#[test]
fn double_click_on_word_before_line_break_selects_it_alone() {
    let mut session = TestSession::open_book(BOOK_WITH_TABLE_CELLS);
    session.double_click_on_word("Above");
    assert_eq!(session.selected_on_page().as_deref(), Some("Above"));
}

mod repeated_heads;
mod spanning_cells;
