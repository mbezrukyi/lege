use layout::{Pixels, pages};

use crate::test_session::{NARROW_WINDOW, TestSession, test_book};
use crate::{Event, WindowSize};

#[test]
fn resize_keeps_text_that_was_at_page_top() {
    let mut session = TestSession::open();
    session.press("jj");
    let start_before = session.view().page.unwrap().start();
    session.send(Event::Resized(WindowSize {
        width: Pixels(500.0),
        height: Pixels(400.0),
    }));
    assert!(session.view().page.unwrap().start() <= start_before);
    session.press("j");
    assert!(session.view().page.unwrap().start() > start_before);
}

fn widest_line_right_edge(session: &TestSession) -> Pixels {
    let page = session.view().page.unwrap();
    page.lines
        .iter()
        .filter_map(|line| line.words.last())
        .map(|word| word.left + word.width)
        .fold(Pixels(0.0), |widest, right_edge| {
            Pixels(widest.0.max(right_edge.0))
        })
}

#[test]
fn second_window_change_replaces_first() {
    let mut session = TestSession::open();
    let narrow_window = WindowSize {
        width: Pixels(500.0),
        height: Pixels(400.0),
    };
    session.send(Event::Resized(narrow_window));
    assert!(widest_line_right_edge(&session) <= narrow_window.width);
}

#[test]
fn chapter_that_cannot_be_read_is_one_page_that_says_so() {
    let mut session = TestSession::open_book("code-tables-pictures");
    session.turn_to_page_starting_with("The Log");
    session.turn_to_page_starting_with("this chapter cannot be read");
    assert_eq!(session.lines().len(), 1);
    let chapter_start = session.view().page.unwrap().start();
    assert_eq!(chapter_start.0, 0);
    session.press("j");
    assert_ne!(session.first_line(), "this chapter cannot be read");
    session.press("k");
    assert_eq!(session.first_line(), "this chapter cannot be read");
    session.press("k");
    assert_ne!(session.first_line(), "this chapter cannot be read");
}

#[test]
fn book_whose_first_reading_order_entry_names_no_file_opens_on_page_that_says_so() {
    let mut session = TestSession::open_book("entries-that-name-no-file");
    assert_eq!(session.lines(), ["this chapter cannot be read"]);
    session.press("j");
    assert_eq!(session.first_line(), "The Harbour");
    session.press("j");
    assert_eq!(session.lines(), ["this chapter cannot be read"]);
    session.press("j");
    assert_eq!(session.first_line(), "The Crossing");
}

#[test]
fn chapter_with_mistake_in_xml_is_one_page_that_says_so() {
    let mut session = TestSession::open_book("mistake-in-xml");
    assert_eq!(session.first_line(), "The Harbour");
    session.press("j");
    assert_eq!(session.lines(), ["this chapter cannot be read"]);
}

fn every_page_text(session: &mut TestSession) -> String {
    let mut text = session.lines().join(" ");
    loop {
        let start = session.view().page.unwrap().start();
        session.press("j");
        if session.view().page.unwrap().start() == start {
            return text;
        }
        text.push(' ');
        text.push_str(&session.lines().join(" "));
    }
}

#[test]
fn text_that_book_hides_is_not_on_page() {
    let mut session = TestSession::open_book("css-short-list");
    let text = every_page_text(&mut session);
    assert!(text.contains("The chart of flags"));
    assert!(text.contains("ALL IS WELL"));
    assert!(!text.contains("Check this against"));
    assert!(!text.contains("Nobody reads this"));
    assert!(!text.contains("urgently"));
    assert!(text.contains("they say"));
}

#[test]
fn element_that_starts_new_page_is_at_page_top() {
    let mut session = TestSession::open_book("css-short-list");
    assert_eq!(session.first_line(), "The Beacon Book");
    session.press("j");
    assert_eq!(
        session.first_line(),
        "The second book of signals begins here."
    );
    session.press("j");
    assert_eq!(session.first_line(), "Night Signals");
}

#[test]
fn styles_stay_same_when_column_changes() {
    let mut session = TestSession::open_book("css-short-list");
    let wide = session.lines().join(" ");
    assert!(wide.contains("the long table of signals"));
    assert!(!wide.contains("the short table"));
    session.send(Event::Resized(NARROW_WINDOW));
    let narrow = every_page_text(&mut session);
    assert!(narrow.contains("the long table of signals"));
    assert!(!narrow.contains("the short table"));
}

const SHRUNK_COLUMN_SIDE_MARGIN: f32 = 18.0;
const LARGEST_ROUNDING: f32 = 0.01;
const CENTRED_LINE: &str = "ALL IS WELL";

fn window_with_column(column_width: f32) -> WindowSize {
    WindowSize {
        width: Pixels(column_width + 2.0 * SHRUNK_COLUMN_SIDE_MARGIN),
        height: Pixels(700.0),
    }
}

fn edges_of<'a>(words: impl Iterator<Item = &'a pages::Word> + Clone) -> (f32, f32) {
    (
        words
            .clone()
            .map(|word| word.left.0)
            .fold(f32::MAX, f32::min),
        words
            .map(|word| (word.left + word.width).0)
            .fold(0.0, f32::max),
    )
}

#[test]
fn page_lines_take_shrunk_column() {
    let column_width = 400.0;
    let mut session = TestSession::open_book("css-short-list");
    session.send(Event::Resized(window_with_column(column_width)));
    let page = session.view().page.unwrap();
    let (leftmost, _) = edges_of(page.lines.iter().flat_map(|line| &line.words));
    assert_eq!(leftmost, SHRUNK_COLUMN_SIDE_MARGIN);
    let centred_line = session
        .lines()
        .iter()
        .position(|line| line == CENTRED_LINE)
        .unwrap();
    let (centred_left, centred_right) = edges_of(page.lines[centred_line].words.iter());
    let gap_before = centred_left - SHRUNK_COLUMN_SIDE_MARGIN;
    let gap_after = SHRUNK_COLUMN_SIDE_MARGIN + column_width - centred_right;
    assert!(
        (gap_before - gap_after).abs() <= LARGEST_ROUNDING,
        "the centred line has {gap_before} before it and {gap_after} after it in the column of {column_width}"
    );
}

#[test]
fn new_text_size_keeps_place() {
    let mut session = TestSession::open();
    session.press("jj");
    let place = session.place();
    let lines_before = session.lines().len();
    session.press("++++");
    assert_eq!(session.place(), place);
    assert!(session.view().page.unwrap().start() <= place.distance_from_chapter_start);
    assert!(session.lines().len() < lines_before);
    session.press("----");
    assert_eq!(
        session.view().page.unwrap().start(),
        place.distance_from_chapter_start
    );
}

#[test]
fn plus_and_minus_change_text_size_for_all_books() {
    let mut session = TestSession::open();
    assert_eq!(session.text_size(), Pixels(18.0));
    session.press("++");
    assert_eq!(session.text_size(), Pixels(22.0));
    session.press("-");
    assert_eq!(session.text_size(), Pixels(20.0));
    session.press("q");
    let other_book = session.open_another_book(&test_book::zipped("page-structure"));
    assert_eq!(smallest_text_size_on_page(&other_book), Pixels(20.0));
}

#[test]
fn text_size_stops_at_its_smallest_and_its_largest() {
    let mut session = TestSession::open();
    session.press(&"-".repeat(30));
    assert_eq!(session.text_size(), Pixels(10.0));
    session.press(&"+".repeat(100));
    assert_eq!(session.text_size(), Pixels(40.0));
}

fn smallest_text_size_on_page(session: &TestSession) -> Pixels {
    let page = session.view().page.unwrap();
    let sizes = page
        .lines
        .iter()
        .flat_map(|line| &line.words)
        .map(|word| word.style.size.0);
    Pixels(sizes.fold(f32::INFINITY, f32::min))
}

#[test]
fn each_held_plus_shows_its_text_size_at_once() {
    let mut session = TestSession::open();
    for text_size in [20.0, 22.0, 24.0] {
        session.press("+");
        assert_eq!(smallest_text_size_on_page(&session), Pixels(text_size));
    }
}
