use layout::Pixels;

use crate::position_box::Inside;
use crate::test_session::{MORE_TURNS_THAN_ANY_TEST_BOOK_HAS_PAGES, TestSession};
use crate::{Event, HeldKey, Key, Percent, WheelDirection, WindowSize, boxes, mark_list};

const BOOK: &str = "nested-contents";
const EVERY_LETTER: &str = "abcdefghijklmnopqrstuvwxyz";
const WINDOW_WITH_THREE_ROWS: WindowSize = WindowSize {
    width: Pixels(900.0),
    height: Pixels(150.0),
};
const WINDOW_WITH_FIVE_ROWS: WindowSize = WindowSize {
    width: Pixels(900.0),
    height: Pixels(240.0),
};
const WINDOW_WITH_FORTY_TWO_ROWS: WindowSize = WindowSize {
    width: Pixels(900.0),
    height: Pixels(2000.0),
};
const NEXT_CHAPTER: &str = "]]";

struct ShownMarks {
    letters: String,
    hides_rows_above: bool,
    hides_rows_below: bool,
}

fn shown_place(session: &TestSession) -> (String, Percent) {
    let Some(boxes::View::Position(position_box)) = session.view().shown_box else {
        panic!("the position box does not show");
    };
    let Inside::Place {
        percent,
        chapter_name,
    } = position_box.inside
    else {
        panic!("the position box lists marks");
    };
    (chapter_name, percent)
}

fn mark_list_of(session: &TestSession) -> Option<mark_list::View> {
    let Some(boxes::View::Position(position_box)) = session.view().shown_box else {
        panic!("the position box does not show");
    };
    match position_box.inside {
        Inside::Marks(mark_list) => Some(mark_list),
        Inside::Place { .. } => None,
    }
}

fn shown_marks(session: &TestSession) -> ShownMarks {
    let mark_list = mark_list_of(session).expect("the position box lists no marks");
    ShownMarks {
        letters: mark_list.shown_rows.iter().map(|row| row.letter).collect(),
        hides_rows_above: mark_list.hides_rows_above,
        hides_rows_below: mark_list.hides_rows_below,
    }
}

fn shown_letters(session: &TestSession) -> String {
    shown_marks(session).letters
}

fn set_marks_on_every_chapter(session: &mut TestSession, letters: &str) {
    session.press("gg");
    for (index, letter) in letters.chars().enumerate() {
        if index > 0 {
            session.press(NEXT_CHAPTER);
        }
        session.press(&format!("m{letter}"));
    }
}

fn set_every_mark_here(session: &mut TestSession) {
    for letter in EVERY_LETTER.chars() {
        session.press(&format!("m{letter}"));
    }
}

#[test]
fn list_holds_marks_in_order_of_book_with_chapter_and_percent() {
    let mut session = TestSession::open_book(BOOK);
    session.press(&NEXT_CHAPTER.repeat(2));
    session.press("mz");
    session.press(&NEXT_CHAPTER.repeat(3));
    session.press("ma");
    session.press("gg");
    session.press("mq");
    session.press("'");
    let rows: Vec<String> = mark_list_of(&session)
        .expect("the position box lists no marks")
        .shown_rows
        .iter()
        .map(|row| format!("{} {}, {}", row.letter, row.chapter_name, row.percent))
        .collect();
    assert_eq!(
        rows,
        [
            "q A Year at the Harbour, 0%",
            "z The Harbour, 8%",
            "a The Island, 80%"
        ]
    );
}

#[test]
fn row_of_mark_shows_chapter_and_percent_that_ctrl_g_shows_on_its_page() {
    for book in [BOOK, "entries-inside-chapters"] {
        let mut session = TestSession::open_book(book);
        for _ in 0..MORE_TURNS_THAN_ANY_TEST_BOOK_HAS_PAGES {
            session.press_control('g');
            let shown_by_ctrl_g = shown_place(&session);
            session.press("ma'");
            let row = mark_list_of(&session)
                .expect("the position box lists no marks")
                .shown_rows
                .remove(0);
            assert_eq!(
                (row.chapter_name, row.percent),
                shown_by_ctrl_g,
                "{book} on the page that starts with {}",
                session.first_line()
            );
            session.press_key(Key::Escape);
            session.press("j");
        }
    }
}

#[test]
fn marks_at_one_place_stand_in_order_of_their_letters() {
    let mut session = TestSession::open_book(BOOK);
    session.press("mcmamb");
    session.press("'");
    assert_eq!(shown_letters(&session), "abc");
}

#[test]
fn list_opens_at_marks_near_place_of_user() {
    let mut session = TestSession::open_book(BOOK);
    session.send(Event::Resized(WINDOW_WITH_THREE_ROWS));
    set_marks_on_every_chapter(&mut session, "abcdefg");
    let mut opened_on = Vec::new();
    for chapters_from_start in [0, 2, 6] {
        session.press("gg");
        session.press(&NEXT_CHAPTER.repeat(chapters_from_start));
        session.press("'");
        let shown = shown_marks(&session);
        opened_on.push((
            shown.letters,
            shown.hides_rows_above,
            shown.hides_rows_below,
        ));
        session.press_key(Key::Escape);
    }
    let shown = |letters: &str, hides_rows_above, hides_rows_below| {
        (letters.to_string(), hides_rows_above, hides_rows_below)
    };
    assert_eq!(
        opened_on,
        [
            shown("abc", false, true),
            shown("bcd", true, true),
            shown("efg", true, false),
        ]
    );
}

#[test]
fn list_shows_sixteen_rows_at_most() {
    let mut session = TestSession::open_book(BOOK);
    session.send(Event::Resized(WINDOW_WITH_FORTY_TWO_ROWS));
    set_every_mark_here(&mut session);
    session.press("'");
    let shown = shown_marks(&session);
    assert_eq!(shown.letters, "abcdefghijklmnop");
    assert!(!shown.hides_rows_above);
    assert!(shown.hides_rows_below);
}

#[test]
fn ctrl_d_ctrl_u_and_wheel_scroll_list_and_leave_mark_awaited() {
    let mut session = TestSession::open_book(BOOK);
    session.send(Event::Resized(WINDOW_WITH_FIVE_ROWS));
    set_every_mark_here(&mut session);
    let first_line = session.first_line();
    session.press("'");
    let mut shown_after_each = vec![shown_letters(&session)];
    session.press_control('d');
    shown_after_each.push(shown_letters(&session));
    session.press_control('d');
    shown_after_each.push(shown_letters(&session));
    session.press_control('u');
    shown_after_each.push(shown_letters(&session));
    session.turn_wheel(WheelDirection::TowardsUser, HeldKey::None);
    shown_after_each.push(shown_letters(&session));
    session.turn_wheel(WheelDirection::AwayFromUser, HeldKey::None);
    shown_after_each.push(shown_letters(&session));
    assert_eq!(
        shown_after_each,
        ["abcde", "cdefg", "efghi", "cdefg", "defgh", "cdefg"]
    );
    assert_eq!(session.pending_key_and_count().as_deref(), Some("'"));
    assert_eq!(session.first_line(), first_line);
}

#[test]
fn scrolling_stops_at_ends_of_list() {
    let mut session = TestSession::open_book(BOOK);
    session.send(Event::Resized(WINDOW_WITH_FIVE_ROWS));
    set_every_mark_here(&mut session);
    session.press("'");
    session.press_control('u');
    assert_eq!(shown_letters(&session), "abcde");
    for _ in 0..20 {
        session.press_control('d');
    }
    let shown = shown_marks(&session);
    assert_eq!(shown.letters, "vwxyz");
    assert!(shown.hides_rows_above);
    assert!(!shown.hides_rows_below);
}

#[test]
fn list_opens_again_at_marks_near_user_after_it_closes() {
    let mut session = TestSession::open_book(BOOK);
    session.send(Event::Resized(WINDOW_WITH_FIVE_ROWS));
    set_every_mark_here(&mut session);
    session.press("'");
    session.press_control('d');
    session.press_key(Key::Escape);
    session.press("'");
    assert_eq!(shown_letters(&session), "abcde");
}

#[test]
fn j_and_k_jump_to_their_marks_also_when_their_rows_are_out_of_view() {
    let mut session = TestSession::open_book(BOOK);
    session.send(Event::Resized(WINDOW_WITH_THREE_ROWS));
    set_marks_on_every_chapter(&mut session, "abcdekj");
    session.press("gg'");
    assert_eq!(shown_letters(&session), "abc");
    session.press("j");
    assert_eq!(session.chapter(), 6);
    session.press("gg'");
    session.press_control('d');
    session.press("k");
    assert_eq!(session.chapter(), 5);
}

#[test]
fn position_box_with_no_mark_shows_place_after_quote() {
    let mut session = TestSession::open_book(BOOK);
    session.press("'");
    assert!(mark_list_of(&session).is_none());
    session.turn_wheel(WheelDirection::TowardsUser, HeldKey::None);
    assert!(mark_list_of(&session).is_none());
}
