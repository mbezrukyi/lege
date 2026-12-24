use gpui::{px, size};
use session::{Start, Theme};

use crate::reference_picture::assert_matches_reference;
use crate::test_window::TestWindow;

pub const LONG_COMMAND: &str =
    ":open /no/such/folder/The-Collected-Works-Of-Somebody-With-A-Long-Name-In-Every-Edition.epub";

fn page_with_command_box(command_box: &str) -> String {
    format!("a page\ncommand box: {command_box}\n")
}

fn page_with_pending_key(pending_key_and_count: &str) -> String {
    format!("a page\npending key: {pending_key_and_count}\n")
}

#[test]
fn colon_opens_command_box() {
    let mut window = TestWindow::open("three-chapters");
    window.press(":");
    assert_eq!(window.words(), page_with_command_box(":[]"));
}

#[test]
fn completion_appears_as_command_is_typed() {
    let mut window = TestWindow::open("three-chapters");
    window.type_keys(":s");
    assert_eq!(window.words(), page_with_command_box(":s[earch]"));
}

#[test]
fn tab_walks_completions() {
    let mut window = TestWindow::open("three-chapters");
    window.type_keys(":s");
    window.press("tab");
    assert_eq!(window.words(), page_with_command_box(":s[ettings]"));
    window.press("tab");
    assert_eq!(window.words(), page_with_command_box(":s[maller]"));
}

#[test]
fn enter_runs_what_command_box_shows() {
    let mut window = TestWindow::open("three-chapters");
    window.type_keys(":q");
    assert!(window.is_open());
    window.press("enter");
    assert!(!window.is_open());
}

#[test]
fn every_command_runs_by_its_name() {
    let mut window = TestWindow::open("three-chapters");
    let first_page = window.page_lines();
    window.type_keys(":next-page");
    window.press("enter");
    let second_page = window.page_lines();
    assert_ne!(second_page, first_page);
    assert_eq!(window.words(), "a page\n");
    window.type_keys(":previous-page");
    window.press("enter");
    assert_eq!(window.page_lines(), first_page);
    window.type_keys(":end");
    window.press("enter");
    let last_page = window.page_lines();
    assert_ne!(last_page, first_page);
    window.press("j");
    assert_eq!(window.page_lines(), last_page);
    window.type_keys(":start");
    window.press("enter");
    assert_eq!(window.page_lines(), first_page);
    window.type_keys(":larger");
    window.press("enter");
    assert_ne!(window.page_lines(), first_page);
    window.type_keys(":smaller");
    window.press("enter");
    assert_eq!(window.page_lines(), first_page);
    window.type_keys(":theme");
    window.press("enter");
    assert_eq!(window.theme(), Theme::Light);
    window.type_keys(":quit");
    window.press("enter");
    assert!(!window.is_open());
}

#[test]
fn error_keeps_typed_text_and_gives_reason() {
    let mut window = TestWindow::open("three-chapters");
    window.type_keys(":qiut");
    assert_eq!(window.words(), page_with_command_box(":qiut[]"));
    window.press("enter");
    assert!(window.is_open());
    assert_eq!(
        window.words(),
        page_with_command_box(":qiut, error: no such command")
    );
}

#[test]
fn command_error_goes_away_on_next_key() {
    let mut window = TestWindow::open("three-chapters");
    let first_page = window.page_lines();
    window.type_keys(":qiut");
    window.press("enter");
    window.press("j");
    assert_eq!(window.words(), "a page\n");
    assert_ne!(window.page_lines(), first_page);
}

#[test]
fn escape_closes_command_box() {
    let mut window = TestWindow::open("three-chapters");
    window.type_keys(":quit");
    window.press("escape");
    assert!(window.is_open());
    assert_eq!(window.words(), "a page\n");
}

#[test]
fn backspace_deletes_character_and_then_closes_command_box() {
    let mut window = TestWindow::open("three-chapters");
    window.type_keys(":th");
    window.press("backspace");
    assert_eq!(window.words(), page_with_command_box(":t[heme]"));
    window.press("backspace");
    window.press("backspace");
    assert_eq!(window.words(), "a page\n");
}

#[test]
fn command_runs_in_empty_window() {
    let mut window = TestWindow::start(Start::LastBook);
    window.type_keys(":theme");
    window.press("enter");
    assert_eq!(window.theme(), Theme::Light);
}

#[test]
fn count_shows_in_corner_and_repeats_page_turn() {
    let mut turned_one_by_one = TestWindow::open("three-chapters");
    turned_one_by_one.type_keys("jjj");
    let mut window = TestWindow::open("three-chapters");
    window.press("3");
    assert_eq!(window.words(), page_with_pending_key("3"));
    window.press("j");
    assert_eq!(window.words(), "a page\n");
    assert_eq!(window.page_lines(), turned_one_by_one.page_lines());
}

#[test]
fn pending_key_shows_in_corner_until_its_second_key() {
    let mut window = TestWindow::open("three-chapters");
    let first_page = window.page_lines();
    window.type_keys("jjg");
    assert_eq!(window.words(), page_with_pending_key("g"));
    window.press("g");
    assert_eq!(window.words(), "a page\n");
    assert_eq!(window.page_lines(), first_page);
}

#[test]
fn capital_g_goes_to_book_end() {
    let mut window = TestWindow::open("three-chapters");
    window.press("G");
    let last_page = window.page_lines();
    window.press("j");
    assert_eq!(window.page_lines(), last_page);
    window.press("k");
    assert_ne!(window.page_lines(), last_page);
}

#[test]
fn escape_clears_pending_key_and_count() {
    let mut window = TestWindow::open("three-chapters");
    let first_page = window.page_lines();
    window.type_keys("12g");
    assert_eq!(window.words(), page_with_pending_key("12g"));
    window.press("escape");
    assert_eq!(window.words(), "a page\n");
    window.type_keys("jk");
    assert_eq!(window.page_lines(), first_page);
}

#[test]
fn second_key_that_fits_nothing_drops_both_keys_with_no_message() {
    let mut window = TestWindow::open("three-chapters");
    let first_page = window.page_lines();
    window.type_keys("gj");
    assert_eq!(window.words(), "a page\n");
    assert_eq!(window.page_lines(), first_page);
}

#[test]
fn typed_command_is_drawn_as_its_reference_picture() {
    let mut window = TestWindow::open("three-chapters");
    window.type_keys(":s");
    assert_matches_reference("command-in-command-box", &window.picture());
}

#[test]
fn command_error_is_drawn_as_its_reference_picture() {
    let mut window = TestWindow::open("three-chapters");
    window.type_keys(":qiut");
    window.press("enter");
    assert_matches_reference("command-error-in-command-box", &window.picture());
}

#[test]
fn count_and_pending_key_are_drawn_as_their_reference_picture() {
    let mut window = TestWindow::open("three-chapters");
    window.type_keys("12g");
    assert_matches_reference("count-and-pending-key", &window.picture());
}

#[test]
fn long_command_shows_its_end_while_typed_and_its_error_after_it() {
    let small_window = size(px(420.0), px(240.0));
    let mut window = TestWindow::open_in_window_of(small_window, "three-chapters");
    window.type_text(LONG_COMMAND);
    assert_matches_reference("long-command-in-small-window", &window.picture());
    window.press("enter");
    assert_matches_reference("long-command-error-in-small-window", &window.picture());
}

#[test]
fn command_box_stays_inside_narrow_window() {
    let mut window = TestWindow::open_in_window_of(size(px(250.0), px(500.0)), "three-chapters");
    window.type_text(":nonsense");
    assert_matches_reference("command-in-narrow-window", &window.picture());
    window.press("enter");
    assert_matches_reference("command-error-in-narrow-window", &window.picture());
}
