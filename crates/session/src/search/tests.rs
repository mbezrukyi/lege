use std::sync::Arc;

use book::Book;
use content::{ChapterIndex, CharacterCount, Place};
use laid_out_book::search::SearchedText;
use laid_out_book::{BookPage, ChosenFont, Direction, FontFamilies, LaidOutBook, PageSetup};
use layout::{CharacterWidths, LineHeights, LineSpacing, LongWords, Pixels, pages};

use super::{HighlightedMatches, Origin, Search, Step, Stepped};
use crate::jump_list::StepCount;
use crate::test_session::{
    BOOK_WITH_REPEATED_HEADS, BOOK_WITH_SPANNING_CELLS, BOOK_WITH_TEXT_DIRECTION, TestSession,
    WINDOW, one_thread_resources, test_book, test_folder,
};
use crate::{Event, HeldKey, Key, Start, WheelDirection, WindowSize};

const TEXT_WITH_MATCH_IN_FIRST_TWO_CHAPTERS: &str = "Paragraph 14 of the";

fn laid_out_book() -> LaidOutBook {
    let book = Book::open(&test_book::zipped("three-chapters")).unwrap();
    let laid_out_book = LaidOutBook::of(Arc::new(book), &one_thread_resources());
    laid_out_book.lay_out_for(PageSetup {
        dimensions: pages::Dimensions {
            window_width: WINDOW.width,
            window_height: WINDOW.height,
            line_spacing: LineSpacing::WhereBookSetsNone(1.5),
            picked_alignment: None,
            long_words: LongWords::Split,
            vertical_margin: LineHeights(2.0),
        },
        text_size: Pixels(18.0),
        column_width: CharacterWidths(66),
        font_families: FontFamilies {
            reading: ChosenFont {
                picked: None,
                where_book_sets_none: "A Reading Font".to_string(),
            },
            code: ChosenFont {
                picked: None,
                where_book_sets_none: "A Code Font".to_string(),
            },
        },
    });
    laid_out_book
}

fn start_of(chapter: usize) -> Place {
    Place {
        chapter: ChapterIndex(chapter),
        distance_from_chapter_start: CharacterCount(0),
    }
}

fn started(text: &str, from: Place, laid_out_book: &LaidOutBook) -> Option<Search> {
    let searched_text = SearchedText::of(text).unwrap();
    Search::start(&searched_text, text, from, laid_out_book)
}

fn page_holding(place: Place, laid_out_book: &LaidOutBook) -> BookPage {
    let Ok(page) = laid_out_book.page_holding(place) else {
        panic!("every chapter of the test book is empty");
    };
    page
}

fn forward(count: usize) -> Step {
    Step {
        direction: Direction::Forward,
        count: StepCount(count),
    }
}

fn back(count: usize) -> Step {
    Step {
        direction: Direction::Back,
        count: StepCount(count),
    }
}

fn number_and_passed_end(stepped: Option<Stepped>) -> (usize, bool) {
    let stepped = stepped.unwrap();
    (stepped.current.number, stepped.has_passed_end)
}

#[test]
fn first_match_at_or_after_start_is_current_and_counted() {
    let laid_out_book = laid_out_book();
    for (chapter, number) in [(0, 1), (1, 2), (2, 1)] {
        let search = started(
            TEXT_WITH_MATCH_IN_FIRST_TWO_CHAPTERS,
            start_of(chapter),
            &laid_out_book,
        )
        .unwrap();
        assert_eq!(search.current().number, number, "from chapter {chapter}");
        assert_eq!(search.current().match_count, 2);
    }
}

#[test]
fn text_with_no_match_starts_no_search() {
    assert!(started("Jabberwock", start_of(0), &laid_out_book()).is_none());
}

#[test]
fn step_from_cursor_leaves_match_under_it() {
    let laid_out_book = laid_out_book();
    let mut search = started("quay", start_of(0), &laid_out_book).unwrap();
    let first = search.current().found.place();
    let stepped = search.step(forward(1), Origin::Cursor(first));
    assert_eq!(number_and_passed_end(stepped), (2, false));
    let before_every_match = Origin::Cursor(start_of(0));
    let stepped = search.step(forward(1), before_every_match);
    assert_eq!(number_and_passed_end(stepped), (1, false));
}

#[test]
fn step_from_shown_page_counts_from_current_match_on_it() {
    let laid_out_book = laid_out_book();
    let mut search = started("island", start_of(0), &laid_out_book).unwrap();
    let page = page_holding(search.current().found.place(), &laid_out_book);
    let stepped = search.step(forward(1), Origin::ShownPage(&page));
    assert_eq!(number_and_passed_end(stepped), (2, false));
    let stepped = search.step(back(1), Origin::ShownPage(&page));
    assert_eq!(number_and_passed_end(stepped), (1, false));
}

#[test]
fn step_from_page_without_current_match_counts_from_its_start() {
    let laid_out_book = laid_out_book();
    let mut search = started("island", start_of(0), &laid_out_book).unwrap();
    let first_page = page_holding(start_of(0), &laid_out_book);
    let stepped = search.step(forward(2), Origin::ShownPage(&first_page));
    assert_eq!(number_and_passed_end(stepped), (2, false));
}

#[test]
fn step_past_either_book_end_says_so() {
    let laid_out_book = laid_out_book();
    let mut search = started("island", start_of(0), &laid_out_book).unwrap();
    let page = page_holding(search.current().found.place(), &laid_out_book);
    let stepped = search.step(back(1), Origin::ShownPage(&page));
    assert_eq!(number_and_passed_end(stepped), (2, true));
    let stepped = search.step(forward(1), Origin::ShownPage(&page));
    assert_eq!(number_and_passed_end(stepped), (1, true));
}

#[test]
fn step_highlights_matches_again_after_highlights_are_removed() {
    let laid_out_book = laid_out_book();
    let mut search = started("island", start_of(0), &laid_out_book).unwrap();
    let page = page_holding(search.current().found.place(), &laid_out_book);
    assert_eq!(search.highlighted_on(&page).on_page.len(), 2);
    search.remove_highlights();
    assert_eq!(search.highlighted_on(&page), HighlightedMatches::default());
    search.step(forward(1), Origin::ShownPage(&page));
    let highlighted = search.highlighted_on(&page);
    assert_eq!(highlighted.current, highlighted.on_page.last().copied());
}

#[test]
fn search_starts_from_shown_page_start_after_new_text_size() {
    let mut session = TestSession::open();
    session.press("jj");
    let line_at_place = session.first_line();
    session.press("-");
    let first_line = session.first_line();
    assert_ne!(first_line, line_at_place);
    let first_word = first_line.split(' ').next().unwrap();
    session.search(first_word);
    assert_eq!(session.first_line(), first_line);
    assert!(session.highlighted_matches()[0].ends_with(", current"));
}

#[test]
fn click_removes_match_count_and_keeps_matches_highlighted() {
    let mut session = TestSession::open();
    session.search("island");
    assert_eq!(session.command_box(), "/island, match 1 of 2");
    session.click_on_word("Island");
    assert_eq!(session.command_box(), "closed");
    assert_eq!(session.highlighted_matches(), ["Island, current", "island"]);
}

#[test]
fn search_goes_to_first_match_from_place_and_counts_matches() {
    let mut session = TestSession::open();
    session.search("island");
    assert_eq!(session.chapter(), 2);
    assert_eq!(session.command_box(), "/island, match 1 of 2");
    assert_eq!(session.highlighted_matches(), ["Island, current", "island"]);
}

#[test]
fn search_finds_hebrew_words_in_reading_order() {
    let mut session = TestSession::open_book(BOOK_WITH_TEXT_DIRECTION);
    session.search("נמל ים");
    assert_eq!(session.command_box(), "/נמל ים, match 1 of 4");
    assert_eq!(
        session.highlighted_matches(),
        ["נמל ים, current", "נמל ים.", "נמל ים."]
    );
    session.search("ים נמל");
    assert!(session.command_box().contains("error"));
}

#[test]
fn typed_search_shows_in_command_box_with_no_completion() {
    let mut session = TestSession::open();
    session.press("/qu");
    assert_eq!(session.command_box(), "/qu[]");
    session.press_key(Key::Tab);
    assert_eq!(session.command_box(), "/qu[]");
}

#[test]
fn enter_with_no_text_searches_for_nothing() {
    let mut session = TestSession::open();
    session.search("");
    assert_eq!(session.command_box(), "closed");
}

#[test]
fn lowercase_search_finds_any_case_and_search_with_capital_only_that_case() {
    let mut session = TestSession::open();
    session.search("Island");
    assert_eq!(session.command_box(), "/Island, match 1 of 1");
    assert_eq!(session.highlighted_matches(), ["Island, current"]);
}

#[test]
fn search_finds_words_across_hyphen_and_line_break_that_layout_added() {
    let mut session = TestSession::open();
    session.press("jj");
    assert!(
        session.lines().contains(
            &"Paragraph 13 of the harbour. The wind came round to the west be-".to_string()
        )
    );
    session.search("west before noon");
    assert_eq!(
        session.highlighted_matches(),
        ["west before noon, current", "west be- fore noon"]
    );
}

#[test]
fn search_with_no_match_keeps_place_and_shows_error() {
    let mut session = TestSession::open();
    session.press("j");
    let place = session.place();
    session.search("Jabberwock");
    assert_eq!(session.command_box(), "/Jabberwock, error: not found");
    assert_eq!(session.place(), place);
    assert!(session.highlighted_matches().is_empty());
    session.press("n");
    assert_eq!(session.place(), place);
}

#[test]
fn n_and_capital_n_go_to_next_and_previous_match() {
    let mut session = TestSession::open();
    session.search("island");
    session.press("n");
    assert_eq!(session.command_box(), "/island, match 2 of 2");
    assert_eq!(session.highlighted_matches(), ["Island", "island, current"]);
    session.press("N");
    assert_eq!(session.command_box(), "/island, match 1 of 2");
    assert_eq!(session.highlighted_matches(), ["Island, current", "island"]);
}

#[test]
fn n_at_last_match_goes_to_first_with_message_and_capital_n_mirrors_it() {
    let mut session = TestSession::open();
    session.search("island");
    session.press("n");
    session.press("n");
    assert_eq!(
        session.command_box(),
        "message: search continued from the start"
    );
    assert_eq!(session.highlighted_matches(), ["Island, current", "island"]);
    session.press("N");
    assert_eq!(
        session.command_box(),
        "message: search continued from the end"
    );
    assert_eq!(session.highlighted_matches(), ["Island", "island, current"]);
}

#[test]
fn search_past_last_match_goes_to_first() {
    let mut session = TestSession::open();
    session.press("G");
    session.search("Paragraph 1 of the harbour");
    assert_eq!(session.chapter(), 0);
    assert_eq!(session.first_line(), "The Harbour");
    assert_eq!(
        session.command_box(),
        "/Paragraph 1 of the harbour, match 1 of 1"
    );
}

#[test]
fn count_before_n_passes_that_many_matches() {
    let mut session = TestSession::open();
    session.search("crossing");
    session.press("3n");
    assert_eq!(session.command_box(), "/crossing, match 4 of 15");
}

#[test]
fn search_and_each_n_are_jumps() {
    let mut session = TestSession::open();
    session.search("Paragraph 12 of the");
    let first_match_page = session.first_line();
    assert_ne!(first_match_page, "The Harbour");
    assert_eq!(session.chapter(), 0);
    session.press("n");
    assert_eq!(session.chapter(), 1);
    session.press_control('o');
    assert_eq!(session.first_line(), first_match_page);
    session.press_control('o');
    assert_eq!(session.first_line(), "The Harbour");
}

#[test]
fn n_counts_from_shown_page_when_current_match_is_on_another() {
    let mut session = TestSession::open();
    session.search("harbour lay");
    let match_count = 15;
    assert_eq!(
        session.command_box(),
        format!("/harbour lay, match 1 of {match_count}")
    );
    session.press("G");
    session.press("N");
    assert_eq!(
        session.command_box(),
        format!("/harbour lay, match {match_count} of {match_count}")
    );
    assert_eq!(session.chapter(), 1);
    session.press("gg");
    session.press("n");
    assert_eq!(
        session.command_box(),
        format!("/harbour lay, match 1 of {match_count}")
    );
}

#[test]
fn escape_removes_highlights_and_n_highlights_matches_again() {
    let mut session = TestSession::open();
    session.search("island");
    session.press_key(Key::Escape);
    assert!(session.highlighted_matches().is_empty());
    assert_eq!(session.command_box(), "closed");
    session.press("n");
    assert_eq!(session.highlighted_matches(), ["Island", "island, current"]);
}

#[test]
fn match_count_goes_away_on_next_key_and_matches_stay_highlighted() {
    let mut session = TestSession::open();
    session.search("island");
    session.press_control('g');
    session.press_key(Key::Escape);
    session.search("island");
    session.press("m");
    assert_eq!(session.command_box(), "closed");
    assert_eq!(session.highlighted_matches(), ["Island, current", "island"]);
}

#[test]
fn search_runs_by_its_name_with_its_text() {
    let mut session = TestSession::open();
    session.run("search island");
    assert_eq!(session.chapter(), 2);
    assert_eq!(session.command_box(), ":search island, match 1 of 2");
    session.run("next-match");
    assert_eq!(session.highlighted_matches(), ["Island", "island, current"]);
    session.run("previous-match");
    assert_eq!(session.highlighted_matches(), ["Island, current", "island"]);
    session.run("search");
    assert_eq!(
        session.command_box(),
        ":search, error: a search needs its text"
    );
}

#[test]
fn first_match_and_match_count_show_right_after_enter() {
    let mut session = TestSession::open();
    session.search("quay");
    assert_eq!(session.command_box(), "/quay, match 1 of 16");
}

#[test]
fn matches_and_current_match_stay_after_new_text_size() {
    let mut session = TestSession::open();
    session.search("quay");
    session.press("n");
    assert_eq!(session.command_box(), "/quay, match 2 of 16");
    let text_size = session.text_size();
    session.turn_wheel(WheelDirection::AwayFromUser, HeldKey::Control);
    assert!(session.text_size() > text_size);
    assert_eq!(session.command_box(), "/quay, match 2 of 16");
}

#[test]
fn right_characters_are_highlighted_after_column_change() {
    let mut session = TestSession::open_book("css-short-list");
    session.search("pilot");
    assert_eq!(session.highlighted_matches(), ["pilot, current"]);
    session.send(Event::Resized(WindowSize {
        width: Pixels(270.0),
        height: WINDOW.height,
    }));
    assert!(
        session
            .lines()
            .join(" ")
            .contains("the long table of signals")
    );
    assert_eq!(session.highlighted_matches(), ["pi- lot, current"]);
    assert_eq!(session.command_box(), "/pilot, match 1 of 1");
}

const BOOK_WITH_TABLE_ROWS: &str = "table-rows";
const LINE_ABOVE_CUT_ROW: &str = "Two keepers wrote side by side.";

#[test]
fn match_in_cut_row_second_cell_opens_page_that_shows_it() {
    let mut session = TestSession::open_book(BOOK_WITH_TABLE_ROWS);
    session.search("Night 2. A");
    assert_eq!(session.highlighted_matches(), ["Night 2. A, current"]);
    assert_eq!(session.first_line(), LINE_ABOVE_CUT_ROW);
    let page_with_match = session.lines();
    session.press("j");
    assert_ne!(session.lines(), page_with_match);
    assert!(session.highlighted_matches().is_empty());
    session.press("k");
    assert_eq!(session.lines(), page_with_match);
}

#[test]
fn n_and_capital_n_turn_cut_row_pages_to_each_match_in_text_order() {
    let mut session = TestSession::open_book(BOOK_WITH_TABLE_ROWS);
    let in_first_cell_on_last_page = ["whale., current", "whale."];
    let in_second_cell_on_first_page = ["whale., current"];
    let in_second_cell_on_last_page = ["whale.", "whale., current"];
    session.search("whale");
    assert_eq!(session.highlighted_matches(), in_first_cell_on_last_page);
    session.press("n");
    assert_eq!(session.highlighted_matches(), in_second_cell_on_first_page);
    assert_eq!(session.first_line(), LINE_ABOVE_CUT_ROW);
    session.press("n");
    assert_eq!(session.highlighted_matches(), in_second_cell_on_last_page);
    assert_eq!(session.command_box(), "/whale, match 3 of 3");
    session.press("N");
    assert_eq!(session.highlighted_matches(), in_second_cell_on_first_page);
    session.press("N");
    assert_eq!(session.highlighted_matches(), in_first_cell_on_last_page);
}

#[test]
fn n_meets_text_in_cut_spanning_cell_once_and_before_that_beside_it() {
    let mut session = TestSession::open_book(BOOK_WITH_SPANNING_CELLS);
    session.search("whale");
    assert_eq!(session.command_box(), "/whale, match 1 of 3");
    assert_eq!(session.highlighted_matches(), ["whale., current", "whale"]);
    session.press("n");
    assert_eq!(session.highlighted_matches(), ["whale., current"]);
    assert_eq!(session.first_line(), "The keeper wrote down every night.");
    session.press("n");
    assert_eq!(session.command_box(), "/whale, match 3 of 3");
    assert_eq!(session.highlighted_matches(), ["whale.", "whale, current"]);
}

#[test]
fn search_finds_head_and_foot_once_and_highlights_no_repeat() {
    let mut session = TestSession::open_book(BOOK_WITH_REPEATED_HEADS);
    session.search("sky");
    assert_eq!(session.command_box(), "/sky, match 1 of 1");
    assert_eq!(session.highlighted_matches(), ["sky, current"]);
    session.press("j");
    assert_eq!(
        session.whole_words_beside("sky"),
        "Hour Water Keeper\u{2019}s sky"
    );
    assert_eq!(session.highlighted_matches(), [""; 0]);
    session.search("measured");
    assert_eq!(session.command_box(), "/measured, match 1 of 1");
    assert_eq!(session.lines().last().unwrap(), "Nobody read it.");
}

#[test]
fn search_in_empty_window_does_nothing() {
    let mut session = TestSession::start(Start::LastBook, &test_folder::empty());
    for key in [Key::Character('/'), Key::Character('a'), Key::Enter] {
        session.press_key(key);
    }
    assert!(session.view().command_box.is_none());
}

#[test]
fn each_n_counts_from_match_that_previous_n_went_to() {
    let mut session = TestSession::open();
    session.search("Paragraph 14 of the");
    assert_eq!(session.command_box(), "/Paragraph 14 of the, match 1 of 2");
    session.press("n");
    session.press("N");
    assert_eq!(session.command_box(), "/Paragraph 14 of the, match 1 of 2");
    assert_eq!(session.chapter(), 0);
    session.press("n");
    session.press("n");
    assert_eq!(
        session.command_box(),
        "message: search continued from the start"
    );
    assert_eq!(session.chapter(), 0);
}
