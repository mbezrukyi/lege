use crate::reference_picture::assert_matches_reference;
use crate::test_window::TestWindow;

const BOOK: &str = "three-chapters";
const PLUS_PRESSES_THAT_HYPHENATE_BEFORE: &str = "++++";

fn search(window: &mut TestWindow, text: &'static str) {
    window.press("/");
    window.type_keys(text);
    window.press("enter");
}

#[test]
fn slash_opens_command_box_for_search() {
    let mut window = TestWindow::open(BOOK);
    window.type_keys("/the quay");
    assert_eq!(window.words(), "a page\ncommand box: /the quay[]\n");
}

#[test]
fn search_highlights_every_match_on_page_and_counts_matches_in_book() {
    let mut window = TestWindow::open(BOOK);
    search(&mut window, "island");
    assert_eq!(
        window.words(),
        "a page\ncommand box: /island, match 1 of 2\n"
    );
    assert_eq!(window.highlighted_matches(), ["Island, current", "island"]);
}

#[test]
fn search_finds_word_across_hyphen_that_layout_added() {
    let mut window = TestWindow::open(BOOK);
    window.type_keys(PLUS_PRESSES_THAT_HYPHENATE_BEFORE);
    assert!(window.page_lines().contains("to the west be-\n"));
    search(&mut window, "west before noon");
    let highlighted_matches = window.highlighted_matches();
    assert_eq!(highlighted_matches[0], "west before noon, current");
    assert!(highlighted_matches.contains(&"west be- fore noon".to_string()));
}

#[test]
fn n_and_capital_n_walk_matches_and_continue_past_book_ends() {
    let mut window = TestWindow::open(BOOK);
    search(&mut window, "island");
    window.press("n");
    assert_eq!(window.highlighted_matches(), ["Island", "island, current"]);
    window.press("n");
    assert_eq!(
        window.words(),
        "a page\ncommand box, message: search continued from the start\n"
    );
    assert_eq!(window.highlighted_matches(), ["Island, current", "island"]);
    window.press("shift-n");
    assert_eq!(
        window.words(),
        "a page\ncommand box, message: search continued from the end\n"
    );
    assert_eq!(window.highlighted_matches(), ["Island", "island, current"]);
}

#[test]
fn search_with_no_match_keeps_page_and_shows_error() {
    let mut window = TestWindow::open(BOOK);
    let first_page = window.page_lines();
    search(&mut window, "jabberwock");
    assert_eq!(
        window.words(),
        "a page\ncommand box: /jabberwock, error: not found\n"
    );
    assert_eq!(window.page_lines(), first_page);
}

#[test]
fn escape_clears_highlighted_matches() {
    let mut window = TestWindow::open(BOOK);
    search(&mut window, "harbour");
    assert!(!window.highlighted_matches().is_empty());
    window.press("escape");
    assert!(window.highlighted_matches().is_empty());
    assert_eq!(window.words(), "a page\n");
}

#[test]
fn matches_are_drawn_as_their_reference_picture() {
    let mut window = TestWindow::open(BOOK);
    search(&mut window, "harbour");
    window.press("n");
    assert_matches_reference("search-matches", &window.picture());
}

#[test]
fn match_across_hyphen_is_drawn_as_its_reference_picture() {
    let mut window = TestWindow::open(BOOK);
    window.type_keys(PLUS_PRESSES_THAT_HYPHENATE_BEFORE);
    search(&mut window, "west before noon");
    window.press("n");
    assert_matches_reference("match-across-hyphen", &window.picture());
}
