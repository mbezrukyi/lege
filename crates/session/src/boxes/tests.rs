use content::{Name, TextDirection};
use layout::Pixels;

use crate::position_box::Inside;
use crate::test_session::{
    BOOK_WITH_EMPTY_CHAPTERS, BOOK_WITH_NAMES_FROM_RIGHT_TO_LEFT, TestSession, WINDOW,
};
use crate::{Event, InterfaceScale, Key, Percent, WindowSize, boxes, contents_box};

const EXCERPT: &str = "excerpt-contents";

fn shown_contents_rows(session: &TestSession) -> Vec<String> {
    match session.view().shown_box {
        Some(boxes::View::TableOfContents(table_of_contents)) => table_of_contents
            .shown_rows
            .iter()
            .map(|row| {
                let selection_sign = if row.is_selected { "> " } else { "" };
                let grey_sign = if row.leads_to_chapter { "" } else { ", grey" };
                format!("{selection_sign}{}{grey_sign}", row.name.text)
            })
            .collect(),
        Some(
            boxes::View::Position(_)
            | boxes::View::RecentBooks(_)
            | boxes::View::FilePicker(_)
            | boxes::View::Keys(_)
            | boxes::View::Settings(_),
        )
        | None => Vec::new(),
    }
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
    (chapter_name.text, percent)
}

fn shown_names(session: &TestSession) -> Vec<Name> {
    match session.view().shown_box {
        Some(boxes::View::TableOfContents(table_of_contents)) => table_of_contents
            .shown_rows
            .into_iter()
            .map(|row| row.name)
            .collect(),
        Some(boxes::View::Position(position_box)) => match position_box.inside {
            Inside::Place { chapter_name, .. } => vec![chapter_name],
            Inside::Marks(mark_list) => mark_list
                .shown_rows
                .into_iter()
                .map(|row| row.chapter_name)
                .collect(),
        },
        Some(boxes::View::RecentBooks(recent_books)) => recent_books
            .shown_rows
            .into_iter()
            .map(|row| row.name)
            .collect(),
        Some(boxes::View::FilePicker(_) | boxes::View::Keys(_) | boxes::View::Settings(_))
        | None => Vec::new(),
    }
}

#[test]
fn name_keeps_text_direction_that_its_book_sets_in_every_box() {
    let from_right_to_left = |text: &str| Name {
        text: text.to_string(),
        text_direction: TextDirection::RightToLeft,
    };
    let mut session = TestSession::open_book(BOOK_WITH_NAMES_FROM_RIGHT_TO_LEFT);
    session.press("t");
    let names = shown_names(&session);
    assert_eq!(names[2], from_right_to_left("Seal Rock."));
    assert_eq!(
        names[3],
        Name {
            text: "The Crossing, נמל.".to_string(),
            text_direction: TextDirection::LeftToRight,
        }
    );
    session.press_key(Key::Escape);
    session.press_control('g');
    assert_eq!(shown_names(&session), [from_right_to_left("Seal Rock.")]);
    session.press("ma'");
    assert_eq!(shown_names(&session), [from_right_to_left("Seal Rock.")]);
    session.press_key(Key::Escape);
    session.press("q");
    let mut started_again = session.start_again();
    started_again.press("b");
    assert_eq!(
        shown_names(&started_again),
        [from_right_to_left("Harbour, נמל.")]
    );
}

#[test]
fn table_of_contents_shows_only_rows_that_fit_in_window() {
    let mut session = TestSession::open_book("nested-contents");
    session.send(Event::Resized(WindowSize {
        width: Pixels(900.0),
        height: Pixels(150.0),
    }));
    session.press("t");
    assert_eq!(
        shown_contents_rows(&session),
        ["> Part One: Winter", "The Harbour", "The Crossing"]
    );
    session.press("3j");
    assert_eq!(
        shown_contents_rows(&session),
        ["The Harbour", "The Crossing", "> The Tide"]
    );
    session.send(Event::Resized(WindowSize {
        width: Pixels(900.0),
        height: Pixels(50.0),
    }));
    assert_eq!(shown_contents_rows(&session), ["> The Tide"]);
}

#[test]
fn position_box_shows_percent_and_piece_lengths_right_after_book_opens() {
    let mut session = TestSession::start_with_no_window("nested-contents");
    session.send(Event::Resized(WINDOW));
    session.press_control('g');
    let Some(boxes::View::Position(position_box)) = session.view().shown_box else {
        panic!("the position box does not show");
    };
    let shares: Vec<f32> = position_box
        .book_edge
        .pieces
        .iter()
        .map(|piece| piece.book_share)
        .collect();
    assert_eq!(shown_place(&session).1, Percent::ZERO);
    assert_eq!(shares.len(), 7);
    assert!(shares.iter().all(|share| *share > 0.0));
}

#[test]
fn chosen_contents_entry_is_jump() {
    let mut session = TestSession::open_book("nested-contents");
    session.press("t2j");
    session.press_key(Key::Enter);
    assert_eq!(session.chapter(), 3);
    session.press_control('o');
    assert_eq!(session.chapter(), 0);
}

#[test]
fn contents_entry_for_chapter_middle_lands_on_page_with_its_anchor() {
    let mut session = TestSession::open_book("links");
    session.press("t2j");
    assert_eq!(
        shown_contents_rows(&session),
        [
            "The Index",
            "The Coast",
            "> The Lighthouse",
            "The Torn Note",
            "The Gazetteer"
        ]
    );
    session.press_key(Key::Enter);
    assert_eq!(session.chapter(), 1);
    assert!(session.lines().contains(&"The Lighthouse".to_string()));
    session.press_control('o');
    assert_eq!(session.chapter(), 0);
}

#[test]
fn table_of_contents_and_position_box_follow_last_entry_that_starts_by_page_end() {
    let mut session = TestSession::open_book("entries-inside-chapters");
    let mut followed_entries = Vec::new();
    for _ in 0..4 {
        session.press("t");
        let selected_row = shown_contents_rows(&session)
            .into_iter()
            .find_map(|row| Some(row.strip_prefix("> ")?.to_string()));
        session.press_key(Key::Escape);
        session.press_control('g');
        followed_entries.push((
            session.first_line(),
            selected_row.unwrap(),
            shown_place(&session).0,
        ));
        session.press("j");
    }
    let followed = |first_line: &str, entry: &str| {
        (first_line.to_string(), entry.to_string(), entry.to_string())
    };
    assert_eq!(
        followed_entries,
        [
            followed("The Harbour", "The Harbour"),
            followed("The Quay", "The Quay"),
            followed("The Crossing", "The Quay"),
            followed("The Tide", "The Tide"),
        ]
    );
}

#[test]
fn table_of_contents_opens_on_entry_user_jumped_to() {
    let mut session = TestSession::open_book("links");
    session.press("t2j");
    session.press_key(Key::Enter);
    session.press("t");
    assert!(shown_contents_rows(&session).contains(&"> The Lighthouse".to_string()));
}

#[test]
fn contents_entry_whose_anchor_is_missing_lands_on_chapter_start() {
    let mut session = TestSession::open_book("links");
    session.press("t3j");
    session.press_key(Key::Enter);
    assert_eq!(session.first_line(), "The Coast");
    assert_eq!(session.command_box(), "closed");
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
    let rows_two_down = shown_contents_rows(&session);
    session.press("gg0");
    assert_eq!(session.pending_key_and_count(), None);
    session.press("2j");
    assert_eq!(shown_contents_rows(&session), rows_two_down);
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
fn contents_entry_for_empty_chapter_lands_on_next_chapter_that_shows_something() {
    let mut session = TestSession::open_book(BOOK_WITH_EMPTY_CHAPTERS);
    session.press("G");
    let last_page_lines = session.lines();
    session.press("gg");
    session.press("t");
    assert_eq!(
        shown_contents_rows(&session),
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
    assert_eq!(session.lines(), last_page_lines);
}

fn shown_contents_box(session: &TestSession) -> contents_box::View {
    match session.view().shown_box {
        Some(boxes::View::TableOfContents(table_of_contents)) => table_of_contents,
        shown_box => panic!("the table of contents does not show, but {shown_box:?}"),
    }
}

#[test]
fn entry_that_leads_to_no_chapter_is_grey_and_heading_with_chapter_below_is_not() {
    let mut session = TestSession::open_book(EXCERPT);
    session.press("t");
    assert_eq!(
        shown_contents_rows(&session),
        [
            "> Title Page",
            "Part One: Winter",
            "Foreword, grey",
            "The Harbour",
            "The Tide",
            "The Island, grey",
            "Part Two: Summer, grey",
            "The Lighthouse, grey",
            "The Gazetteer, grey",
            "Order the Whole Book, grey",
        ]
    );
}

#[test]
fn enter_on_grey_entry_shows_error_and_keeps_box_open_and_place() {
    for keys_to_grey_entry in ["2j", "6j", "G"] {
        let mut session = TestSession::open_book(EXCERPT);
        session.press("j");
        let shown_lines = session.lines();
        session.press("t");
        session.press(keys_to_grey_entry);
        let rows = shown_contents_rows(&session);
        session.press_key(Key::Enter);
        assert_eq!(
            session.command_box(),
            "error: the chapter is not in the book",
            "after {keys_to_grey_entry}"
        );
        assert_eq!(shown_contents_rows(&session), rows);
        assert_eq!(session.lines(), shown_lines);
    }
}

#[test]
fn enter_on_heading_with_chapters_below_opens_first_chapter() {
    let mut session = TestSession::open_book(EXCERPT);
    session.press("tj");
    session.press_key(Key::Enter);
    assert_eq!(session.chapter(), 1);
    assert_eq!(session.first_line(), "The Harbour");
}

#[test]
fn grey_entry_has_no_book_edge_piece_and_selects_none() {
    let mut session = TestSession::open_book(EXCERPT);
    session.press("t");
    let piece_count = shown_contents_box(&session).book_edge.pieces.len();
    let mut selected_pieces = Vec::new();
    for _ in 0..10 {
        let book_edge = shown_contents_box(&session).book_edge;
        let selected: Vec<usize> = book_edge
            .pieces
            .iter()
            .enumerate()
            .filter(|(_, piece)| piece.is_selected)
            .map(|(index, _)| index)
            .collect();
        selected_pieces.push(selected);
        session.press("j");
    }
    assert_eq!(piece_count, 3);
    assert_eq!(
        selected_pieces,
        [
            vec![0],
            vec![1, 2],
            vec![],
            vec![1],
            vec![2],
            vec![],
            vec![],
            vec![],
            vec![],
            vec![]
        ]
    );
}

#[test]
fn entry_below_heading_at_same_place_is_followed_instead() {
    let mut session = TestSession::open_book(EXCERPT);
    session.press("tj");
    session.press_key(Key::Enter);
    session.press("t");
    assert!(shown_contents_rows(&session).contains(&"> The Harbour".to_string()));
    session.press_key(Key::Escape);
    session.press_control('g');
    assert_eq!(shown_place(&session).0, "The Harbour");
}

#[test]
fn box_gets_narrower_with_window_only_down_to_narrowest_width() {
    let width = |widest: f32, window_width: f32, scale: f32| {
        let scale = InterfaceScale(scale);
        boxes::width_in_window(Pixels(widest), Pixels(window_width), scale).0
    };
    assert_eq!(width(520.0, 900.0, 100.0), 520.0);
    assert_eq!(width(520.0, 500.0, 100.0), 452.0);
    assert_eq!(width(520.0, 420.0, 100.0), 372.0);
    assert_eq!(width(520.0, 250.0, 100.0), 372.0);
    assert_eq!(width(520.0, 10.0, 100.0), 372.0);
    assert_eq!(width(520.0, 900.0, 200.0), 852.0);
    assert_eq!(width(520.0, 640.0, 200.0), 744.0);
    assert_eq!(width(420.0, 900.0, 200.0), 840.0);
}
