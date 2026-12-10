use session::{Start, Theme};

use crate::reference_picture::assert_matches_reference;
use crate::test_reader::TestReader;

fn page_with_command_box(command_box: &str) -> String {
    format!("a page\ncommand box: {command_box}\n")
}

fn page_with_pending_key(pending_key_and_count: &str) -> String {
    format!("a page\npending key: {pending_key_and_count}\n")
}

#[test]
fn a_colon_opens_the_command_box() {
    let mut reader = TestReader::open("three-chapters");
    reader.press(":");
    assert_eq!(reader.words_of_the_window(), page_with_command_box(":[]"));
}

#[test]
fn the_rest_of_the_name_of_a_command_appears_as_it_is_typed() {
    let mut reader = TestReader::open("three-chapters");
    reader.type_keys(":s");
    assert_eq!(
        reader.words_of_the_window(),
        page_with_command_box(":s[maller]")
    );
}

#[test]
fn tab_walks_the_matches() {
    let mut reader = TestReader::open("three-chapters");
    reader.type_keys(":s");
    reader.press("tab");
    assert_eq!(
        reader.words_of_the_window(),
        page_with_command_box(":s[tart]")
    );
    reader.press("tab");
    assert_eq!(
        reader.words_of_the_window(),
        page_with_command_box(":s[maller]")
    );
}

#[test]
fn enter_runs_what_the_command_box_shows() {
    let mut reader = TestReader::open("three-chapters");
    reader.type_keys(":q");
    assert!(reader.is_open());
    reader.press("enter");
    assert!(!reader.is_open());
}

#[test]
fn every_command_runs_by_its_name() {
    let mut reader = TestReader::open("three-chapters");
    let first_page = reader.lines_of_the_page();
    reader.type_keys(":next-page");
    reader.press("enter");
    let second_page = reader.lines_of_the_page();
    assert_ne!(second_page, first_page);
    assert_eq!(reader.words_of_the_window(), "a page\n");
    reader.type_keys(":previous-page");
    reader.press("enter");
    assert_eq!(reader.lines_of_the_page(), first_page);
    reader.type_keys(":end");
    reader.press("enter");
    let last_page = reader.lines_of_the_page();
    assert_ne!(last_page, first_page);
    reader.press("j");
    assert_eq!(reader.lines_of_the_page(), last_page);
    reader.type_keys(":start");
    reader.press("enter");
    assert_eq!(reader.lines_of_the_page(), first_page);
    reader.type_keys(":larger");
    reader.press("enter");
    assert_ne!(reader.lines_of_the_page(), first_page);
    reader.type_keys(":smaller");
    reader.press("enter");
    assert_eq!(reader.lines_of_the_page(), first_page);
    reader.type_keys(":theme");
    reader.press("enter");
    assert_eq!(reader.theme(), Theme::Light);
    reader.type_keys(":quit");
    reader.press("enter");
    assert!(!reader.is_open());
}

#[test]
fn an_error_keeps_the_typed_text_and_gives_the_reason() {
    let mut reader = TestReader::open("three-chapters");
    reader.type_keys(":qiut");
    assert_eq!(
        reader.words_of_the_window(),
        page_with_command_box(":qiut[]")
    );
    reader.press("enter");
    assert!(reader.is_open());
    assert_eq!(
        reader.words_of_the_window(),
        page_with_command_box(":qiut, error: no such command")
    );
}

#[test]
fn an_error_of_a_command_goes_away_on_the_next_key() {
    let mut reader = TestReader::open("three-chapters");
    let first_page = reader.lines_of_the_page();
    reader.type_keys(":qiut");
    reader.press("enter");
    reader.press("j");
    assert_eq!(reader.words_of_the_window(), "a page\n");
    assert_ne!(reader.lines_of_the_page(), first_page);
}

#[test]
fn escape_closes_the_command_box() {
    let mut reader = TestReader::open("three-chapters");
    reader.type_keys(":quit");
    reader.press("escape");
    assert!(reader.is_open());
    assert_eq!(reader.words_of_the_window(), "a page\n");
}

#[test]
fn backspace_deletes_a_character_and_then_closes_the_command_box() {
    let mut reader = TestReader::open("three-chapters");
    reader.type_keys(":th");
    reader.press("backspace");
    assert_eq!(
        reader.words_of_the_window(),
        page_with_command_box(":t[heme]")
    );
    reader.press("backspace");
    reader.press("backspace");
    assert_eq!(reader.words_of_the_window(), "a page\n");
}

#[test]
fn a_command_runs_in_the_empty_window() {
    let mut reader = TestReader::start(Start::LastBook);
    reader.type_keys(":theme");
    reader.press("enter");
    assert_eq!(reader.theme(), Theme::Light);
}

#[test]
fn a_count_shows_in_the_corner_and_repeats_a_page_turn() {
    let mut turned_one_by_one = TestReader::open("three-chapters");
    turned_one_by_one.type_keys("jjj");
    let mut reader = TestReader::open("three-chapters");
    reader.press("3");
    assert_eq!(reader.words_of_the_window(), page_with_pending_key("3"));
    reader.press("j");
    assert_eq!(reader.words_of_the_window(), "a page\n");
    assert_eq!(
        reader.lines_of_the_page(),
        turned_one_by_one.lines_of_the_page()
    );
}

#[test]
fn a_pending_key_shows_in_the_corner_until_its_second_key() {
    let mut reader = TestReader::open("three-chapters");
    let first_page = reader.lines_of_the_page();
    reader.type_keys("jjg");
    assert_eq!(reader.words_of_the_window(), page_with_pending_key("g"));
    reader.press("g");
    assert_eq!(reader.words_of_the_window(), "a page\n");
    assert_eq!(reader.lines_of_the_page(), first_page);
}

#[test]
fn capital_g_goes_to_the_end_of_the_book() {
    let mut reader = TestReader::open("three-chapters");
    reader.press("G");
    let last_page = reader.lines_of_the_page();
    reader.press("j");
    assert_eq!(reader.lines_of_the_page(), last_page);
    reader.press("k");
    assert_ne!(reader.lines_of_the_page(), last_page);
}

#[test]
fn escape_clears_a_pending_key_and_a_count() {
    let mut reader = TestReader::open("three-chapters");
    let first_page = reader.lines_of_the_page();
    reader.type_keys("12g");
    assert_eq!(reader.words_of_the_window(), page_with_pending_key("12g"));
    reader.press("escape");
    assert_eq!(reader.words_of_the_window(), "a page\n");
    reader.type_keys("jk");
    assert_eq!(reader.lines_of_the_page(), first_page);
}

#[test]
fn a_second_key_that_fits_nothing_drops_both_keys_with_no_message() {
    let mut reader = TestReader::open("three-chapters");
    let first_page = reader.lines_of_the_page();
    reader.type_keys("gj");
    assert_eq!(reader.words_of_the_window(), "a page\n");
    assert_eq!(reader.lines_of_the_page(), first_page);
}

#[test]
fn a_typed_command_is_drawn_as_its_reference_image() {
    let mut reader = TestReader::open("three-chapters");
    reader.type_keys(":s");
    assert_matches_reference(
        "a-command-in-the-command-box",
        &reader.picture_of_the_window(),
    );
}

#[test]
fn an_error_of_a_command_is_drawn_as_its_reference_image() {
    let mut reader = TestReader::open("three-chapters");
    reader.type_keys(":qiut");
    reader.press("enter");
    assert_matches_reference(
        "an-error-of-a-command-in-the-command-box",
        &reader.picture_of_the_window(),
    );
}

#[test]
fn a_count_and_a_pending_key_are_drawn_as_their_reference_image() {
    let mut reader = TestReader::open("three-chapters");
    reader.type_keys("12g");
    assert_matches_reference("a-count-and-a-pending-key", &reader.picture_of_the_window());
}
