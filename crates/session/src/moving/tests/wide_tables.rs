use layout::Pixels;

use crate::test_session::{
    BOOK_WITH_REPEATED_HEADS, BOOK_WITH_SPANNING_CELLS, BOOK_WITH_WIDE_TABLES, NARROW_WINDOW,
    TestSession, WINDOW,
};
use crate::{Event, HeldKey, Key, WheelDirection, view};

fn open() -> TestSession {
    TestSession::open_book(BOOK_WITH_WIDE_TABLES)
}

fn turn_wheel_sideways(session: &mut TestSession, rightwards: f32) {
    session.send(Event::WheelTurnedSideways {
        rightwards: Pixels(rightwards),
    });
}

fn first_table(session: &TestSession) -> String {
    session.whole_words_beside("Boat")
}

fn second_table(session: &TestSession) -> String {
    session.whole_words_beside("Summerboat")
}

const FIRST_TABLE_AT_ITS_START: &str =
    "Boat Harbourmaster Registration Departure Destination \u{203a}";
const FIRST_TABLE_AT_ITS_END: &str =
    "Departure Destination Passengers Lighthouse Breakwater \u{2039}";
const SECOND_TABLE_AT_ITS_START: &str =
    "Summerboat Harbourmaster Registration Destination Anchorage \u{203a}";
const SECOND_TABLE_AT_ITS_END: &str =
    "Harbourmaster Registration Destination Anchorage Observations \u{2039}";

#[test]
fn l_brings_next_table_column_whole_until_table_ends() {
    let mut session = open();
    assert_eq!(first_table(&session), FIRST_TABLE_AT_ITS_START);
    session.press("l");
    assert_eq!(
        first_table(&session),
        "Harbourmaster Registration Departure Destination Passengers \u{2039} \u{203a}"
    );
    session.press("l");
    assert_eq!(
        first_table(&session),
        "Registration Departure Destination Passengers Lighthouse \u{2039} \u{203a}"
    );
    session.press("l");
    assert_eq!(first_table(&session), FIRST_TABLE_AT_ITS_END);
    session.press("l");
    assert_eq!(first_table(&session), FIRST_TABLE_AT_ITS_END);
}

#[test]
fn h_brings_previous_table_column_whole_until_table_starts() {
    let mut session = open();
    session.press("lll");
    session.press("h");
    assert_eq!(
        first_table(&session),
        "Registration Departure Destination Passengers Lighthouse \u{2039} \u{203a}"
    );
    session.press("h");
    assert_eq!(
        first_table(&session),
        "Harbourmaster Registration Departure Destination Passengers \u{2039} \u{203a}"
    );
    session.press("h");
    assert_eq!(first_table(&session), FIRST_TABLE_AT_ITS_START);
    session.press("h");
    assert_eq!(first_table(&session), FIRST_TABLE_AT_ITS_START);
}

#[test]
fn l_brings_next_table_column_whole_and_cuts_title_over_several() {
    let mut session = TestSession::open_book(BOOK_WITH_SPANNING_CELLS);
    session.press("]]]]");
    let rows = |session: &TestSession| {
        ["left", "Boat", "Heron"].map(|word| session.whole_words_beside(word))
    };
    assert_eq!(
        rows(&session),
        [
            "Boats that left before the storm came in from the Boats \u{203a}",
            "Boat Harbourmaster Registration Destination Lighthouse",
            "Heron KW-0093 Lerwick Neither of",
        ]
    );
    session.press("ll");
    assert_eq!(
        rows(&session),
        [
            "left before the storm came in from the Boats that came \u{2039} \u{203a}",
            "Registration Destination Lighthouse Breakwater",
            "KW-0093 Lerwick Neither of the two",
        ]
    );
}

#[test]
fn count_before_l_and_h_moves_over_that_many_table_columns() {
    let mut counted = open();
    let mut one_by_one = open();
    for (with_count, repeated) in [
        ("2l", "ll"),
        ("3l", "lll"),
        ("2h", "hh"),
        ("99999h", "hhhh"),
    ] {
        counted.press(with_count);
        one_by_one.press(repeated);
        assert_eq!(counted.left_of("Boat"), one_by_one.left_of("Boat"));
    }
    assert_eq!(first_table(&counted), FIRST_TABLE_AT_ITS_START);
}

#[test]
fn view_stays_unchanged_when_no_table_can_move_further() {
    let mut session = open();
    let at_start = session.press_key(Key::Character('h'));
    assert_eq!(at_start.view_change, view::Change::Unchanged);
    session.press("9l");
    let at_end = session.press_key(Key::Character('l'));
    assert_eq!(at_end.view_change, view::Change::Unchanged);
}

#[test]
fn commands_move_table_as_keys_do() {
    let mut session = open();
    session.run("next-table-column");
    session.run("next-table-column");
    session.run("previous-table-column");
    let mut with_keys = open();
    with_keys.press("llh");
    assert_eq!(session.left_of("Boat"), with_keys.left_of("Boat"));
}

#[test]
fn only_tables_move_and_each_stops_at_its_own_end() {
    let mut session = open();
    let text_left = session.left_of("Every");
    session.press("l");
    assert_eq!(second_table(&session), SECOND_TABLE_AT_ITS_END);
    assert_ne!(first_table(&session), FIRST_TABLE_AT_ITS_END);
    session.press("ll");
    assert_eq!(second_table(&session), SECOND_TABLE_AT_ITS_END);
    assert_eq!(first_table(&session), FIRST_TABLE_AT_ITS_END);
    assert_eq!(session.left_of("Every"), text_left);
}

#[test]
fn wheel_with_shift_moves_table_as_far_as_it_turns_until_its_ends() {
    let mut session = open();
    let left_at_start = session.left_of("Boat");
    turn_wheel_sideways(&mut session, 33.0);
    turn_wheel_sideways(&mut session, 7.5);
    assert_eq!(session.left_of("Boat"), left_at_start - Pixels(40.5));
    turn_wheel_sideways(&mut session, -20.5);
    assert_eq!(session.left_of("Boat"), left_at_start - Pixels(20.0));
    turn_wheel_sideways(&mut session, 5000.0);
    assert_eq!(first_table(&session), FIRST_TABLE_AT_ITS_END);
    turn_wheel_sideways(&mut session, -5000.0);
    assert_eq!(first_table(&session), FIRST_TABLE_AT_ITS_START);
}

#[test]
fn wheel_with_shift_does_nothing_over_box_link_labels_mark_list_and_in_visual_mode() {
    for keys_before in ["?", "f", "ma'", "v"] {
        let mut session = open();
        session.press(keys_before);
        let left_before = session.left_of("Boat");
        turn_wheel_sideways(&mut session, 60.0);
        assert_eq!(session.left_of("Boat"), left_before, "{keys_before}");
    }
}

#[test]
fn position_holds_on_next_pages_of_same_table() {
    let mut session = open();
    session.press("]]ll");
    let left_on_first_page = session.left_of("Number");
    assert!(
        session
            .whole_words_beside("Number")
            .starts_with("Highwater")
    );
    session.press("j");
    assert_eq!(session.left_of("21"), left_on_first_page);
    session.press("j");
    assert_eq!(session.left_of("40"), left_on_first_page);
    session.press("2k");
    assert_eq!(session.left_of("Number"), left_on_first_page);
}

#[test]
fn repeated_head_moves_with_rows_under_it() {
    let mut session = TestSession::open_book(BOOK_WITH_REPEATED_HEADS);
    session.press("]]]]j");
    let first_row = session.first_line();
    let first_month = first_row.split(' ').next().unwrap();
    let head_and_row =
        |session: &TestSession| ["Month", first_month].map(|word| session.whole_words_beside(word));
    assert_eq!(
        head_and_row(&session),
        [
            "\u{203a} Month Morningwind Eveningwind Morningwater",
            "April Northerly Southwesterly Thunderstorm Calm",
        ]
    );
    session.press("9l");
    assert_eq!(
        head_and_row(&session),
        [
            "\u{2039} Eveningwind Morningwater Eveningwater Barometer Lookout",
            "Southwesterly Thunderstorm Calm 101555 Seal",
        ]
    );
}

#[test]
fn same_place_of_table_shows_after_change_of_text_size_and_window() {
    let mut session = open();
    session.press("]]jll");
    let shown_before = session.whole_words_beside("21");
    session.press("+");
    let after_growth = session.whole_words_beside("21");
    assert!(shown_before.starts_with(after_growth.split(' ').next().unwrap()));
    session.press("-");
    assert_eq!(session.whole_words_beside("21"), shown_before);
    let left_edge_before = session.left_of("21");
    session.send(Event::Resized(NARROW_WINDOW));
    session.send(Event::Resized(WINDOW));
    assert_eq!(session.left_of("21"), left_edge_before);
}

#[test]
fn table_starts_at_its_beginning_after_user_leaves_it() {
    let mut session = open();
    session.press("3l");
    session.press("]]");
    session.press("ll");
    session.press("[[");
    assert_eq!(first_table(&session), FIRST_TABLE_AT_ITS_START);
    assert_eq!(second_table(&session), SECOND_TABLE_AT_ITS_START);
    session.press("]]");
    assert!(session.whole_words_beside("Number").starts_with("Number"));
}

#[test]
fn table_starts_at_its_beginning_when_book_is_opened_again() {
    let mut session = open();
    session.press("3l");
    assert_eq!(
        first_table(&session.start_again()),
        FIRST_TABLE_AT_ITS_START
    );
}

#[test]
fn match_brings_its_table_column_and_no_more() {
    let mut session = open();
    session.search("lighthouse");
    assert_eq!(
        first_table(&session),
        "Registration Departure Destination Passengers Lighthouse \u{2039} \u{203a}"
    );
    session.search("1,280");
    assert_eq!(first_table(&session), FIRST_TABLE_AT_ITS_END);
    session.search("departure");
    assert_eq!(first_table(&session), FIRST_TABLE_AT_ITS_END);
    session.search("registration");
    assert_eq!(
        first_table(&session),
        "Registration Departure Destination Passengers Lighthouse \u{2039} \u{203a}"
    );
}

#[test]
fn match_on_another_page_brings_its_table_column() {
    let mut session = open();
    session.search("162,220");
    let shown = session.whole_words_beside("60");
    assert!(shown.contains("162,220"));
    assert!(!shown.starts_with("60"));
}

#[test]
fn click_follows_link_where_table_shows_it() {
    let mut session = open();
    session.press("l");
    session.click_on_word("manifest");
    assert_eq!(session.first_line(), "Harbours");
}

#[test]
fn only_links_that_show_get_labels() {
    let mut session = open();
    session.press("f");
    assert_eq!(
        session.link_labels().unwrap(),
        ["a Stromness", "b manifest", "c Anchorage"]
    );
    session.press_key(Key::Escape);
    session.send(Event::Resized(NARROW_WINDOW));
    session.press("f");
    assert_eq!(session.link_labels(), None);
    session.press("lll");
    session.press("f");
    assert_eq!(
        session.link_labels().unwrap(),
        ["a Stromness", "b Anchorage"]
    );
}

#[test]
fn wheel_turns_pages_and_keeps_position_of_table() {
    let mut session = open();
    session.press("]]l");
    let left_before = session.left_of("Number");
    session.turn_wheel(WheelDirection::TowardsUser, HeldKey::None);
    assert_eq!(session.left_of("21"), left_before);
}
