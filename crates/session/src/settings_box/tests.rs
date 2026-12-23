use std::time::Duration;

use layout::Pixels;

use super::View;
use crate::test_session::{
    TestSession, WINDOW, config_file_text, test_book, test_folder, write_config_file,
};
use crate::{Event, Key, Start, WindowSize, boxes};

const SHORTER_THAN_WAIT_BEFORE_WRITE: Duration = Duration::from_millis(900);
const REMAINING_WAIT_BEFORE_WRITE: Duration = Duration::from_millis(100);
const BROKEN_CONFIG_FILE: &str = "column_width = 50\nreading_font = \"Inter\n";

fn settings_box(session: &TestSession) -> Option<View> {
    match session.view().shown_box? {
        boxes::View::Settings(settings_box) => Some(settings_box),
        _ => None,
    }
}

fn shown_line(session: &TestSession) -> String {
    let settings_box = settings_box(session).unwrap();
    let line = &settings_box.lines[0];
    let choices: Vec<String> = line
        .choices
        .iter()
        .map(|choice| match choice.is_chosen {
            true => format!("[{}]", choice.name),
            false => choice.name.clone(),
        })
        .collect();
    format!("{}: {}", line.name, choices.join(" "))
}

fn specimen_words(session: &TestSession) -> String {
    let specimen = settings_box(session).unwrap().specimen;
    let words: Vec<&str> = specimen
        .lines
        .iter()
        .flat_map(|line| &line.words)
        .map(|word| word.text.as_str())
        .collect();
    words.join(" ")
}

fn specimen_text_size(session: &TestSession) -> Pixels {
    let specimen = settings_box(session).unwrap().specimen;
    let last_line = specimen.lines.last().unwrap();
    last_line.words[0].style.size
}

fn empty_window() -> TestSession {
    let mut session = TestSession::start(Start::LastBook, &test_folder::empty());
    session.send(Event::Resized(WINDOW));
    session
}

#[test]
fn s_and_settings_command_open_box_and_escape_closes_it() {
    let mut session = TestSession::open();
    let page = session.lines();
    session.press("s");
    assert_eq!(shown_line(&session), "Size: 14 16 [18] 20 22");
    session.press_key(Key::Escape);
    assert_eq!(settings_box(&session), None);
    assert_eq!(session.lines(), page);
    session.run("settings");
    assert_eq!(shown_line(&session), "Size: 14 16 [18] 20 22");
}

#[test]
fn h_and_l_take_previous_and_next_number_with_count_and_stop_at_ends() {
    let mut session = TestSession::open();
    session.press("sl");
    assert_eq!(shown_line(&session), "Size: 16 18 [20] 22 24");
    session.press("hh");
    assert_eq!(shown_line(&session), "Size: 12 14 [16] 18 20");
    session.press("5l");
    assert_eq!(shown_line(&session), "Size: 22 24 [26] 28 30");
    session.press("99h");
    assert_eq!(shown_line(&session), "Size: [10] 12 14 16 18");
    session.press("h");
    assert_eq!(shown_line(&session), "Size: [10] 12 14 16 18");
    session.press("99l");
    assert_eq!(shown_line(&session), "Size: 32 34 36 38 [40]");
}

#[test]
fn specimen_and_page_follow_each_key_and_change_stays_after_escape() {
    let mut session = TestSession::open();
    session.press("s");
    let page_before = session.view().page;
    let specimen_before = settings_box(&session).unwrap().specimen;
    session.press("l");
    assert_eq!(specimen_text_size(&session), Pixels(20.0));
    assert!(settings_box(&session).unwrap().specimen != specimen_before);
    assert!(session.view().page != page_before);
    session.press_key(Key::Escape);
    assert_eq!(session.view().settings.text_size, Pixels(20.0));
    assert_eq!(session.text_size(), Pixels(20.0));
}

#[test]
fn specimen_holds_text_of_page_behind_box_at_every_text_size() {
    let mut session = TestSession::open();
    session.press("jj");
    let page_words = session.lines().join(" ");
    let first_words: String = page_words.chars().take(60).collect();
    session.press("s");
    for keys in ["", "99h", "99l"] {
        session.press(keys);
        let words = specimen_words(&session).replace('-', "");
        assert!(
            words
                .replace(' ', "")
                .starts_with(&first_words.replace(['-', ' '], "")),
            "{words}"
        );
    }
}

#[test]
fn specimen_starts_at_its_top_left_corner_in_every_place() {
    for book in ["three-chapters", "page-structure", "borders-and-grounds"] {
        let mut session = TestSession::open_book(book);
        for _ in 0..4 {
            session.press("s");
            let specimen = settings_box(&session).unwrap().specimen;
            let top = specimen
                .lines
                .iter()
                .map(|line| line.top.0)
                .fold(f32::INFINITY, f32::min);
            assert_eq!(top, 0.0, "{book}");
            session.press_key(Key::Escape);
            session.press("j");
        }
    }
}

#[test]
fn empty_window_shows_built_in_text() {
    let mut session = empty_window();
    session.press("s");
    assert!(specimen_words(&session).starts_with("The keeper climbed the stairs"));
    session.press("l");
    assert_eq!(specimen_text_size(&session), Pixels(20.0));
    assert_eq!(shown_line(&session), "Size: 16 18 [20] 22 24");
}

#[test]
fn specimen_of_page_that_is_table_holds_text_of_its_cells() {
    let mut session = TestSession::open_book("table-cells");
    let first_word = session.view().page.unwrap().lines[0].words[0].text.clone();
    session.press("s");
    assert!(specimen_words(&session).starts_with(first_word.as_str()));
}

#[test]
fn page_with_no_text_shows_built_in_text() {
    let mut session = TestSession::open_book("svg-pictures");
    session.press("G");
    assert!(session.view().page.unwrap().pictures().next().is_some());
    session.press("s");
    assert!(specimen_words(&session).starts_with("The keeper climbed the stairs"));
}

#[test]
fn box_and_specimen_get_narrower_with_window() {
    let mut session = TestSession::open();
    session.press("s");
    let specimen_right = |session: &TestSession| {
        let specimen = settings_box(session).unwrap().specimen;
        let words = specimen.lines.iter().flat_map(|line| &line.words);
        words.fold(0.0, |right: f32, word| {
            right.max((word.left + word.width).0)
        })
    };
    assert_eq!(settings_box(&session).unwrap().width, Pixels(560.0));
    assert!(specimen_right(&session) <= 410.5);
    session.send(Event::Resized(WindowSize {
        width: Pixels(400.0),
        ..WINDOW
    }));
    assert_eq!(settings_box(&session).unwrap().width, Pixels(352.0));
    assert!(specimen_right(&session) <= 202.5);
    session.send(Event::Resized(WindowSize {
        width: Pixels(20.0),
        ..WINDOW
    }));
    assert_eq!(settings_box(&session).unwrap().width, Pixels(0.0));
}

#[test]
fn change_is_saved_in_config_file_second_after_last_key() {
    let data_folder = test_folder::empty();
    write_config_file(&data_folder, "column_width = 50 # narrow\n");
    let mut session = TestSession::start(
        Start::Path(test_book::zipped("three-chapters")),
        &data_folder,
    );
    session.send(Event::Resized(WINDOW));
    let saved_text = || config_file_text(&data_folder).unwrap();
    session.press("sl");
    session.wait(SHORTER_THAN_WAIT_BEFORE_WRITE);
    session.press("l");
    session.wait(SHORTER_THAN_WAIT_BEFORE_WRITE);
    assert_eq!(saved_text(), "column_width = 50 # narrow\n");
    session.wait(REMAINING_WAIT_BEFORE_WRITE);
    assert_eq!(saved_text(), "column_width = 50 # narrow\ntext_size = 22\n");
    assert_eq!(session.wake_at, None);
}

#[test]
fn change_is_saved_on_quit_and_before_reload() {
    let mut session = TestSession::open();
    session.press("sl");
    session.press_key(Key::Escape);
    session.run("reload");
    assert_eq!(session.view().settings.text_size, Pixels(20.0));
    session.press("+q");
    assert_eq!(
        config_file_text(&session.data_folder).unwrap(),
        "text_size = 22\n"
    );
    assert_eq!(
        session.start_again().view().settings.text_size,
        Pixels(22.0)
    );
}

#[test]
fn session_writes_no_config_file_until_setting_changes() {
    let mut session = TestSession::open();
    session.press("sj");
    session.press_key(Key::Escape);
    session.press("jq");
    assert_eq!(config_file_text(&session.data_folder), None);
}

#[test]
fn wrong_value_of_another_setting_does_not_stop_save() {
    let data_folder = test_folder::empty();
    let wrong_value = "column_width = 99999999999999999999\n";
    write_config_file(&data_folder, wrong_value);
    let mut session = TestSession::start(
        Start::Path(test_book::zipped("three-chapters")),
        &data_folder,
    );
    session.send(Event::Resized(WINDOW));
    session.press("sl");
    session.press_key(Key::Escape);
    session.press("q");
    assert_eq!(
        config_file_text(&data_folder).unwrap(),
        format!("{wrong_value}text_size = 20\n")
    );
    assert_eq!(
        session.start_again().view().settings.text_size,
        Pixels(20.0)
    );
}

#[test]
fn broken_config_file_is_tried_once_for_each_change_and_never_touched() {
    let data_folder = test_folder::empty();
    write_config_file(&data_folder, BROKEN_CONFIG_FILE);
    let mut session = TestSession::start(Start::LastBook, &data_folder);
    session.send(Event::Resized(WINDOW));
    session.press("sl");
    assert!(session.wake_at.is_some());
    session.wait_for_saving();
    assert_eq!(session.wake_at, None);
    session.press("l");
    assert!(session.wake_at.is_some());
    write_config_file(&data_folder, "column_width = 50\n");
    session.wait_for_saving();
    assert_eq!(
        config_file_text(&data_folder).unwrap(),
        "column_width = 50\ntext_size = 22\n"
    );
}
