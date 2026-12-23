use layout::Pixels;

use super::{CommandBox, Sign, View};
use crate::command::Command;
use crate::test_session::{TestSession, test_folder};
use crate::{Key, Start, Theme};

fn type_into(command_box: &mut CommandBox, text: &str) {
    for character in text.chars() {
        assert_eq!(command_box.press(Key::Character(character)), None);
    }
}

fn opened_with(sign: Sign, text: &str) -> CommandBox {
    let mut command_box = CommandBox::default();
    command_box.open(sign);
    type_into(&mut command_box, text);
    command_box
}

#[test]
fn enter_returns_command_with_its_typed_text_and_closes() {
    let mut command_box = opened_with(Sign::Command, "next-p");
    assert!(command_box.is_taking_text());
    assert_eq!(
        command_box.press(Key::Enter),
        Some((Command::NextPage, ":next-p".to_string()))
    );
    assert!(!command_box.is_taking_text());
    assert_eq!(command_box.view(), None);
}

#[test]
fn enter_returns_search_with_its_typed_text() {
    let mut command_box = opened_with(Sign::Search, "quay");
    assert_eq!(
        command_box.press(Key::Enter),
        Some((Command::Search("quay".to_string()), "/quay".to_string()))
    );
}

#[test]
fn mistake_on_enter_shows_beside_its_typed_text() {
    let mut command_box = opened_with(Sign::Command, "qiut");
    assert_eq!(command_box.press(Key::Enter), None);
    assert!(!command_box.is_taking_text());
    assert_eq!(
        command_box.view(),
        Some(View::Error {
            typed: Some(":qiut".to_string()),
            reason: "no such command".to_string(),
        })
    );
}

#[test]
fn closed_command_box_takes_no_key() {
    let mut command_box = CommandBox::default();
    assert_eq!(command_box.press(Key::Character('q')), None);
    assert_eq!(command_box.press(Key::Enter), None);
    assert_eq!(command_box.view(), None);
}

#[test]
fn newest_shows_among_match_message_and_error() {
    let mut command_box = CommandBox::default();
    command_box.show_match("/quay".to_string(), 2, 16);
    assert_eq!(
        command_box.view(),
        Some(View::Match {
            typed: "/quay".to_string(),
            number: 2,
            count: 16,
        })
    );
    command_box.show_message("a message");
    assert_eq!(
        command_box.view(),
        Some(View::Message { words: "a message" })
    );
    command_box.show_error("a reason", None);
    assert_eq!(
        command_box.view(),
        Some(View::Error {
            typed: None,
            reason: "a reason".to_string(),
        })
    );
}

#[test]
fn clear_removes_what_shows_and_keeps_typed_text() {
    let mut command_box = CommandBox::default();
    command_box.show_error("a reason", None);
    command_box.clear();
    assert_eq!(command_box.view(), None);
    command_box.open(Sign::Command);
    type_into(&mut command_box, "th");
    command_box.clear();
    assert_eq!(
        command_box.view(),
        Some(View::Command {
            typed: ":th".to_string(),
            completion: "eme",
        })
    );
}

#[test]
fn click_removes_error_and_keeps_typed_text() {
    let mut session = TestSession::open();
    session.run("qiut");
    session.click_on_word("Harbour");
    assert_eq!(session.command_box(), "closed");
    session.press(":th");
    session.click_on_word("Harbour");
    assert_eq!(session.command_box(), ":th[eme]");
}

#[test]
fn colon_opens_command_box_with_no_completion() {
    let mut session = TestSession::open();
    session.press(":");
    assert_eq!(session.command_box(), ":[]");
}

#[test]
fn completion_is_first_name_in_alphabetical_order() {
    let mut session = TestSession::open();
    session.press(":s");
    assert_eq!(session.command_box(), ":s[earch]");
    session.press("t");
    assert_eq!(session.command_box(), ":st[art]");
}

#[test]
fn tab_walks_completions_and_comes_back_to_first() {
    let mut session = TestSession::open();
    session.press(":s");
    session.press_key(Key::Tab);
    assert_eq!(session.command_box(), ":s[ettings]");
    session.press_key(Key::Tab);
    assert_eq!(session.command_box(), ":s[maller]");
    session.press_key(Key::Tab);
    assert_eq!(session.command_box(), ":s[tart]");
    session.press_key(Key::Tab);
    assert_eq!(session.command_box(), ":s[earch]");
}

#[test]
fn tab_with_nothing_typed_walks_every_command() {
    let mut session = TestSession::open();
    session.press(":");
    let mut walked = Vec::new();
    for _ in 0..33 {
        session.press_key(Key::Tab);
        walked.push(session.command_box());
    }
    assert_eq!(
        walked,
        [
            ":[back]",
            ":[contents]",
            ":[delmarks]",
            ":[end]",
            ":[forward]",
            ":[fullscreen]",
            ":[jump]",
            ":[keys]",
            ":[larger]",
            ":[links]",
            ":[mark]",
            ":[next-chapter]",
            ":[next-match]",
            ":[next-page]",
            ":[next-table-column]",
            ":[open]",
            ":[percent]",
            ":[position]",
            ":[previous-chapter]",
            ":[previous-match]",
            ":[previous-page]",
            ":[previous-table-column]",
            ":[quit]",
            ":[recent]",
            ":[reload]",
            ":[return]",
            ":[search]",
            ":[settings]",
            ":[smaller]",
            ":[start]",
            ":[theme]",
            ":[visual]",
            ":[back]",
        ]
    );
}

#[test]
fn typed_character_starts_walk_again() {
    let mut session = TestSession::open();
    session.press(":s");
    session.press_key(Key::Tab);
    session.press_key(Key::Backspace);
    session.press("s");
    assert_eq!(session.command_box(), ":s[earch]");
}

#[test]
fn enter_runs_typed_text_with_its_completion() {
    let mut session = TestSession::open();
    session.press(":q");
    assert_eq!(session.command_box(), ":q[uit]");
    let response = session.press_key(Key::Enter);
    assert!(response.should_quit);
}

#[test]
fn enter_after_tab_runs_completion_that_tab_walked_to() {
    let mut session = TestSession::open();
    session.press("j:s");
    session.press_key(Key::Tab);
    session.press_key(Key::Tab);
    session.press_key(Key::Tab);
    assert_eq!(session.command_box(), ":s[tart]");
    session.press_key(Key::Enter);
    assert_eq!(session.command_box(), "closed");
    assert_eq!(session.text_size(), Pixels(18.0));
    assert_eq!(session.first_line(), "The Harbour");
}

#[test]
fn name_that_fits_no_command_has_no_completion_and_enter_shows_error() {
    let mut session = TestSession::open();
    session.press(":qiut");
    assert_eq!(session.command_box(), ":qiut[]");
    let response = session.press_key(Key::Enter);
    assert!(!response.should_quit);
    assert_eq!(session.command_box(), ":qiut, error: no such command");
}

#[test]
fn command_error_goes_away_on_next_key_which_also_acts() {
    let mut session = TestSession::open();
    session.press(":qiut");
    session.press_key(Key::Enter);
    session.press("j");
    assert_eq!(session.command_box(), "closed");
    assert_ne!(session.first_line(), "The Harbour");
}

#[test]
fn argument_for_command_that_takes_none_is_error() {
    let mut session = TestSession::open();
    session.press(":quit now");
    assert_eq!(session.command_box(), ":quit now[]");
    let response = session.press_key(Key::Enter);
    assert!(!response.should_quit);
    assert_eq!(
        session.command_box(),
        ":quit now, error: the command takes no argument"
    );
}

#[test]
fn enter_with_nothing_typed_closes_command_box() {
    let mut session = TestSession::open();
    session.press(":");
    session.press_key(Key::Enter);
    assert_eq!(session.command_box(), "closed");
}

#[test]
fn escape_closes_command_box_and_runs_nothing() {
    let mut session = TestSession::open();
    session.press(":quit");
    let response = session.press_key(Key::Escape);
    assert!(!response.should_quit);
    assert_eq!(session.command_box(), "closed");
}

#[test]
fn backspace_deletes_character_and_then_closes_command_box() {
    let mut session = TestSession::open();
    session.press(":th");
    session.press_key(Key::Backspace);
    assert_eq!(session.command_box(), ":t[heme]");
    session.press_key(Key::Backspace);
    assert_eq!(session.command_box(), ":[]");
    session.press_key(Key::Backspace);
    assert_eq!(session.command_box(), "closed");
}

#[test]
fn normal_mode_keys_are_text_in_command_box() {
    let mut session = TestSession::open();
    session.press(":jq5");
    assert_eq!(session.command_box(), ":jq5[]");
    assert_eq!(session.first_line(), "The Harbour");
    assert_eq!(session.pending_key_and_count(), None);
}

#[test]
fn command_box_works_in_empty_window() {
    let data_folder = test_folder::empty();
    let mut session = TestSession::start(Start::LastBook, &data_folder);
    for key in [
        Key::Character(':'),
        Key::Character('t'),
        Key::Enter,
        Key::Character(':'),
        Key::Character('e'),
        Key::Enter,
    ] {
        session.press_key(key);
    }
    assert_eq!(session.view().settings.theme, Theme::Light);
    assert!(session.view().command_box.is_none());
}

#[test]
fn error_goes_away_on_next_key_and_empty_window_stays() {
    let data_folder = test_folder::empty();
    let missing = data_folder.join("missing.epub");
    let mut session = TestSession::start(Start::Path(missing), &data_folder);
    let response = session.press_key(Key::Character('j'));
    assert!(!response.should_quit);
    assert_eq!(session.command_box(), "closed");
    assert!(session.view().empty_window_hints.is_some());
}
