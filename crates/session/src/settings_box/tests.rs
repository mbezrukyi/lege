use std::time::Duration;

use laid_out_book::SharedPage;
use layout::{CharacterWidths, LineHeights, LineSpacing, Pixels, Typeface};

use super::{KEYS_OF_BOX, LineToMark, Mark, SpecimenView, Tab, View};
use crate::box_mode::bindings_of;
use crate::config::{FontFamily, PictureBrightness};
use crate::pending_keys::Binding;
use crate::test_session::{
    FONT_OF_BOOK, TestSession, WINDOW, config_file_text, test_book, test_folder, write_config_file,
};
use crate::{Event, InterfaceScale, Key, Start, Theme, WindowSize, boxes};

const SHORTER_THAN_WAIT_BEFORE_WRITE: Duration = Duration::from_millis(900);
const REMAINING_WAIT_BEFORE_WRITE: Duration = Duration::from_millis(100);
const FONTS_WITH_THAT_OF_BOOK: &str = "Font: [the book’s] FreeSerif Literata Noto Serif";
const CODE_FONTS_WITH_THAT_OF_BOOK: &str =
    "Code font: [the book’s] free mono JetBrains Mono Liberation Mono";
const BROKEN_CONFIG_FILE: &str = "column_width = 50\nreading_font = \"Inter\n";

fn settings_box(session: &TestSession) -> Option<View> {
    match session.view().shown_box? {
        boxes::View::Settings(settings_box) => Some(settings_box),
        _ => None,
    }
}

fn shown_row(session: &TestSession) -> String {
    let settings_box = settings_box(session).unwrap();
    let row = settings_box.rows.iter().find(|row| row.is_selected);
    let row = row.unwrap();
    let choices: Vec<String> = row
        .book_choice
        .iter()
        .chain(&row.choices)
        .map(|choice| match choice.is_chosen {
            true => format!("[{}]", choice.name),
            false => choice.name.clone(),
        })
        .collect();
    format!("{}: {}", row.name, choices.join(" "))
}

fn row_names(session: &TestSession) -> Vec<&'static str> {
    let rows = settings_box(session).unwrap().rows;
    rows.iter().map(|row| row.name).collect()
}

fn selected_after(session: &mut TestSession, keys: &str) -> &'static str {
    session.press(keys);
    let rows = settings_box(session).unwrap().rows;
    rows.iter().find(|row| row.is_selected).unwrap().name
}

fn session_with_config_file(text: &str) -> TestSession {
    let data_folder = test_folder::empty();
    write_config_file(&data_folder, text);
    let book = Start::Path(test_book::zipped("three-chapters"));
    let mut session = TestSession::start(book, &data_folder);
    session.send(Event::Resized(WINDOW));
    session
}

fn small_window(session: &TestSession) -> (SharedPage, Mark, String) {
    match settings_box(session).unwrap().specimen {
        SpecimenView::SmallWindow {
            page,
            window_size,
            mark,
            label,
        } => {
            assert_eq!(window_size, WINDOW);
            (page, mark, label)
        }
        SpecimenView::Text { .. } | SpecimenView::Picture(_) | SpecimenView::Interface { .. } => {
            panic!("there is no small window")
        }
    }
}

fn specimen_page(session: &TestSession) -> SharedPage {
    let specimen = settings_box(session).unwrap().specimen;
    specimen.page().unwrap().clone()
}

fn specimen_words(session: &TestSession) -> String {
    let specimen = specimen_page(session);
    let words: Vec<&str> = specimen
        .lines
        .iter()
        .flat_map(|line| &line.words)
        .map(|word| word.text.as_str())
        .collect();
    words.join(" ")
}

fn specimen_right(session: &TestSession) -> f32 {
    let specimen = specimen_page(session);
    let words = specimen.lines.iter().flat_map(|line| &line.words);
    words.fold(0.0, |right: f32, word| {
        right.max((word.left + word.width).0)
    })
}

fn specimen_text_size(session: &TestSession) -> Pixels {
    let specimen = specimen_page(session);
    let last_line = specimen.lines.last().unwrap();
    last_line.words[0].style.size
}

fn press_tab(session: &mut TestSession, count: usize) {
    session.press(&count.to_string());
    session.press_key(Key::Tab);
}

fn open_page_tab(session: &mut TestSession) {
    session.press("s");
    press_tab(session, 2);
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
    session.press("sj");
    assert_eq!(shown_row(&session), "Size: 14 16 [18] 20 22");
    session.press_key(Key::Escape);
    assert_eq!(settings_box(&session), None);
    assert_eq!(session.lines(), page);
    session.run("settings");
    session.press("j");
    assert_eq!(shown_row(&session), "Size: 14 16 [18] 20 22");
}

#[test]
fn h_and_l_take_previous_and_next_number_with_count_and_stop_at_ends() {
    let mut session = TestSession::open();
    session.press("sjl");
    assert_eq!(shown_row(&session), "Size: 16 18 [20] 22 24");
    session.press("hh");
    assert_eq!(shown_row(&session), "Size: 12 14 [16] 18 20");
    session.press("5l");
    assert_eq!(shown_row(&session), "Size: 22 24 [26] 28 30");
    session.press("99h");
    assert_eq!(shown_row(&session), "Size: [10] 12 14 16 18");
    session.press("h");
    assert_eq!(shown_row(&session), "Size: [10] 12 14 16 18");
    session.press("99l");
    assert_eq!(shown_row(&session), "Size: 32 34 36 38 [40]");
}

#[test]
fn specimen_and_page_follow_each_key_and_change_stays_after_escape() {
    let mut session = TestSession::open();
    session.press("sj");
    let page_before = session.view().page;
    let specimen_before = specimen_page(&session);
    session.press("l");
    assert_eq!(specimen_text_size(&session), Pixels(20.0));
    assert!(specimen_page(&session) != specimen_before);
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
    session.press("sj");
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
            let specimen = specimen_page(&session);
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
    session.press("sj");
    assert!(specimen_words(&session).starts_with("The keeper climbed the stairs"));
    session.press("l");
    assert_eq!(specimen_text_size(&session), Pixels(20.0));
    assert_eq!(shown_row(&session), "Size: 16 18 [20] 22 24");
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
fn box_and_specimen_get_narrower_with_window_down_to_narrowest_width() {
    let mut session = TestSession::open();
    session.press("s");
    assert_eq!(settings_box(&session).unwrap().width, Pixels(560.0));
    assert!(specimen_right(&session) <= 410.5);
    session.send(Event::Resized(WindowSize {
        width: Pixels(440.0),
        ..WINDOW
    }));
    assert_eq!(settings_box(&session).unwrap().width, Pixels(392.0));
    assert!(specimen_right(&session) <= 242.5);
    session.send(Event::Resized(WindowSize {
        width: Pixels(20.0),
        ..WINDOW
    }));
    assert_eq!(settings_box(&session).unwrap().width, Pixels(372.0));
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
    session.press("sjl");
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
    session.press("sjl");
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
    session.press("sjl");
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
    session.press("sjl");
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

#[test]
fn tab_opens_next_tab_and_goes_round_with_count() {
    let mut session = TestSession::open();
    session.press("s");
    let open_tab = |session: &TestSession| settings_box(session).unwrap().open_tab;
    assert_eq!(open_tab(&session), Tab::Letters);
    assert_eq!(row_names(&session), ["Font", "Size", "Code font"]);
    session.press_key(Key::Tab);
    assert_eq!(open_tab(&session), Tab::Lines);
    assert_eq!(row_names(&session), ["Spacing", "Alignment", "Long words"]);
    session.press_key(Key::Tab);
    assert_eq!(open_tab(&session), Tab::Page);
    assert_eq!(
        row_names(&session),
        ["Width", "Margin", "Theme", "Pictures"]
    );
    assert_eq!(shown_row(&session), "Width: 64 65 [66] 67 68");
    session.press("j");
    session.press_key(Key::Tab);
    assert_eq!(open_tab(&session), Tab::Interface);
    assert_eq!(row_names(&session), ["Font", "Scale"]);
    session.press_key(Key::Tab);
    assert_eq!(open_tab(&session), Tab::Letters);
    assert_eq!(shown_row(&session), FONTS_WITH_THAT_OF_BOOK);
    press_tab(&mut session, 6);
    assert_eq!(open_tab(&session), Tab::Page);
    press_tab(&mut session, 4);
    assert_eq!(open_tab(&session), Tab::Page);
}

#[test]
fn keys_of_lists_go_between_rows_with_counts() {
    let mut session = TestSession::open();
    session.press("s");
    assert_eq!(selected_after(&mut session, "j"), "Size");
    press_tab(&mut session, 2);
    assert_eq!(selected_after(&mut session, "j"), "Margin");
    assert_eq!(selected_after(&mut session, "k"), "Width");
    assert_eq!(selected_after(&mut session, "3j"), "Pictures");
    assert_eq!(selected_after(&mut session, "j"), "Pictures");
    assert_eq!(selected_after(&mut session, "9k"), "Width");
    assert_eq!(selected_after(&mut session, "G"), "Pictures");
    assert_eq!(selected_after(&mut session, "gg"), "Width");
    session.press_key(Key::Control('d'));
    assert_eq!(selected_after(&mut session, ""), "Theme");
    session.press_key(Key::Control('u'));
    assert_eq!(selected_after(&mut session, ""), "Width");
}

#[test]
fn width_margin_and_theme_change_and_stop_at_their_ends() {
    let mut session = TestSession::open();
    open_page_tab(&mut session);
    let page_before = session.view().page;
    session.press("5h");
    assert_eq!(shown_row(&session), "Width: 59 60 [61] 62 63");
    assert!(session.view().page != page_before);
    session.press("999l");
    assert_eq!(shown_row(&session), "Width: 196 197 198 199 [200]");
    session.press("999h");
    assert_eq!(shown_row(&session), "Width: [20] 21 22 23 24");
    session.press("j3l");
    assert_eq!(shown_row(&session), "Margin: 3 4 [5] 6 7");
    session.press("99l");
    assert_eq!(shown_row(&session), "Margin: 6 7 8 9 [10]");
    session.press("99h");
    assert_eq!(shown_row(&session), "Margin: [0] 1 2 3 4");
    session.press("jh");
    assert_eq!(shown_row(&session), "Theme: [dark] light");
    session.press("l");
    assert_eq!(shown_row(&session), "Theme: dark [light]");
    session.press("l");
    assert_eq!(shown_row(&session), "Theme: dark [light]");
    let settings = session.view().settings;
    assert_eq!(settings.column_width, CharacterWidths(20));
    assert_eq!(settings.vertical_margin, LineHeights(0.0));
    assert_eq!(settings.theme, Theme::Light);
}

#[test]
fn dd_puts_selected_setting_back_and_takes_its_line_out_of_config_file() {
    let mut session = session_with_config_file(
        "theme = \"light\"\n# narrow\ncolumn_width = 50\nvertical_margin = 4\ntext_size = 24\n",
    );
    open_page_tab(&mut session);
    session.press("dd");
    assert_eq!(shown_row(&session), "Width: 64 65 [66] 67 68");
    session.wait_for_saving();
    let saved_text = |session: &TestSession| config_file_text(&session.data_folder).unwrap();
    assert_eq!(
        saved_text(&session),
        "theme = \"light\"\n# narrow\nvertical_margin = 4\ntext_size = 24\n"
    );
    session.press("jddjdd");
    assert_eq!(shown_row(&session), "Theme: [dark] light");
    press_tab(&mut session, 2);
    session.press("jdd");
    assert_eq!(shown_row(&session), "Size: 14 16 [18] 20 22");
    session.wait_for_saving();
    assert_eq!(saved_text(&session), "# narrow\n");
}

#[test]
fn dd_takes_out_line_that_holds_default_or_wrong_value() {
    for line in ["column_width = 66\n", "column_width = 500\n"] {
        let mut session = session_with_config_file(&format!("{line}vertical_margin = 4\n"));
        open_page_tab(&mut session);
        session.press("dd");
        session.wait_for_saving();
        assert_eq!(
            config_file_text(&session.data_folder).unwrap(),
            "vertical_margin = 4\n"
        );
        assert_eq!(session.wake_at, None);
    }
}

#[test]
fn dd_on_untouched_setting_creates_no_config_file() {
    let mut session = TestSession::open();
    session.press("sjdd");
    session.wait_for_saving();
    assert_eq!(config_file_text(&session.data_folder), None);
}

#[test]
fn width_and_margin_show_small_window_with_page_behind_box() {
    let mut session = TestSession::open();
    open_page_tab(&mut session);
    for keys in ["", "9h", "9l"] {
        session.press(keys);
        let (page, mark, label) = small_window(&session);
        assert!(session.view().page.unwrap() == page);
        let Mark::Column(sides) = mark else {
            panic!("the column is not marked");
        };
        let words = page.lines.iter().flat_map(|line| &line.words);
        assert_eq!(page.lines[0].words[0].left, sides.start);
        assert!(
            words.fold(0.0, |right: f32, word| right
                .max(word.left.0 + word.width.0))
                <= sides.end.0 + 0.5
        );
        assert_eq!(sides.start, WINDOW.width - sides.end);
        assert_eq!(label, session.view().settings.column_width.0.to_string());
    }
    session.press("j");
    for keys in ["", "2h", "4l"] {
        session.press(keys);
        let (page, mark, label) = small_window(&session);
        assert!(session.view().page.unwrap() == page);
        let Mark::MarginsAround(text) = mark else {
            panic!("the margins are not marked");
        };
        let last_line = page.lines.last().unwrap();
        assert!(page.lines[0].top >= text.start);
        assert!(last_line.top + last_line.height <= text.end + Pixels(0.5));
        assert_eq!(label, session.view().settings.vertical_margin.0.to_string());
    }
    session.press("j");
    let specimen = settings_box(&session).unwrap().specimen;
    assert!(matches!(specimen, SpecimenView::Text { .. }));
}

#[test]
fn small_window_in_empty_window_shows_built_in_text_in_column() {
    let mut session = empty_window();
    open_page_tab(&mut session);
    session.press("40h");
    let (page, mark, label) = small_window(&session);
    assert_eq!(page.lines[0].words[0].text, "The");
    let Mark::Column(sides) = mark else {
        panic!("the column is not marked");
    };
    assert_eq!(page.lines[0].words[0].left, sides.start);
    assert_eq!(label, "26");
}

#[test]
fn small_window_follows_new_window_size() {
    let mut session = TestSession::open();
    open_page_tab(&mut session);
    let narrower = WindowSize {
        width: Pixels(500.0),
        ..WINDOW
    };
    session.send(Event::Resized(narrower));
    let SpecimenView::SmallWindow {
        page, window_size, ..
    } = settings_box(&session).unwrap().specimen
    else {
        panic!("the specimen shows text");
    };
    assert_eq!(window_size, narrower);
    assert!(session.view().page.unwrap() == page);
}

fn shown_picture(session: &TestSession) -> Option<String> {
    match settings_box(session).unwrap().specimen {
        SpecimenView::Picture(file) => file.href.0.rsplit('/').next().map(str::to_string),
        SpecimenView::Text { .. }
        | SpecimenView::SmallWindow { .. }
        | SpecimenView::Interface { .. } => None,
    }
}

#[test]
fn pictures_are_dimmed_or_full_and_saved() {
    let mut session = TestSession::open_book("code-tables-pictures");
    open_page_tab(&mut session);
    session.press("G");
    assert_eq!(shown_row(&session), "Pictures: [dimmed] full");
    session.press("ll");
    assert_eq!(shown_row(&session), "Pictures: dimmed [full]");
    session.wait_for_saving();
    assert_eq!(
        config_file_text(&session.data_folder).unwrap(),
        "pictures = \"full\"\n"
    );
    let settings = session.start_again().view().settings;
    assert_eq!(settings.pictures, PictureBrightness::Full);
    session.press("dd");
    assert_eq!(shown_row(&session), "Pictures: [dimmed] full");
    session.wait_for_saving();
    assert_eq!(config_file_text(&session.data_folder).unwrap(), "");
}

#[test]
fn specimen_shows_picture_of_book_only_while_pictures_is_selected() {
    let mut session = TestSession::open_book("code-tables-pictures");
    open_page_tab(&mut session);
    session.press("G");
    assert_eq!(shown_picture(&session), Some("lighthouse.png".to_string()));
    session.send(Event::Resized(WindowSize {
        width: Pixels(500.0),
        ..WINDOW
    }));
    assert_eq!(shown_picture(&session), Some("lighthouse.png".to_string()));
    session.press("k");
    assert_eq!(shown_picture(&session), None);
    assert!(specimen_words(&session).starts_with("The Harbour in Pictures"));
}

#[test]
fn pictures_shows_picture_on_page_with_no_text() {
    let mut session = TestSession::open_book("svg-pictures");
    session.press("G");
    open_page_tab(&mut session);
    session.press("G");
    assert_eq!(shown_picture(&session), Some("signal-flag.svg".to_string()));
}

#[test]
fn pictures_shows_text_when_book_has_no_picture_or_window_is_empty() {
    let mut with_book = TestSession::open();
    with_book.press("s");
    let words = specimen_words(&with_book);
    let mut empty = empty_window();
    empty.press("s");
    let built_in_words = specimen_words(&empty);
    for (mut session, words) in [(with_book, words), (empty, built_in_words)] {
        press_tab(&mut session, 2);
        session.press("G");
        assert_eq!(shown_row(&session), "Pictures: [dimmed] full");
        assert_eq!(specimen_words(&session), words);
    }
}

fn open_lines_tab(session: &mut TestSession) {
    session.press("s");
    session.press_key(Key::Tab);
}

fn usual_lines_to_mark(session: &TestSession) -> Vec<LineToMark> {
    match settings_box(session).unwrap().specimen {
        SpecimenView::Text { lines_to_mark, .. } => lines_to_mark
            .into_iter()
            .filter(|line| line.has_usual_spacing)
            .collect(),
        SpecimenView::SmallWindow { .. }
        | SpecimenView::Picture(_)
        | SpecimenView::Interface { .. } => Vec::new(),
    }
}

fn line_tops(session: &TestSession) -> Vec<Pixels> {
    let page = session.view().page.unwrap();
    page.lines.iter().map(|line| line.top).collect()
}

fn labelled_line_height(session: &TestSession) -> (String, f32) {
    let line = usual_lines_to_mark(session).remove(0);
    let height = line.heights.end - line.heights.start;
    (line.label, height.0.round())
}

#[test]
fn spacing_goes_from_book_to_nearest_number_and_back_and_is_saved() {
    let mut session = TestSession::open_book("line-heights");
    open_lines_tab(&mut session);
    let saved_text = |session: &TestSession| config_file_text(&session.data_folder).unwrap();
    let tops_in_book = line_tops(&session);
    assert_eq!(
        shown_row(&session),
        "Spacing: [the book’s] 1.1 1.15 1.2 1.25 1.3"
    );
    assert_eq!(labelled_line_height(&session), ("1.2".to_string(), 22.0));
    session.press("l");
    assert_eq!(
        shown_row(&session),
        "Spacing: the book’s 1.1 1.15 [1.2] 1.25 1.3"
    );
    let tops_with_nearest = line_tops(&session);
    assert_eq!(tops_with_nearest.len(), tops_in_book.len());
    for (top, top_in_book) in tops_with_nearest.into_iter().zip(&tops_in_book) {
        assert!((top - *top_in_book).0.abs() < 0.01);
    }
    session.press("5l");
    assert_eq!(
        shown_row(&session),
        "Spacing: the book’s 1.35 1.4 [1.45] 1.5 1.55"
    );
    assert_eq!(labelled_line_height(&session), ("1.45".to_string(), 26.0));
    assert!(line_tops(&session) != tops_in_book);
    session.wait_for_saving();
    assert_eq!(saved_text(&session), "line_spacing = 1.45\n");
    let settings = session.start_again().view().settings;
    assert_eq!(settings.line_spacing, LineSpacing::InEveryBook(1.45));
    session.press("99h");
    assert_eq!(
        shown_row(&session),
        "Spacing: [the book’s] 1.1 1.15 1.2 1.25 1.3"
    );
    assert_eq!(line_tops(&session), tops_in_book);
    session.wait_for_saving();
    assert_eq!(saved_text(&session), "");
}

#[test]
fn spacing_of_book_that_sets_none_is_default_one() {
    let mut session = empty_window();
    open_lines_tab(&mut session);
    assert_eq!(
        shown_row(&session),
        "Spacing: [the book’s] 1.35 1.4 1.45 1.5 1.55"
    );
    assert_eq!(labelled_line_height(&session).0, "1.45");
    session.press("ldd");
    assert_eq!(
        shown_row(&session),
        "Spacing: [the book’s] 1.35 1.4 1.45 1.5 1.55"
    );
}

#[test]
fn lines_are_marked_only_while_spacing_is_selected() {
    let mut session = TestSession::open();
    session.press("s");
    assert_eq!(usual_lines_to_mark(&session), []);
    session.press_key(Key::Tab);
    assert!(!usual_lines_to_mark(&session).is_empty());
}

#[test]
fn alignment_and_long_words_change_page_and_specimen_and_are_saved() {
    let mut session = TestSession::open_book("alignments");
    open_lines_tab(&mut session);
    assert_eq!(row_names(&session), ["Spacing", "Alignment", "Long words"]);
    session.press("j");
    let look_of = |session: &TestSession| {
        let page = session.view().page.unwrap();
        (page.lines.clone(), specimen_page(session).lines.clone())
    };
    let in_book = look_of(&session);
    assert_eq!(
        shown_row(&session),
        "Alignment: [the book’s] justified uneven"
    );
    session.press("l");
    assert_eq!(
        shown_row(&session),
        "Alignment: the book’s [justified] uneven"
    );
    assert_eq!(look_of(&session), in_book);
    session.press("l");
    assert_eq!(
        shown_row(&session),
        "Alignment: the book’s justified [uneven]"
    );
    let uneven = look_of(&session);
    assert_ne!(uneven.0, in_book.0);
    assert_ne!(uneven.1, in_book.1);
    session.press("j");
    assert_eq!(shown_row(&session), "Long words: whole [split]");
    session.press("h");
    assert_eq!(shown_row(&session), "Long words: [whole] split");
    let whole = look_of(&session);
    assert_ne!(whole.0, uneven.0);
    assert_ne!(whole.1, uneven.1);
    session.wait_for_saving();
    let saved_text = |session: &TestSession| config_file_text(&session.data_folder).unwrap();
    assert_eq!(
        saved_text(&session),
        "alignment = \"uneven\"\nlong_words = \"whole\"\n"
    );
    session.press("ddkdd");
    assert_eq!(look_of(&session), in_book);
    session.wait_for_saving();
    assert_eq!(saved_text(&session), "");
}

fn label(session: &TestSession) -> Option<String> {
    match settings_box(session).unwrap().specimen {
        SpecimenView::Text { label, .. } => label,
        SpecimenView::Interface { label, .. } => Some(label),
        SpecimenView::SmallWindow { .. } | SpecimenView::Picture(_) => None,
    }
}

fn picked_font(session: &TestSession) -> Option<String> {
    let picked = session.view().settings.picked_reading_font;
    picked.map(|FontFamily(name)| name)
}

fn typed_narrowing(session: &TestSession) -> Option<(String, bool)> {
    let rows = settings_box(session).unwrap().rows;
    let narrowing = rows.into_iter().find_map(|row| row.narrowing)?;
    Some((narrowing.typed, narrowing.is_being_typed))
}

#[test]
fn font_goes_from_book_to_one_of_system_and_back_and_is_saved() {
    let mut session = TestSession::open();
    session.press("s");
    let saved_text = |session: &TestSession| config_file_text(&session.data_folder).unwrap();
    assert_eq!(shown_row(&session), FONTS_WITH_THAT_OF_BOOK);
    assert_eq!(label(&session).as_deref(), Some(FONT_OF_BOOK));
    session.press("l");
    assert_eq!(
        shown_row(&session),
        "Font: the book’s FreeSerif [Literata] Noto Serif"
    );
    assert_eq!(label(&session).as_deref(), Some("Literata"));
    session.press("l");
    assert_eq!(picked_font(&session).as_deref(), Some("Noto Serif"));
    assert_eq!(label(&session).as_deref(), Some("Noto Serif"));
    session.wait_for_saving();
    assert_eq!(saved_text(&session), "reading_font = \"Noto Serif\"\n");
    assert_eq!(
        picked_font(&session.start_again()).as_deref(),
        Some("Noto Serif")
    );
    session.press("99h");
    assert_eq!(shown_row(&session), FONTS_WITH_THAT_OF_BOOK);
    assert_eq!(label(&session).as_deref(), Some(FONT_OF_BOOK));
    session.wait_for_saving();
    assert_eq!(saved_text(&session), "");
}

#[test]
fn label_names_font_only_while_font_is_selected() {
    let mut session = TestSession::open();
    session.press("s");
    assert!(label(&session).is_some());
    session.press("j");
    assert_eq!(label(&session), None);
}

#[test]
fn slash_leaves_fonts_with_typed_part_and_enter_gives_keys_back() {
    let mut session = TestSession::open();
    session.press("s/free");
    assert_eq!(typed_narrowing(&session), Some(("free".to_string(), true)));
    assert_eq!(
        shown_row(&session),
        "Font: [the book’s] free mono FreeSerif"
    );
    assert_eq!(picked_font(&session), None);
    session.press_key(Key::Enter);
    assert_eq!(typed_narrowing(&session), Some(("free".to_string(), false)));
    session.press("l");
    assert_eq!(picked_font(&session).as_deref(), Some("free mono"));
    session.press("9l");
    assert_eq!(picked_font(&session).as_deref(), Some("FreeSerif"));
    session.press_key(Key::Escape);
    assert_eq!(settings_box(&session), None);
}

#[test]
fn escape_while_typing_brings_every_font_back_and_keeps_box_open() {
    let mut session = TestSession::open();
    session.press("s/jxk");
    assert_eq!(shown_row(&session), "Font: [the book’s]");
    session.press_key(Key::Escape);
    assert_eq!(typed_narrowing(&session), None);
    assert_eq!(shown_row(&session), FONTS_WITH_THAT_OF_BOOK);
}

#[test]
fn narrowing_ends_on_another_line_and_on_another_tab() {
    let mut session = TestSession::open();
    session.press("s");
    for leave_and_come_back in [
        &[Key::Character('j'), Key::Character('k')][..],
        &[Key::Tab; 4],
    ] {
        session.press("/free");
        session.press_key(Key::Enter);
        for key in leave_and_come_back {
            session.press_key(*key);
        }
        assert_eq!(typed_narrowing(&session), None);
        assert_eq!(shown_row(&session), FONTS_WITH_THAT_OF_BOOK);
    }
}

#[test]
fn slash_does_nothing_on_line_without_fonts() {
    let mut session = TestSession::open();
    session.press("sj/l");
    assert_eq!(typed_narrowing(&session), None);
    assert_eq!(shown_row(&session), "Size: 16 18 [20] 22 24");
}

#[test]
fn fonts_that_lack_letters_of_specimen_are_left_out() {
    let mut session = TestSession::open_book("text-direction");
    session.press("s");
    let has_letters_beyond_ascii = specimen_words(&session)
        .chars()
        .any(|character| character.is_alphabetic() && !character.is_ascii());
    assert!(has_letters_beyond_ascii);
    assert_eq!(shown_row(&session), "Font: [the book’s]");
    session.press("l");
    assert_eq!(picked_font(&session), None);
}

#[test]
fn font_that_system_lacks_acts_as_that_of_book_and_its_line_stays() {
    let line = "reading_font = \"Charter\"\n";
    let mut session = session_with_config_file(line);
    assert_eq!(picked_font(&session), None);
    session.press("s");
    assert_eq!(shown_row(&session), FONTS_WITH_THAT_OF_BOOK);
    session.press("jl");
    session.wait_for_saving();
    assert_eq!(
        config_file_text(&session.data_folder).unwrap(),
        format!("{line}text_size = 20\n")
    );
}

#[test]
fn fonts_follow_letters_that_smaller_text_brings_into_sight() {
    let mut session = TestSession::open_book("fonts-to-replace");
    session.press("s");
    assert_eq!(shown_row(&session), FONTS_WITH_THAT_OF_BOOK);
    session.press("j99hk");
    assert!(specimen_words(&session).contains('ℂ'));
    assert_eq!(shown_row(&session), "Font: [the book’s]");
}

fn go_to_code_font(session: &mut TestSession) {
    session.press("sG");
}

fn go_to_interface_font(session: &mut TestSession) {
    session.press("s");
    press_tab(session, 3);
}

#[test]
fn code_font_goes_from_book_to_one_of_system_and_back_and_is_saved() {
    let mut session = TestSession::open();
    go_to_code_font(&mut session);
    let saved_text = |session: &TestSession| config_file_text(&session.data_folder).unwrap();
    assert_eq!(shown_row(&session), CODE_FONTS_WITH_THAT_OF_BOOK);
    assert_eq!(label(&session).as_deref(), Some(FONT_OF_BOOK));
    session.press("l");
    assert_eq!(
        shown_row(&session),
        "Code font: the book’s free mono [JetBrains Mono] Liberation Mono"
    );
    session.press("9l");
    assert_eq!(
        shown_row(&session),
        "Code font: the book’s free mono JetBrains Mono [Liberation Mono]"
    );
    assert_eq!(label(&session).as_deref(), Some("Liberation Mono"));
    let families = session.view().settings.font_families();
    assert_eq!(families.code.picked.as_deref(), Some("Liberation Mono"));
    assert_eq!(families.reading.picked, None);
    session.wait_for_saving();
    assert_eq!(saved_text(&session), "code_font = \"Liberation Mono\"\n");
    let settings = session.start_again().view().settings;
    assert_eq!(settings.font_families(), families);
    for keys in ["3h", "ldd"] {
        session.press(keys);
        assert_eq!(shown_row(&session), CODE_FONTS_WITH_THAT_OF_BOOK);
        assert_eq!(label(&session).as_deref(), Some(FONT_OF_BOOK));
        session.wait_for_saving();
        assert_eq!(saved_text(&session), "");
    }
}

#[test]
fn first_code_font_is_that_of_book_when_list_has_it() {
    let mut session = TestSession::open_book_in("free mono");
    go_to_code_font(&mut session);
    session.press("l");
    assert_eq!(
        shown_row(&session),
        "Code font: the book’s [free mono] JetBrains Mono Liberation Mono"
    );
}

#[test]
fn code_font_that_system_lacks_acts_as_that_of_book_and_its_line_stays() {
    let line = "code_font = \"Consolas\"\n";
    let mut session = session_with_config_file(line);
    go_to_code_font(&mut session);
    assert_eq!(shown_row(&session), CODE_FONTS_WITH_THAT_OF_BOOK);
    session.press("kl");
    session.wait_for_saving();
    assert_eq!(
        config_file_text(&session.data_folder).unwrap(),
        format!("{line}text_size = 20\n")
    );
}

#[test]
fn specimen_shows_code_only_while_code_font_is_selected() {
    let mut session = TestSession::open();
    session.press("s");
    let words = specimen_words(&session);
    session.press("G");
    let code = specimen_page(&session);
    assert!(specimen_words(&session).contains("light(lamp:"));
    let mut code_words = code.lines.iter().flat_map(|line| &line.words);
    assert!(code_words.all(|word| word.style.typeface == Typeface::CODE));
    session.press("gg");
    assert_eq!(specimen_words(&session), words);
}

#[test]
fn reading_fonts_stay_around_that_of_book_while_code_font_is_selected() {
    let mut session = TestSession::open_book_in("free mono");
    let reading_fonts = |session: &TestSession| {
        let row = settings_box(session).unwrap().rows.remove(0);
        row.choices.into_iter().map(|choice| choice.name)
    };
    session.press("s");
    let around_font_of_book = ["A Font Of The System", "free mono", "FreeSerif"];
    assert!(reading_fonts(&session).eq(around_font_of_book));
    session.press("Gl");
    assert!(reading_fonts(&session).eq(around_font_of_book));
}

#[test]
fn interface_font_leaves_page_as_it_is_and_is_saved() {
    let mut session = TestSession::open();
    go_to_interface_font(&mut session);
    let page = session.view().page;
    assert_eq!(shown_row(&session), "Font: FreeSerif [Inter] Literata");
    assert_eq!(label(&session).as_deref(), Some("Inter"));
    session.press("l");
    assert_eq!(shown_row(&session), "Font: FreeSerif [Literata] Noto Serif");
    assert_eq!(label(&session).as_deref(), Some("Literata"));
    assert_eq!(session.view().settings.interface_font.0, "Literata");
    assert!(session.view().page == page);
    session.wait_for_saving();
    let saved_text = config_file_text(&session.data_folder).unwrap();
    assert_eq!(saved_text, "interface_font = \"Literata\"\n");
    let settings = session.start_again().view().settings;
    assert_eq!(settings.interface_font.0, "Literata");
}

#[test]
fn each_line_of_fonts_narrows_its_own_list() {
    let mut session = TestSession::open();
    go_to_code_font(&mut session);
    session.press("/lib");
    session.press_key(Key::Enter);
    assert_eq!(
        shown_row(&session),
        "Code font: [the book’s] Liberation Mono"
    );
    session.press("k");
    assert_eq!(typed_narrowing(&session), None);
    session.press("k");
    assert_eq!(shown_row(&session), FONTS_WITH_THAT_OF_BOOK);
    press_tab(&mut session, 3);
    session.press("/free");
    session.press_key(Key::Enter);
    assert_eq!(shown_row(&session), "Font: free mono FreeSerif");
    session.press("h");
    assert_eq!(shown_row(&session), "Font: [free mono] FreeSerif");
    press_tab(&mut session, 4);
    assert_eq!(typed_narrowing(&session), None);
}

#[test]
fn step_among_no_fonts_keeps_interface_font() {
    let mut session = TestSession::open();
    go_to_interface_font(&mut session);
    session.press("/xyz");
    session.press_key(Key::Enter);
    for key in ["h", "l"] {
        session.press(key);
        assert_eq!(session.view().settings.interface_font.0, "Inter");
    }
}

#[test]
fn interface_tab_lists_keys_that_work_in_box() {
    let mut session = TestSession::open();
    go_to_interface_font(&mut session);
    let specimen = settings_box(&session).unwrap().specimen;
    assert!(matches!(specimen, SpecimenView::Interface { rows, .. } if rows.len() == 7));
    for keys in KEYS_OF_BOX.into_iter().flat_map(|(bindings, _)| bindings) {
        let is_bound = bindings_of(boxes::Kind::Settings)
            .any(|binding| binding.key_count() == keys.len() && binding.starts_with(keys));
        assert!(is_bound || *keys == [Key::Escape], "{keys:?}");
    }
}

#[test]
fn scale_changes_interface_and_not_page_and_is_saved() {
    let mut session = TestSession::open();
    go_to_interface_font(&mut session);
    session.press("j");
    let page = session.view().page;
    assert_eq!(shown_row(&session), "Scale: 80 90 [100] 110 125");
    session.press("2l");
    assert_eq!(shown_row(&session), "Scale: 100 110 [125] 150 175");
    assert_eq!(label(&session).as_deref(), Some("125"));
    assert_eq!(settings_box(&session).unwrap().width, Pixels(700.0));
    assert!(session.view().page == page);
    session.wait_for_saving();
    let saved_text = |session: &TestSession| config_file_text(&session.data_folder).unwrap();
    assert_eq!(saved_text(&session), "interface_scale = 125\n");
    let settings = session.start_again().view().settings;
    assert_eq!(settings.interface_scale, InterfaceScale(125.0));
    session.press("9l");
    let widest = WINDOW.width - Pixels(48.0);
    assert_eq!(settings_box(&session).unwrap().width, widest);
    session.press("dd");
    assert_eq!(settings_box(&session).unwrap().width, Pixels(560.0));
    session.wait_for_saving();
    assert_eq!(saved_text(&session), "");
}

#[test]
fn text_in_specimen_keeps_its_size_and_gets_narrower_with_box() {
    let mut session = TestSession::open();
    session.press("s");
    let text_size = specimen_text_size(&session);
    press_tab(&mut session, 3);
    session.press("jhh");
    press_tab(&mut session, 1);
    assert_eq!(specimen_text_size(&session), text_size);
    assert_eq!(settings_box(&session).unwrap().width, Pixels(448.0));
    assert!(specimen_right(&session) <= 328.5);
}
