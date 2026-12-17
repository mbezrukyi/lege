use layout::Pixels;

use crate::test_session::{TestSession, WINDOW, test_folder};
use crate::{Event, Key, Start, Theme};

#[test]
fn q_and_a_closed_window_ask_to_quit() {
    let mut session = TestSession::open();
    assert!(!session.send(Event::Key(Key::Character('j'))).should_quit);
    assert!(session.send(Event::Key(Key::Character('q'))).should_quit);
    assert!(session.send(Event::CloseRequested).should_quit);
}

#[test]
fn the_theme_switches_in_the_empty_window_and_q_quits_and_saves_it() {
    let data_folder = test_folder::empty();
    let mut session = TestSession::start(Start::LastBook, &data_folder);
    session.send(Event::Resized(WINDOW));
    session.press_control('r');
    assert_eq!(session.view().theme, Theme::Light);
    let response = session.press_key(Key::Character('q'));
    assert!(response.should_quit);
    let started_again = TestSession::start(Start::LastBook, &data_folder);
    assert_eq!(started_again.view().theme, Theme::Light);
}

#[test]
fn the_names_of_the_commands_are_in_alphabetical_order() {
    let names: Vec<&str> = crate::command::COMMANDS_IN_ALPHABETICAL_ORDER
        .iter()
        .map(|named| named.name)
        .collect();
    assert!(names.is_sorted(), "{names:?}");
}

#[test]
fn every_command_runs_by_its_one_name() {
    let mut session = TestSession::open();
    let run = |session: &mut TestSession, name: &str| {
        session.press(":");
        session.press(name);
        session.press_key(Key::Enter)
    };
    run(&mut session, "next-page");
    let second_page = session.first_line();
    assert_ne!(second_page, "The Harbour");
    run(&mut session, "previous-page");
    assert_eq!(session.first_line(), "The Harbour");
    run(&mut session, "end");
    let last_page = session.first_line();
    session.press("j");
    assert_eq!(session.first_line(), last_page);
    run(&mut session, "start");
    assert_eq!(session.first_line(), "The Harbour");
    run(&mut session, "larger");
    assert_eq!(session.text_size(), Pixels(20.0));
    run(&mut session, "smaller");
    assert_eq!(session.text_size(), Pixels(18.0));
    run(&mut session, "theme");
    assert_eq!(session.view().theme, Theme::Light);
    assert!(run(&mut session, "quit").should_quit);
}

#[test]
fn delmarks_deletes_the_marks_it_names() {
    let mut session = TestSession::open();
    session.press("mambmcmd");
    assert_eq!(session.marks(), "abcd");
    session.run("delmarks a c");
    assert_eq!(session.command_box(), "closed");
    assert_eq!(session.marks(), "bd");
    session.run("delmarks bz");
    assert_eq!(session.marks(), "d");
    session.press("'a");
    assert_eq!(session.command_box(), "'a, error: mark not set");
}

#[test]
fn the_commands_that_move_through_the_book_run_by_their_names() {
    let mut session = TestSession::open();
    session.run("next-chapter");
    assert_eq!(session.first_line(), "The Crossing");
    session.run("next-chapter");
    session.run("previous-chapter");
    assert_eq!(session.first_line(), "The Crossing");
    session.run("mark c");
    session.run("start");
    session.run("back");
    assert_eq!(session.first_line(), "The Crossing");
    session.run("forward");
    assert_eq!(session.first_line(), "The Harbour");
    session.run("return");
    assert_eq!(session.first_line(), "The Crossing");
    session.run("percent 100");
    assert_eq!(session.chapter(), 2);
    session.run("jump c");
    assert_eq!(session.first_line(), "The Crossing");
    session.run("delmarks c");
    assert_eq!(session.marks(), "");
}

#[test]
fn a_wrong_argument_of_a_command_is_an_error_that_keeps_the_typed_text() {
    let mut session = TestSession::open();
    for (command, error) in [
        (
            "percent",
            ":percent, error: a percent is a number from 0 to 100",
        ),
        (
            "percent 101",
            ":percent 101, error: a percent is a number from 0 to 100",
        ),
        (
            "percent half",
            ":percent half, error: a percent is a number from 0 to 100",
        ),
        ("mark", ":mark, error: a mark is a letter from a to z"),
        ("mark A", ":mark A, error: a mark is a letter from a to z"),
        ("mark ab", ":mark ab, error: a mark is a letter from a to z"),
        ("jump 1", ":jump 1, error: a mark is a letter from a to z"),
        (
            "delmarks",
            ":delmarks, error: a mark is a letter from a to z",
        ),
        (
            "delmarks a B",
            ":delmarks a B, error: a mark is a letter from a to z",
        ),
        ("back 2", ":back 2, error: the command takes no argument"),
    ] {
        session.run(command);
        assert_eq!(session.command_box(), error);
    }
    assert_eq!(session.first_line(), "The Harbour");
}

#[test]
fn capital_f_and_the_fullscreen_command_ask_to_toggle_fullscreen() {
    let mut session = TestSession::open();
    assert!(
        !session
            .press_key(Key::Character('j'))
            .should_toggle_fullscreen
    );
    assert!(
        session
            .press_key(Key::Character('F'))
            .should_toggle_fullscreen
    );
    assert!(session.run("fullscreen").should_toggle_fullscreen);
}
