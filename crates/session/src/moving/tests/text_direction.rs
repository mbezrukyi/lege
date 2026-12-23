use layout::Pixels;

use crate::Event;
use crate::test_session::{BOOK_WITH_TEXT_DIRECTION, TestSession};

const TABLE_AT_ITS_START: &str = "Boat Harbourmaster Registration Departure Destination \u{2039}";
const TABLE_ONE_COLUMN_FROM_ITS_START: &str =
    "Harbourmaster Registration Departure Destination Passengers \u{2039} \u{203a}";
const TABLE_AT_ITS_END: &str = "Departure Destination Passengers Lighthouse Breakwater \u{203a}";

fn session_at_wide_table() -> TestSession {
    let mut session = TestSession::open_book(BOOK_WITH_TEXT_DIRECTION);
    session.press("4]]");
    session
}

fn table(session: &TestSession) -> String {
    session.whole_words_beside("Boat")
}

#[test]
fn h_brings_hidden_part_at_left_and_l_goes_back() {
    let mut session = session_at_wide_table();
    assert_eq!(table(&session), TABLE_AT_ITS_START);
    session.press("l");
    assert_eq!(table(&session), TABLE_AT_ITS_START);
    session.press("h");
    assert_eq!(table(&session), TABLE_ONE_COLUMN_FROM_ITS_START);
    session.press("9h");
    assert_eq!(table(&session), TABLE_AT_ITS_END);
    session.press("h");
    assert_eq!(table(&session), TABLE_AT_ITS_END);
    session.press("9l");
    assert_eq!(table(&session), TABLE_AT_ITS_START);
}

#[test]
fn wheel_with_shift_moves_table_from_right_to_left_to_its_left() {
    let mut session = session_at_wide_table();
    let left_at_start = session.left_of("Boat");
    let mut turn = |rightwards: f32| {
        session.send(Event::WheelTurnedSideways {
            rightwards: Pixels(rightwards),
        });
        session.left_of("Boat")
    };
    assert_eq!(turn(20.0), left_at_start);
    assert_eq!(turn(-20.0), left_at_start + Pixels(20.0));
    turn(-5000.0);
    assert_eq!(table(&session), TABLE_AT_ITS_END);
}
