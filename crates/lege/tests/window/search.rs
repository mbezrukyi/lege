use crate::reference_picture::assert_matches_reference;
use crate::test_reader::TestReader;

const BOOK: &str = "three-chapters";
const PRESSES_OF_PLUS_THAT_HYPHENATE_BEFORE: &str = "++++";

fn search(reader: &mut TestReader, text: &'static str) {
    reader.press("/");
    reader.type_keys(text);
    reader.press("enter");
}

#[test]
fn a_slash_opens_the_command_box_for_a_search() {
    let mut reader = TestReader::open(BOOK);
    reader.type_keys("/the quay");
    assert_eq!(
        reader.words_of_the_window(),
        "a page\ncommand box: /the quay[]\n"
    );
}

#[test]
fn a_search_marks_every_match_on_the_page_and_counts_the_matches_of_the_book() {
    let mut reader = TestReader::open(BOOK);
    search(&mut reader, "island");
    assert_eq!(
        reader.words_of_the_window(),
        "a page\ncommand box: /island, match 1 of 2\n"
    );
    assert_eq!(reader.marked_matches(), ["Island, current", "island"]);
}

#[test]
fn a_search_finds_a_word_across_a_hyphen_that_the_layout_added() {
    let mut reader = TestReader::open(BOOK);
    reader.type_keys(PRESSES_OF_PLUS_THAT_HYPHENATE_BEFORE);
    assert!(reader.lines_of_the_page().contains("to the west be-\n"));
    search(&mut reader, "west before noon");
    let marked_matches = reader.marked_matches();
    assert_eq!(marked_matches[0], "west before noon, current");
    assert!(marked_matches.contains(&"west be- fore noon".to_string()));
}

#[test]
fn n_and_capital_n_walk_the_matches_and_continue_past_the_ends_of_the_book() {
    let mut reader = TestReader::open(BOOK);
    search(&mut reader, "island");
    reader.press("n");
    assert_eq!(reader.marked_matches(), ["Island", "island, current"]);
    reader.press("n");
    assert_eq!(
        reader.words_of_the_window(),
        "a page\ncommand box, message: search continued from the start\n"
    );
    assert_eq!(reader.marked_matches(), ["Island, current", "island"]);
    reader.press("shift-n");
    assert_eq!(
        reader.words_of_the_window(),
        "a page\ncommand box, message: search continued from the end\n"
    );
    assert_eq!(reader.marked_matches(), ["Island", "island, current"]);
}

#[test]
fn a_search_with_no_match_keeps_the_page_and_shows_an_error() {
    let mut reader = TestReader::open(BOOK);
    let first_page = reader.lines_of_the_page();
    search(&mut reader, "jabberwock");
    assert_eq!(
        reader.words_of_the_window(),
        "a page\ncommand box: /jabberwock, error: not found\n"
    );
    assert_eq!(reader.lines_of_the_page(), first_page);
}

#[test]
fn escape_clears_the_marked_matches() {
    let mut reader = TestReader::open(BOOK);
    search(&mut reader, "harbour");
    assert!(!reader.marked_matches().is_empty());
    reader.press("escape");
    assert!(reader.marked_matches().is_empty());
    assert_eq!(reader.words_of_the_window(), "a page\n");
}

#[test]
fn the_matches_of_a_search_are_drawn_as_their_reference_image() {
    let mut reader = TestReader::open(BOOK);
    search(&mut reader, "harbour");
    reader.press("n");
    assert_matches_reference("the-matches-of-a-search", &reader.picture_of_the_window());
}

#[test]
fn a_match_across_a_hyphen_is_drawn_as_its_reference_image() {
    let mut reader = TestReader::open(BOOK);
    reader.type_keys(PRESSES_OF_PLUS_THAT_HYPHENATE_BEFORE);
    search(&mut reader, "west before noon");
    reader.press("n");
    assert_matches_reference("a-match-across-a-hyphen", &reader.picture_of_the_window());
}
