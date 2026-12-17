use layout::Pixels;

use crate::test_session::{BOOK_WITH_EMPTY_CHAPTERS, TestSession, WINDOW};
use crate::{Event, Key, Percent, WindowSize, boxes};

fn shown_rows_of_the_table_of_contents(session: &TestSession) -> Vec<String> {
    match session.view().shown_box {
        Some(boxes::View::TableOfContents(table_of_contents)) => table_of_contents
            .shown_rows
            .iter()
            .map(|row| {
                let sign_of_the_selection = if row.is_selected { "> " } else { "" };
                format!("{sign_of_the_selection}{}", row.name)
            })
            .collect(),
        Some(
            boxes::View::Position(_)
            | boxes::View::RecentBooks(_)
            | boxes::View::FilePicker(_)
            | boxes::View::Keys(_),
        )
        | None => Vec::new(),
    }
}

#[test]
fn the_table_of_contents_shows_only_the_rows_that_fit_in_the_window() {
    let mut session = TestSession::open_book("nested-contents");
    session.send(Event::Resized(WindowSize {
        width: Pixels(900.0),
        height: Pixels(150.0),
    }));
    session.press("t");
    assert_eq!(
        shown_rows_of_the_table_of_contents(&session),
        ["> Part One: Winter", "The Harbour", "The Crossing"]
    );
    session.press("3j");
    assert_eq!(
        shown_rows_of_the_table_of_contents(&session),
        ["The Harbour", "The Crossing", "> The Tide"]
    );
    session.send(Event::Resized(WindowSize {
        width: Pixels(900.0),
        height: Pixels(50.0),
    }));
    assert_eq!(
        shown_rows_of_the_table_of_contents(&session),
        ["> The Tide"]
    );
}

#[test]
fn position_box_shows_percent_and_lengths_of_pieces_right_after_book_opens() {
    let mut session = TestSession::start_with_no_window("nested-contents");
    session.send(Event::Resized(WINDOW));
    session.press_control('g');
    let Some(boxes::View::Position(position_box)) = session.view().shown_box else {
        panic!("the position box does not show");
    };
    let shares: Vec<f32> = position_box
        .book_strip
        .pieces
        .iter()
        .map(|piece| piece.share_of_the_book)
        .collect();
    assert_eq!(position_box.percent, Percent::ZERO);
    assert!(shares[0] > shares[1] && shares[1] > shares[2]);
}

#[test]
fn a_chosen_entry_of_the_table_of_contents_is_a_jump() {
    let mut session = TestSession::open_book("nested-contents");
    session.press("t2j");
    session.press_key(Key::Enter);
    assert_eq!(session.chapter(), 3);
    session.press_control('o');
    assert_eq!(session.chapter(), 0);
}

#[test]
fn contents_box_closes_when_its_book_turns_out_empty() {
    let mut session = TestSession::start_with_no_window("every-chapter-empty");
    session.press("t");
    assert!(session.view().shown_box.is_some());
    session.send(Event::Resized(WINDOW));
    assert_eq!(session.view().shown_box, None);
    session.press("?");
    assert!(matches!(
        session.view().shown_box,
        Some(boxes::View::Keys(_))
    ));
}

#[test]
fn count_in_box_mode_takes_no_first_zero_and_at_most_five_digits() {
    let mut session = TestSession::open_book("nested-contents");
    session.press("t2j");
    let rows_two_down = shown_rows_of_the_table_of_contents(&session);
    session.press("gg0");
    assert_eq!(session.pending_key_and_count(), None);
    session.press("2j");
    assert_eq!(shown_rows_of_the_table_of_contents(&session), rows_two_down);
    session.press("123456");
    assert_eq!(session.pending_key_and_count().as_deref(), Some("12345"));
}

#[test]
fn error_in_box_shows_typed_keys() {
    let mut session = TestSession::open();
    session.press("b3dd");
    assert_eq!(
        session.command_box(),
        "3dd, error: the open book stays in recent books"
    );
}

#[test]
fn an_entry_of_the_table_of_contents_for_an_empty_chapter_lands_on_the_next_that_shows_something() {
    let mut session = TestSession::open_book(BOOK_WITH_EMPTY_CHAPTERS);
    session.press("G");
    let last_page_of_the_book = session.lines();
    session.press("gg");
    session.press("t");
    assert_eq!(
        shown_rows_of_the_table_of_contents(&session),
        [
            "> The Harbour",
            "The Crossing",
            "A Blank Leaf",
            "The Island",
            "The Back Leaf"
        ]
    );
    session.press("2j");
    session.press_key(Key::Enter);
    assert_eq!(session.first_line(), "The Island");
    session.press("t4j");
    session.press_key(Key::Enter);
    assert_eq!(session.lines(), last_page_of_the_book);
}
