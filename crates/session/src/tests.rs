use std::path::{Path, PathBuf};
use std::time::Duration;

use layout::{PageSettings, Pixels};

use crate::saved_state::SavedState;
use crate::test_session::{
    TestSession, WINDOW, config_folder_of, test_book, test_folder, time_of_the_test,
    write_config_file,
};
use crate::{
    Event, Key, KeyHeldWithTheWheel, KeysBoxRow, NotchCount, ShownBox, Start, Theme, ViewChange,
    WheelDirection, WindowSize,
};

fn last_book(data_folder: &Path) -> Option<PathBuf> {
    SavedState::in_folder(data_folder)
        .last_book()
        .map(|book| book.path)
}

fn shown_rows_of_the_table_of_contents(session: &TestSession) -> Vec<String> {
    match session.view().shown_box {
        Some(ShownBox::TableOfContents(table_of_contents)) => table_of_contents
            .shown_rows
            .iter()
            .map(|row| {
                let sign_of_the_selection = if row.is_selected { "> " } else { "" };
                format!("{sign_of_the_selection}{}", row.name)
            })
            .collect(),
        Some(
            ShownBox::Position(_)
            | ShownBox::RecentBooks(_)
            | ShownBox::FilePicker(_)
            | ShownBox::Keys(_),
        )
        | None => Vec::new(),
    }
}

#[test]
fn the_table_of_contents_shows_only_the_rows_that_fit_in_the_window() {
    let mut session = TestSession::open_book("nested-contents");
    session.send(Event::Resized(WindowSize {
        width: Pixels(900.0),
        height: Pixels(150.0),
    }));
    session.press("t");
    assert_eq!(
        shown_rows_of_the_table_of_contents(&session),
        ["> Part One: Winter", "The Harbour", "The Crossing"]
    );
    session.press("3j");
    assert_eq!(
        shown_rows_of_the_table_of_contents(&session),
        ["The Harbour", "The Crossing", "> The Tide"]
    );
    session.send(Event::Resized(WindowSize {
        width: Pixels(900.0),
        height: Pixels(50.0),
    }));
    assert_eq!(
        shown_rows_of_the_table_of_contents(&session),
        ["> The Tide"]
    );
}

#[test]
fn position_box_shows_percent_and_lengths_of_pieces_right_after_book_opens() {
    let mut session = TestSession::start_with_no_window("nested-contents");
    session.send(Event::Resized(WINDOW));
    session.press_control('g');
    let Some(ShownBox::Position(position_box)) = session.view().shown_box else {
        panic!("the position box does not show");
    };
    let shares: Vec<f32> = position_box
        .book_strip
        .pieces
        .iter()
        .map(|piece| piece.share_of_the_book)
        .collect();
    assert_eq!(position_box.percent, 0);
    assert!(shares[0] > shares[1] && shares[1] > shares[2]);
}

#[test]
fn a_chosen_entry_of_the_table_of_contents_is_a_jump() {
    let mut session = TestSession::open_book("nested-contents");
    session.press("t2j");
    session.press_key(Key::Enter);
    assert_eq!(session.chapter(), 3);
    session.press_control('o');
    assert_eq!(session.chapter(), 0);
}

#[test]
fn a_session_shows_no_page_before_it_knows_the_window() {
    let session = TestSession::start_with_no_window("three-chapters");
    assert!(session.view().page.is_none());
    assert_eq!(session.view().title, "Three Chapters");
}

#[test]
fn the_book_opens_at_its_first_page() {
    assert_eq!(TestSession::open().first_line(), "The Harbour");
}

#[test]
fn j_and_k_turn_a_page_forward_and_back() {
    let mut session = TestSession::open();
    session.press("j");
    let second_page = session.first_line();
    assert_ne!(second_page, "The Harbour");
    session.press("j");
    assert_ne!(session.first_line(), second_page);
    session.press("k");
    assert_eq!(session.first_line(), second_page);
    session.press("k");
    assert_eq!(session.first_line(), "The Harbour");
}

#[test]
fn k_on_the_first_page_of_the_book_does_nothing() {
    let mut session = TestSession::open();
    session.press("k");
    assert_eq!(session.first_line(), "The Harbour");
}

#[test]
fn j_past_the_last_page_of_a_chapter_opens_the_next_chapter() {
    let mut session = TestSession::open();
    let mut pages_of_first_chapter = 0;
    let mut last_page_of_first_chapter = String::new();
    while session.first_line() != "The Crossing" {
        last_page_of_first_chapter = session.first_line();
        session.press("j");
        pages_of_first_chapter += 1;
        assert!(pages_of_first_chapter < 50);
    }
    assert!(pages_of_first_chapter > 1);
    session.press("k");
    assert_eq!(session.first_line(), last_page_of_first_chapter);
    session.press("j");
    assert_eq!(session.first_line(), "The Crossing");
}

#[test]
fn j_on_the_last_page_of_the_book_does_nothing() {
    let mut session = TestSession::open();
    session.press(&"j".repeat(60));
    let last_page = session.first_line();
    session.press("j");
    assert_eq!(session.first_line(), last_page);
}

#[test]
fn q_and_a_closed_window_ask_to_quit() {
    let mut session = TestSession::open();
    assert!(!session.send(Event::Key(Key::Character('j'))).should_quit);
    assert!(session.send(Event::Key(Key::Character('q'))).should_quit);
    assert!(session.send(Event::CloseRequested).should_quit);
}

#[test]
fn a_resize_keeps_the_text_that_was_at_the_top_of_the_page() {
    let mut session = TestSession::open();
    session.press("jj");
    let start_before = session.view().page.unwrap().start;
    session.send(Event::Resized(WindowSize {
        width: Pixels(500.0),
        height: Pixels(400.0),
    }));
    assert!(session.view().page.unwrap().start <= start_before);
    session.press("j");
    assert!(session.view().page.unwrap().start > start_before);
}

fn right_edge_of_the_widest_line(session: &TestSession) -> Pixels {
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
fn a_second_change_of_the_window_replaces_the_first() {
    let mut session = TestSession::open();
    let narrow_window = WindowSize {
        width: Pixels(500.0),
        height: Pixels(400.0),
    };
    session.send(Event::Resized(narrow_window));
    assert!(right_edge_of_the_widest_line(&session) <= narrow_window.width);
}

#[test]
fn a_chapter_that_cannot_be_read_is_one_page_that_says_so() {
    let mut session = TestSession::open_book("code-tables-pictures");
    session.turn_to_the_page_that_starts_with("The Log");
    session.turn_to_the_page_that_starts_with("this chapter cannot be read");
    assert_eq!(session.lines().len(), 1);
    let chapter_start = session.view().page.unwrap().start;
    assert_eq!(chapter_start.0, 0);
    session.press("j");
    assert_ne!(session.first_line(), "this chapter cannot be read");
    session.press("k");
    assert_eq!(session.first_line(), "this chapter cannot be read");
    session.press("k");
    assert_ne!(session.first_line(), "this chapter cannot be read");
}

#[test]
fn view_holds_bytes_of_pictures_on_its_page() {
    let mut session = TestSession::open();
    let book_path = test_book::zipped("code-tables-pictures");
    session.run(&format!("open {}", book_path.display()));
    let view = session.view();
    let href = &view.page.unwrap().pictures[0].href;
    let bytes = view.pictures.unwrap().bytes_of(href);
    assert!(bytes.is_some_and(|bytes| bytes.starts_with(b"\x89PNG")));
}

#[test]
fn view_with_no_page_holds_no_pictures() {
    let session = TestSession::start_with_no_window("code-tables-pictures");
    assert!(session.view().page.is_none());
    assert!(session.view().pictures.is_none());
}

const NARROW_WINDOW: WindowSize = WindowSize {
    width: Pixels(300.0),
    height: Pixels(700.0),
};

fn text_of_every_page(session: &mut TestSession) -> String {
    let mut text = session.lines().join(" ");
    loop {
        let start = session.view().page.unwrap().start;
        session.press("j");
        if session.view().page.unwrap().start == start {
            return text;
        }
        text.push(' ');
        text.push_str(&session.lines().join(" "));
    }
}

#[test]
fn text_that_the_book_hides_is_not_on_the_page() {
    let mut session = TestSession::open_book("css-short-list");
    let text = text_of_every_page(&mut session);
    assert!(text.contains("The chart of flags"));
    assert!(text.contains("ALL IS WELL"));
    assert!(!text.contains("Check this against"));
    assert!(!text.contains("Nobody reads this"));
    assert!(!text.contains("urgently"));
    assert!(text.contains("they say"));
}

#[test]
fn an_element_that_starts_a_new_page_is_at_the_top_of_a_page() {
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
fn the_styles_stay_the_same_when_the_column_changes() {
    let mut session = TestSession::open_book("css-short-list");
    let wide = session.lines().join(" ");
    assert!(wide.contains("the long table of signals"));
    assert!(!wide.contains("the short table"));
    session.send(Event::Resized(NARROW_WINDOW));
    let narrow = text_of_every_page(&mut session);
    assert!(narrow.contains("the long table of signals"));
    assert!(!narrow.contains("the short table"));
}

const SIDE_MARGIN_OF_A_SHRUNK_COLUMN: f32 = 18.0;
const LARGEST_ROUNDING_OF_A_FULL_LINE: f32 = 0.01;

fn window_with_a_column_of(column_width: f32) -> WindowSize {
    WindowSize {
        width: Pixels(column_width + 2.0 * SIDE_MARGIN_OF_A_SHRUNK_COLUMN),
        height: Pixels(700.0),
    }
}

fn edges_of_the_lines(session: &TestSession) -> (f32, f32) {
    let page = session.view().page.unwrap();
    let words = || page.lines.iter().flat_map(|line| &line.words);
    (
        words().map(|word| word.left.0).fold(f32::MAX, f32::min),
        words()
            .map(|word| (word.left + word.width).0)
            .fold(0.0, f32::max),
    )
}

#[test]
fn the_lines_of_a_page_fill_a_shrunk_column() {
    let column_width = 400.0;
    let mut session = TestSession::open_book("css-short-list");
    session.send(Event::Resized(window_with_a_column_of(column_width)));
    let (leftmost, rightmost) = edges_of_the_lines(&session);
    assert_eq!(leftmost, SIDE_MARGIN_OF_A_SHRUNK_COLUMN);
    let gap_at_the_end = SIDE_MARGIN_OF_A_SHRUNK_COLUMN + column_width - rightmost;
    assert!(
        gap_at_the_end.abs() <= LARGEST_ROUNDING_OF_A_FULL_LINE,
        "the lines end {gap_at_the_end} before the column of {column_width}"
    );
}

const SHORTER_THAN_THE_WAIT_BEFORE_A_WRITE: Duration = Duration::from_millis(900);
const REST_OF_THE_WAIT_BEFORE_A_WRITE: Duration = Duration::from_millis(100);
const LONG_ENOUGH_TO_TELL_TWO_READINGS_APART: Duration = Duration::from_secs(5);
const MORE_TURNS_THAN_ANY_TEST_BOOK_HAS_PAGES: usize = 60;

#[test]
fn the_place_survives_a_restart() {
    let mut session = TestSession::open();
    session.press("jj");
    let third_page = session.first_line();
    session.press("q");
    assert_eq!(session.start_again().first_line(), third_page);
}

#[test]
fn the_place_in_a_later_chapter_survives_a_restart() {
    let mut session = TestSession::open();
    session.turn_to_the_page_that_starts_with("The Crossing");
    session.press("j");
    let page_in_second_chapter = session.first_line();
    session.send(Event::CloseRequested);
    assert_eq!(session.start_again().first_line(), page_in_second_chapter);
}

#[test]
fn the_place_is_written_a_second_after_the_last_key() {
    let mut session = TestSession::open();
    session.press("j");
    session.wait(SHORTER_THAN_THE_WAIT_BEFORE_A_WRITE);
    session.press("j");
    let third_page = session.first_line();
    session.wait(SHORTER_THAN_THE_WAIT_BEFORE_A_WRITE);
    assert_eq!(session.start_again().first_line(), "The Harbour");
    session.wait(REST_OF_THE_WAIT_BEFORE_A_WRITE);
    assert_eq!(session.start_again().first_line(), third_page);
}

#[test]
fn a_session_asks_for_no_wake_when_nothing_is_unsaved() {
    let mut session = TestSession::open();
    assert!(session.wake_at.is_none());
    session.press("j");
    assert!(session.wake_at.is_some());
    session.wait(SHORTER_THAN_THE_WAIT_BEFORE_A_WRITE + REST_OF_THE_WAIT_BEFORE_A_WRITE);
    assert!(session.wake_at.is_none());
}

#[test]
fn a_new_text_size_keeps_the_place() {
    let mut session = TestSession::open();
    session.press("jj");
    let place = session.place();
    let lines_before = session.lines().len();
    session.press("++++");
    assert_eq!(session.place(), place);
    assert!(session.view().page.unwrap().start <= place.characters_from_chapter_start);
    assert!(session.lines().len() < lines_before);
    session.press("----");
    assert_eq!(
        session.view().page.unwrap().start,
        place.characters_from_chapter_start
    );
}

#[test]
fn plus_and_minus_change_the_text_size_for_all_books() {
    let mut session = TestSession::open();
    assert_eq!(session.text_size(), Pixels(18.0));
    session.press("++");
    assert_eq!(session.text_size(), Pixels(22.0));
    session.press("-");
    assert_eq!(session.text_size(), Pixels(20.0));
    session.press("q");
    let other_book = session.open_another_book(&test_book::zipped("page-structure"));
    assert_eq!(smallest_text_size_on_the_page(&other_book), Pixels(20.0));
}

#[test]
fn the_text_size_stops_at_its_smallest_and_its_largest() {
    let mut session = TestSession::open();
    session.press(&"-".repeat(30));
    assert_eq!(session.text_size(), Pixels(10.0));
    session.press(&"+".repeat(100));
    assert_eq!(session.text_size(), Pixels(40.0));
}

#[test]
fn ctrl_r_switches_the_theme_for_all_books() {
    let mut session = TestSession::open();
    assert_eq!(session.view().theme, Theme::Dark);
    session.press_control('r');
    assert_eq!(session.view().theme, Theme::Light);
    session.wait(SHORTER_THAN_THE_WAIT_BEFORE_A_WRITE + REST_OF_THE_WAIT_BEFORE_A_WRITE);
    let other_book = session.open_another_book(&test_book::zipped("page-structure"));
    assert_eq!(other_book.view().theme, Theme::Light);
    session.press_control('r');
    assert_eq!(session.view().theme, Theme::Dark);
}

#[test]
fn a_renamed_file_keeps_its_place() {
    let mut session = TestSession::open();
    session.press("jj");
    let third_page = session.first_line();
    session.press("q");
    let new_path = session.book_path().with_extension("renamed.epub");
    std::fs::rename(session.book_path(), &new_path).unwrap();
    assert_eq!(
        session.open_another_book(&new_path).first_line(),
        third_page
    );
}

#[test]
fn a_copy_beside_the_original_is_a_new_book() {
    let mut session = TestSession::open();
    session.press("jj");
    let third_page = session.first_line();
    session.press("q");
    let path_of_copy = session.book_path().with_extension("copy.epub");
    std::fs::copy(session.book_path(), &path_of_copy).unwrap();
    let mut copy = session.open_another_book(&path_of_copy);
    assert_eq!(copy.first_line(), "The Harbour");
    copy.press("jq");
    assert_eq!(session.start_again().first_line(), third_page);
}

#[test]
fn a_book_opened_through_a_link_is_the_same_book() {
    let mut session = TestSession::open();
    session.press("jj");
    let third_page = session.first_line();
    session.press("q");
    let link = session.data_folder.join("link-to-the-book.epub");
    std::os::unix::fs::symlink(session.book_path(), &link).unwrap();
    assert_eq!(session.open_another_book(&link).first_line(), third_page);
}

#[test]
fn a_place_past_the_end_of_a_changed_file_lands_on_the_last_page() {
    let mut last_page_of_shorter_book = TestSession::open_book("page-structure");
    last_page_of_shorter_book.press(&"j".repeat(MORE_TURNS_THAN_ANY_TEST_BOOK_HAS_PAGES));
    let mut session = TestSession::open();
    session.press(&"j".repeat(MORE_TURNS_THAN_ANY_TEST_BOOK_HAS_PAGES));
    session.press("q");
    std::fs::copy(last_page_of_shorter_book.book_path(), session.book_path()).unwrap();
    assert_eq!(
        session.start_again().lines(),
        last_page_of_shorter_book.lines()
    );
}

#[test]
fn the_last_book_is_the_book_read_most_recently() {
    let mut first = TestSession::open();
    assert_eq!(
        last_book(&first.data_folder).as_deref(),
        Some(first.book_path())
    );
    first.wait(LONG_ENOUGH_TO_TELL_TWO_READINGS_APART);
    let mut second = first.open_another_book(&test_book::zipped("page-structure"));
    assert_eq!(
        last_book(&first.data_folder).as_deref(),
        Some(second.book_path())
    );
    second.wait(LONG_ENOUGH_TO_TELL_TWO_READINGS_APART);
    first.now = second.now;
    first.press("j");
    assert_eq!(
        last_book(&first.data_folder).as_deref(),
        Some(second.book_path())
    );
    first.press("q");
    assert_eq!(
        last_book(&first.data_folder).as_deref(),
        Some(first.book_path())
    );
}

#[test]
fn there_is_no_last_book_before_any_book_was_opened() {
    assert_eq!(last_book(&test_folder::empty()), None);
}

fn smallest_text_size_on_the_page(session: &TestSession) -> Pixels {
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
        assert_eq!(smallest_text_size_on_the_page(&session), Pixels(text_size));
    }
}

#[test]
fn with_no_last_book_the_empty_window_shows_its_four_hints_and_no_error() {
    let session = TestSession::start(Start::LastBook, &test_folder::empty());
    let view = session.view();
    let hints: Vec<(&str, &str)> = view
        .hints_of_the_empty_window
        .unwrap()
        .iter()
        .map(|hint| (hint.key, hint.what_the_key_does))
        .collect();
    assert_eq!(
        hints,
        [
            ("o", "open a file"),
            (":", "type a command"),
            ("q", "quit"),
            ("?", "show the keys"),
        ]
    );
    assert_eq!(view.title, "lege");
    assert!(view.page.is_none());
    assert_eq!(session.command_box(), "closed");
}

#[test]
fn an_open_book_shows_no_hints() {
    let session = TestSession::start_with_no_window("three-chapters");
    assert!(session.view().hints_of_the_empty_window.is_none());
    assert_eq!(session.command_box(), "closed");
}

#[test]
fn a_path_that_does_not_exist_gives_the_empty_window_with_no_such_file() {
    let data_folder = test_folder::empty();
    let missing = data_folder.join("missing.epub");
    let session = TestSession::start(Start::Path(missing), &data_folder);
    assert!(session.view().hints_of_the_empty_window.is_some());
    assert_eq!(session.command_box(), "error: no such file");
}

#[test]
fn a_folder_gives_the_empty_window_with_no_error() {
    let data_folder = test_folder::empty();
    let session = TestSession::start(Start::Path(data_folder.clone()), &data_folder);
    assert!(session.view().hints_of_the_empty_window.is_some());
    assert_eq!(session.command_box(), "closed");
}

#[test]
fn a_book_that_does_not_open_gives_its_words_and_never_enters_the_saved_state() {
    let not_an_epub = test_folder::empty().join("notes.txt");
    std::fs::write(&not_an_epub, "notes").unwrap();
    let with_no_permission = test_book::zipped("three-chapters");
    {
        use std::os::unix::fs::PermissionsExt;
        let no_permission = std::fs::Permissions::from_mode(0o000);
        std::fs::set_permissions(&with_no_permission, no_permission).unwrap();
    }
    let cases = [
        (not_an_epub, "lege opens only EPUB books"),
        (test_book::zipped("no-container"), "the book is damaged"),
        (
            test_book::zipped("no-chapter-can-be-read"),
            "the book is damaged",
        ),
        (
            test_book::zipped("locked-by-drm"),
            "the book is locked by DRM",
        ),
        (with_no_permission, "the file cannot be read"),
    ];
    for (path, words) in cases {
        let data_folder = test_folder::empty();
        let mut session = TestSession::start(Start::Path(path.clone()), &data_folder);
        assert_eq!(session.command_box(), format!("error: {words}"), "{path:?}");
        assert!(session.view().hints_of_the_empty_window.is_some());
        session.press_key(Key::Character('q'));
        assert_eq!(last_book(&data_folder), None, "{path:?}");
        assert!(!data_folder.join("books").exists(), "{path:?}");
    }
}

#[test]
fn a_book_with_obfuscated_fonts_opens_with_no_error() {
    let session = TestSession::start_with_no_window("obfuscated-font-and-locked-picture");
    assert!(session.view().hints_of_the_empty_window.is_none());
    assert_eq!(session.command_box(), "closed");
}

#[test]
fn a_last_book_that_was_deleted_starts_on_recent_books_with_no_error() {
    let mut session = TestSession::open();
    session.press("q");
    std::fs::remove_file(session.book_path()).unwrap();
    let started_again = TestSession::start(Start::LastBook, &session.data_folder);
    assert!(matches!(
        started_again.view().shown_box,
        Some(ShownBox::RecentBooks(_))
    ));
    assert_eq!(started_again.command_box(), "closed");
    assert_eq!(
        last_book(&session.data_folder).as_deref(),
        Some(session.book_path())
    );
}

#[test]
fn with_no_argument_the_last_book_opens() {
    let mut session = TestSession::open();
    session.press("q");
    let started_again = TestSession::start(Start::LastBook, &session.data_folder);
    assert_eq!(started_again.view().title, "Three Chapters");
}

#[test]
fn an_error_goes_away_on_the_next_key_and_the_empty_window_stays() {
    let data_folder = test_folder::empty();
    let missing = data_folder.join("missing.epub");
    let mut session = TestSession::start(Start::Path(missing), &data_folder);
    let response = session.press_key(Key::Character('j'));
    assert!(!response.should_quit);
    assert_eq!(session.command_box(), "closed");
    assert!(session.view().hints_of_the_empty_window.is_some());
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
fn a_colon_opens_the_command_box_with_no_grey_part() {
    let mut session = TestSession::open();
    session.press(":");
    assert_eq!(session.command_box(), ":[]");
}

#[test]
fn the_rest_of_the_name_is_the_first_match_in_alphabetical_order() {
    let mut session = TestSession::open();
    session.press(":s");
    assert_eq!(session.command_box(), ":s[earch]");
    session.press("t");
    assert_eq!(session.command_box(), ":st[art]");
}

#[test]
fn tab_walks_the_matches_and_comes_back_to_the_first() {
    let mut session = TestSession::open();
    session.press(":s");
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
    for _ in 0..30 {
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
            ":[open]",
            ":[percent]",
            ":[position]",
            ":[previous-chapter]",
            ":[previous-match]",
            ":[previous-page]",
            ":[quit]",
            ":[recent]",
            ":[reload]",
            ":[return]",
            ":[search]",
            ":[smaller]",
            ":[start]",
            ":[theme]",
            ":[visual]",
            ":[back]",
        ]
    );
}

#[test]
fn a_typed_character_starts_the_walk_again() {
    let mut session = TestSession::open();
    session.press(":s");
    session.press_key(Key::Tab);
    session.press_key(Key::Backspace);
    session.press("s");
    assert_eq!(session.command_box(), ":s[earch]");
}

#[test]
fn enter_runs_what_the_command_box_shows_with_its_grey_part() {
    let mut session = TestSession::open();
    session.press(":q");
    assert_eq!(session.command_box(), ":q[uit]");
    let response = session.press_key(Key::Enter);
    assert!(response.should_quit);
}

#[test]
fn enter_after_tab_runs_the_match_that_tab_walked_to() {
    let mut session = TestSession::open();
    session.press("j:s");
    session.press_key(Key::Tab);
    session.press_key(Key::Tab);
    assert_eq!(session.command_box(), ":s[tart]");
    session.press_key(Key::Enter);
    assert_eq!(session.command_box(), "closed");
    assert_eq!(session.text_size(), Pixels(18.0));
    assert_eq!(session.first_line(), "The Harbour");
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
fn a_name_that_fits_no_command_shows_no_grey_part_and_enter_shows_an_error() {
    let mut session = TestSession::open();
    session.press(":qiut");
    assert_eq!(session.command_box(), ":qiut[]");
    let response = session.press_key(Key::Enter);
    assert!(!response.should_quit);
    assert_eq!(session.command_box(), ":qiut, error: no such command");
}

#[test]
fn an_error_of_a_command_goes_away_on_the_next_key_which_also_acts() {
    let mut session = TestSession::open();
    session.press(":qiut");
    session.press_key(Key::Enter);
    session.press("j");
    assert_eq!(session.command_box(), "closed");
    assert_ne!(session.first_line(), "The Harbour");
}

#[test]
fn an_argument_for_a_command_that_takes_none_is_an_error() {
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
fn enter_with_nothing_typed_closes_the_command_box() {
    let mut session = TestSession::open();
    session.press(":");
    session.press_key(Key::Enter);
    assert_eq!(session.command_box(), "closed");
}

#[test]
fn escape_closes_the_command_box_and_runs_nothing() {
    let mut session = TestSession::open();
    session.press(":quit");
    let response = session.press_key(Key::Escape);
    assert!(!response.should_quit);
    assert_eq!(session.command_box(), "closed");
}

#[test]
fn backspace_deletes_a_character_and_then_closes_the_command_box() {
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
fn the_keys_of_normal_mode_are_text_inside_the_command_box() {
    let mut session = TestSession::open();
    session.press(":jq5");
    assert_eq!(session.command_box(), ":jq5[]");
    assert_eq!(session.first_line(), "The Harbour");
    assert_eq!(session.pending_key_and_count(), None);
}

#[test]
fn the_command_box_works_in_the_empty_window() {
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
    assert_eq!(session.view().theme, Theme::Light);
    assert!(session.view().command_box.is_none());
}

#[test]
fn a_count_shows_as_a_pending_key_and_repeats_a_page_turn() {
    let mut session = TestSession::open();
    session.press("jjj");
    let fourth_page = session.first_line();
    session.press("kkk");
    session.press("3");
    assert_eq!(session.pending_key_and_count().as_deref(), Some("3"));
    session.press("j");
    assert_eq!(session.pending_key_and_count(), None);
    assert_eq!(session.first_line(), fourth_page);
    session.press("3k");
    assert_eq!(session.first_line(), "The Harbour");
}

#[test]
fn a_count_of_several_digits_holds_a_zero() {
    let mut session = TestSession::open();
    session.press("0");
    assert_eq!(session.pending_key_and_count(), None);
    session.press("10");
    assert_eq!(session.pending_key_and_count().as_deref(), Some("10"));
}

#[test]
fn a_count_turns_pages_across_chapters() {
    let mut counted = TestSession::open();
    let mut one_by_one = TestSession::open();
    for pages in [7, 12, 25] {
        counted.press(&format!("{pages}j"));
        one_by_one.press(&"j".repeat(pages));
        assert_eq!(counted.place(), one_by_one.place(), "{pages} pages forward");
    }
    for pages in [9, 14, 30] {
        counted.press(&format!("{pages}k"));
        one_by_one.press(&"k".repeat(pages));
        assert_eq!(counted.place(), one_by_one.place(), "{pages} pages back");
    }
    assert_eq!(counted.first_line(), "The Harbour");
}

#[test]
fn a_count_past_the_end_of_the_book_stops_on_its_last_page() {
    let mut session = TestSession::open();
    session.press("G");
    let last_page = session.first_line();
    session.press("gg");
    session.press("99999j");
    assert_eq!(session.first_line(), last_page);
    session.press("99999k");
    assert_eq!(session.first_line(), "The Harbour");
}

#[test]
fn a_pending_key_shows_until_its_second_key() {
    let mut session = TestSession::open();
    session.press("jj");
    session.press("g");
    assert_eq!(session.pending_key_and_count().as_deref(), Some("g"));
    assert_ne!(session.first_line(), "The Harbour");
    session.press("g");
    assert_eq!(session.pending_key_and_count(), None);
    assert_eq!(session.first_line(), "The Harbour");
}

#[test]
fn a_count_shows_before_a_pending_key() {
    let mut session = TestSession::open();
    session.press("12g");
    assert_eq!(session.pending_key_and_count().as_deref(), Some("12g"));
}

#[test]
fn escape_clears_a_pending_key_and_a_count() {
    let mut session = TestSession::open();
    session.press("5g");
    session.press_key(Key::Escape);
    assert_eq!(session.pending_key_and_count(), None);
    session.press("j");
    let second_page = session.first_line();
    session.press("k5");
    session.press_key(Key::Escape);
    session.press("j");
    assert_eq!(session.first_line(), second_page);
}

#[test]
fn a_second_key_that_fits_nothing_drops_both_keys_and_does_nothing() {
    let mut session = TestSession::open();
    session.press("j");
    let second_page = session.first_line();
    session.press("gj");
    assert_eq!(session.pending_key_and_count(), None);
    assert_eq!(session.first_line(), second_page);
    assert_eq!(session.command_box(), "closed");
}

#[test]
fn a_key_that_fits_nothing_drops_the_count() {
    let mut session = TestSession::open();
    session.press("5x");
    assert_eq!(session.pending_key_and_count(), None);
    session.press("j");
    let second_page = session.first_line();
    session.press("kj");
    assert_eq!(session.first_line(), second_page);
}

#[test]
fn gg_and_capital_g_go_to_the_start_and_the_end_of_the_book() {
    let mut session = TestSession::open();
    session.press("G");
    let last_page = session.first_line();
    assert_ne!(last_page, "The Harbour");
    session.press("j");
    assert_eq!(session.first_line(), last_page);
    let place_at_the_end = session.place();
    assert_eq!(place_at_the_end.chapter, content::ChapterIndex(2));
    session.wait(Duration::from_secs(1));
    assert_eq!(session.start_again().place(), place_at_the_end);
    session.press("gg");
    assert_eq!(session.first_line(), "The Harbour");
}

#[test]
fn double_brackets_go_to_the_first_page_of_the_next_and_the_previous_chapter() {
    let mut session = TestSession::open();
    session.press("j]]");
    assert_eq!(session.first_line(), "The Crossing");
    session.press("]]");
    assert_eq!(session.first_line(), "The Island");
    session.press("[[");
    assert_eq!(session.first_line(), "The Crossing");
    session.press("j");
    let second_page_of_the_crossing = session.first_line();
    session.press("[[");
    assert_eq!(session.first_line(), "The Harbour");
    session.press_control('o');
    assert_eq!(session.first_line(), second_page_of_the_crossing);
}

#[test]
fn double_brackets_do_nothing_where_no_chapter_follows() {
    let mut session = TestSession::open();
    session.press("j");
    let second_page = session.first_line();
    session.press("[[");
    assert_eq!(session.first_line(), second_page);
    session.press("G");
    let last_page = session.first_line();
    session.press("]]");
    assert_eq!(session.first_line(), last_page);
    session.press_control('o');
    assert_eq!(session.first_line(), second_page);
}

#[test]
fn a_count_before_double_brackets_counts_chapters_and_stops_at_the_last() {
    let mut session = TestSession::open();
    session.press("2]]");
    assert_eq!(session.first_line(), "The Island");
    session.press("2[[");
    assert_eq!(session.first_line(), "The Harbour");
    session.press("9]]");
    assert_eq!(session.first_line(), "The Island");
    session.press("9[[");
    assert_eq!(session.first_line(), "The Harbour");
}

#[test]
fn a_count_before_gg_or_capital_g_does_nothing() {
    let mut session = TestSession::open();
    session.press("j");
    let second_page = session.first_line();
    session.press("3G");
    assert_eq!(session.first_line(), second_page);
    session.press("3gg");
    assert_eq!(session.first_line(), second_page);
    assert_eq!(session.pending_key_and_count(), None);
}

#[test]
fn every_jump_goes_into_the_jump_list_and_ctrl_o_and_ctrl_i_go_through_it() {
    let mut session = TestSession::open();
    session.press("j");
    let second_page = session.first_line();
    session.press("maj");
    let mut places = vec![session.place()];
    for jump in ["G", "gg", "]]", "50%", "90%", "'a"] {
        session.press(jump);
        assert!(
            !places.contains(&session.place()),
            "{jump} went nowhere new"
        );
        places.push(session.place());
    }
    assert_eq!(session.first_line(), second_page);
    for place in places.iter().rev().skip(1) {
        session.press_control('o');
        assert_eq!(session.place(), *place);
    }
    session.press_control('o');
    assert_eq!(session.place(), places[0]);
    for place in places.iter().skip(1) {
        session.press_control('i');
        assert_eq!(session.place(), *place);
    }
    session.press_control('i');
    assert_eq!(session.place(), places[places.len() - 1]);
}

#[test]
fn a_jump_rests_on_the_start_of_the_page_it_shows() {
    let mut session = TestSession::open();
    session.press("30%");
    let place_in_the_shown_chapter = session.place();
    assert_eq!(
        place_in_the_shown_chapter.characters_from_chapter_start,
        session.view().page.unwrap().start
    );
    session.press("90%");
    assert_eq!(
        session.place().characters_from_chapter_start,
        session.view().page.unwrap().start
    );
    session.press_control('o');
    assert_eq!(session.place(), place_in_the_shown_chapter);
}

#[test]
fn a_page_turn_is_no_jump() {
    let mut session = TestSession::open();
    session.press("jjj");
    let fourth_page = session.first_line();
    session.press_control('o');
    assert_eq!(session.first_line(), fourth_page);
    session.press("''");
    assert_eq!(session.first_line(), fourth_page);
}

#[test]
fn a_count_before_ctrl_o_goes_several_jumps_back() {
    let mut session = TestSession::open();
    session.press("]]]]gg");
    assert_eq!(session.first_line(), "The Harbour");
    session.press("2");
    session.press_control('o');
    assert_eq!(session.first_line(), "The Crossing");
    session.press("2");
    session.press_control('i');
    assert_eq!(session.first_line(), "The Harbour");
}

#[test]
fn a_new_jump_after_going_back_drops_the_way_forward() {
    let mut session = TestSession::open();
    session.press("]]]]");
    session.press_control('o');
    assert_eq!(session.first_line(), "The Crossing");
    session.press("gg");
    session.press_control('i');
    assert_eq!(session.first_line(), "The Harbour");
    session.press_control('o');
    assert_eq!(session.first_line(), "The Crossing");
}

#[test]
fn two_quotes_go_back_to_the_place_before_the_last_jump_and_back_again() {
    let mut session = TestSession::open();
    session.press("jj");
    let third_page = session.first_line();
    session.press("G");
    let last_page = session.first_line();
    session.press("''");
    assert_eq!(session.first_line(), third_page);
    session.press("''");
    assert_eq!(session.first_line(), last_page);
    session.press_control('o');
    assert_eq!(session.first_line(), third_page);
    session.press("''");
    assert_eq!(session.first_line(), last_page);
}

#[test]
fn the_jump_list_does_not_survive_a_restart() {
    let mut session = TestSession::open();
    session.press("Gq");
    let mut started_again = session.start_again();
    let last_page = started_again.first_line();
    started_again.press_control('o');
    assert_eq!(started_again.first_line(), last_page);
}

#[test]
fn m_sets_a_mark_and_a_quote_jumps_to_it() {
    let mut session = TestSession::open();
    session.press("jj");
    let third_page = session.first_line();
    session.press("m");
    assert_eq!(session.pending_key_and_count().as_deref(), Some("m"));
    session.press("a");
    assert_eq!(session.pending_key_and_count(), None);
    session.press("G'");
    assert_eq!(session.pending_key_and_count().as_deref(), Some("'"));
    session.press("a");
    assert_eq!(session.first_line(), third_page);
    assert_eq!(session.command_box(), "closed");
}

#[test]
fn a_mark_in_the_shown_chapter_and_one_in_another_chapter_are_both_reached() {
    let mut session = TestSession::open();
    session.press("jmajjmb]]mc");
    session.press("'a");
    let page_of_a = session.place();
    session.press("'b");
    assert!(session.place() > page_of_a);
    assert_eq!(session.chapter(), 0);
    session.press("'c");
    assert_eq!(session.first_line(), "The Crossing");
    session.press("'a");
    assert_eq!(session.place(), page_of_a);
}

#[test]
fn a_mark_that_is_not_set_is_an_error_that_keeps_the_typed_keys() {
    let mut session = TestSession::open();
    session.press("j");
    let second_page = session.first_line();
    session.press("'a");
    assert_eq!(session.command_box(), "'a, error: mark not set");
    assert_eq!(session.first_line(), second_page);
    session.press("j");
    assert_eq!(session.command_box(), "closed");
    session.run("jump b");
    assert_eq!(session.command_box(), ":jump b, error: mark not set");
}

#[test]
fn a_capital_or_a_digit_after_m_or_a_quote_drops_the_pending_key() {
    let mut session = TestSession::open();
    for keys in ["mA", "'A", "m1", "'1"] {
        session.press(keys);
        assert_eq!(session.pending_key_and_count(), None, "{keys}");
        assert_eq!(session.command_box(), "closed", "{keys}");
    }
    assert_eq!(session.marks(), "");
}

#[test]
fn m_on_a_used_letter_moves_the_mark() {
    let mut session = TestSession::open();
    session.press("majjma");
    let third_page = session.first_line();
    session.press("gg'a");
    assert_eq!(session.first_line(), third_page);
    assert_eq!(session.marks(), "a");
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
fn marks_are_saved_for_each_book() {
    let mut session = TestSession::open();
    session.press("jjma]]mb");
    session.wait(Duration::from_secs(1));
    let mut started_again = session.start_again();
    assert_eq!(started_again.marks(), "ab");
    started_again.press("'a");
    session.press("'a");
    assert_eq!(started_again.place(), session.place());
    let mut another_book = session.open_another_book(&test_book::zipped("page-structure"));
    assert_eq!(another_book.marks(), "");
}

#[test]
fn a_deleted_mark_is_gone_after_a_restart() {
    let mut session = TestSession::open();
    session.press("mamb");
    session.run("delmarks a");
    session.press("q");
    assert_eq!(session.start_again().marks(), "b");
}

#[test]
fn a_mark_past_the_end_of_a_changed_file_lands_on_the_last_page() {
    let mut last_page_of_shorter_book = TestSession::open_book("page-structure");
    last_page_of_shorter_book.press("G");
    let mut session = TestSession::open();
    session.press("Gmaggq");
    std::fs::copy(last_page_of_shorter_book.book_path(), session.book_path()).unwrap();
    let mut started_again = session.start_again();
    started_again.press("'a");
    assert_eq!(started_again.lines(), last_page_of_shorter_book.lines());
}

#[test]
fn a_count_before_a_percent_sign_goes_to_that_percent_of_the_book() {
    let mut session = TestSession::open();
    session.press("30%");
    assert_eq!(session.chapter(), 0);
    assert_ne!(session.first_line(), "The Harbour");
    let place_at_30_percent = session.place();
    session.press("50%");
    assert!(session.place() > place_at_30_percent);
    session.press("90%");
    assert_eq!(session.chapter(), 1);
    session.press("100%");
    let page_at_100_percent = session.lines();
    session.press("G");
    assert_eq!(session.lines(), page_at_100_percent);
    session.run("percent 0");
    assert_eq!(session.first_line(), "The Harbour");
}

#[test]
fn a_percent_sign_with_no_count_or_a_count_past_100_does_nothing() {
    let mut session = TestSession::open();
    session.press("j");
    let second_page = session.first_line();
    session.press("%");
    assert_eq!(session.first_line(), second_page);
    session.press("101%");
    assert_eq!(session.first_line(), second_page);
    assert_eq!(session.pending_key_and_count(), None);
    assert_eq!(session.command_box(), "closed");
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
fn the_keys_that_move_through_the_book_do_nothing_in_the_empty_window() {
    let mut session = TestSession::start(
        Start::Path(test_folder::empty().join("no-such-book.epub")),
        &test_folder::empty(),
    );
    session.press("]][[Gggma'a''50%");
    session.press_control('o');
    session.press_control('i');
    assert!(session.view().command_box.is_none());
    assert!(session.view().hints_of_the_empty_window.is_some());
}

#[test]
fn a_search_goes_to_the_first_match_from_the_place_and_counts_the_matches() {
    let mut session = TestSession::open();
    session.search("island");
    assert_eq!(session.chapter(), 2);
    assert_eq!(session.command_box(), "/island, match 1 of 2");
    assert_eq!(session.marked_matches(), ["Island, current", "island"]);
}

#[test]
fn the_typed_search_shows_in_the_command_box_with_no_grey_part() {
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
fn a_search_in_lowercase_finds_any_case_and_one_with_a_capital_only_that_case() {
    let mut session = TestSession::open();
    session.search("Island");
    assert_eq!(session.command_box(), "/Island, match 1 of 1");
    assert_eq!(session.marked_matches(), ["Island, current"]);
}

#[test]
fn a_search_finds_a_word_across_a_hyphen_and_a_line_break_that_the_layout_added() {
    let mut session = TestSession::open();
    assert!(
        session.lines().contains(
            &"Paragraph 3 of the harbour. The wind came round to the west be-".to_string()
        )
    );
    session.search("west before noon");
    assert_eq!(
        session.marked_matches(),
        ["west before noon, current", "west be- fore noon"]
    );
}

#[test]
fn a_search_with_no_match_keeps_the_place_and_shows_an_error() {
    let mut session = TestSession::open();
    session.press("j");
    let place = session.place();
    session.search("Jabberwock");
    assert_eq!(session.command_box(), "/Jabberwock, error: not found");
    assert_eq!(session.place(), place);
    assert!(session.marked_matches().is_empty());
    session.press("n");
    assert_eq!(session.place(), place);
}

#[test]
fn n_and_capital_n_go_to_the_next_and_the_previous_match() {
    let mut session = TestSession::open();
    session.search("island");
    session.press("n");
    assert_eq!(session.command_box(), "/island, match 2 of 2");
    assert_eq!(session.marked_matches(), ["Island", "island, current"]);
    session.press("N");
    assert_eq!(session.command_box(), "/island, match 1 of 2");
    assert_eq!(session.marked_matches(), ["Island, current", "island"]);
}

#[test]
fn n_at_the_last_match_goes_to_the_first_with_a_message_and_capital_n_mirrors_it() {
    let mut session = TestSession::open();
    session.search("island");
    session.press("n");
    session.press("n");
    assert_eq!(
        session.command_box(),
        "message: search continued from the start"
    );
    assert_eq!(session.marked_matches(), ["Island, current", "island"]);
    session.press("N");
    assert_eq!(
        session.command_box(),
        "message: search continued from the end"
    );
    assert_eq!(session.marked_matches(), ["Island", "island, current"]);
}

#[test]
fn a_search_past_the_last_match_of_the_book_goes_to_the_first() {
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
fn a_count_before_n_passes_that_many_matches() {
    let mut session = TestSession::open();
    session.search("crossing");
    session.press("3n");
    assert_eq!(session.command_box(), "/crossing, match 4 of 15");
}

#[test]
fn a_search_and_each_n_are_jumps() {
    let mut session = TestSession::open();
    session.search("Paragraph 12 of the");
    let page_of_the_first_match = session.first_line();
    assert_ne!(page_of_the_first_match, "The Harbour");
    assert_eq!(session.chapter(), 0);
    session.press("n");
    assert_eq!(session.chapter(), 1);
    session.press_control('o');
    assert_eq!(session.first_line(), page_of_the_first_match);
    session.press_control('o');
    assert_eq!(session.first_line(), "The Harbour");
}

#[test]
fn n_counts_from_the_shown_page_when_the_current_match_is_on_another() {
    let mut session = TestSession::open();
    session.search("harbour lay");
    let match_count_of_the_book = 15;
    assert_eq!(
        session.command_box(),
        format!("/harbour lay, match 1 of {match_count_of_the_book}")
    );
    session.press("G");
    session.press("N");
    assert_eq!(
        session.command_box(),
        format!("/harbour lay, match {match_count_of_the_book} of {match_count_of_the_book}")
    );
    assert_eq!(session.chapter(), 1);
    session.press("gg");
    session.press("n");
    assert_eq!(
        session.command_box(),
        format!("/harbour lay, match 1 of {match_count_of_the_book}")
    );
}

#[test]
fn escape_clears_the_marked_matches_and_n_marks_them_again() {
    let mut session = TestSession::open();
    session.search("island");
    session.press_key(Key::Escape);
    assert!(session.marked_matches().is_empty());
    assert_eq!(session.command_box(), "closed");
    session.press("n");
    assert_eq!(session.marked_matches(), ["Island", "island, current"]);
}

#[test]
fn the_count_goes_away_on_the_next_key_and_the_matches_stay_marked() {
    let mut session = TestSession::open();
    session.search("island");
    session.press_control('g');
    session.press_key(Key::Escape);
    session.search("island");
    session.press("m");
    assert_eq!(session.command_box(), "closed");
    assert_eq!(session.marked_matches(), ["Island, current", "island"]);
}

#[test]
fn search_runs_by_its_name_with_its_text() {
    let mut session = TestSession::open();
    session.run("search island");
    assert_eq!(session.chapter(), 2);
    assert_eq!(session.command_box(), ":search island, match 1 of 2");
    session.run("next-match");
    assert_eq!(session.marked_matches(), ["Island", "island, current"]);
    session.run("previous-match");
    assert_eq!(session.marked_matches(), ["Island, current", "island"]);
    session.run("search");
    assert_eq!(
        session.command_box(),
        ":search, error: a search needs its text"
    );
}

#[test]
fn first_match_and_count_of_every_match_show_right_after_enter() {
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
    session.turn_the_wheel(
        WheelDirection::AwayFromTheUser,
        KeyHeldWithTheWheel::Control,
    );
    assert!(session.text_size() > text_size);
    assert_eq!(session.command_box(), "/quay, match 2 of 16");
}

#[test]
fn the_matches_mark_the_right_characters_after_a_change_of_the_column() {
    let mut session = TestSession::open_book("css-short-list");
    session.search("pilot");
    assert_eq!(session.marked_matches(), ["pilot, current"]);
    session.send(Event::Resized(WindowSize {
        width: Pixels(300.0),
        height: WINDOW.height,
    }));
    assert!(
        session
            .lines()
            .join(" ")
            .contains("the long table of signals")
    );
    assert_eq!(session.marked_matches(), ["pi- lot, current"]);
    assert_eq!(session.command_box(), "/pilot, match 1 of 1");
}

#[test]
fn a_search_in_the_empty_window_does_nothing() {
    let mut session = TestSession::start(Start::LastBook, &test_folder::empty());
    for key in [Key::Character('/'), Key::Character('a'), Key::Enter] {
        session.press_key(key);
    }
    assert!(session.view().command_box.is_none());
}

#[test]
fn n_pressed_again_before_the_page_of_its_match_shows_counts_from_that_match() {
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

const BOOK_OF_LINKS: &str = "links";
const CHAPTER_OF_THE_INDEX: usize = 0;
const CHAPTER_OF_THE_COAST: usize = 1;
const CHAPTER_OF_THE_GAZETTEER: usize = 2;
const LABEL_OF_THE_LINK_TO_THE_LIGHTHOUSE: &str = "a";
const LABEL_OF_THE_WEB_LINK: &str = "b";
const LABEL_OF_THE_LINK_TO_A_MISSING_CHAPTER: &str = "c";
const LABEL_OF_THE_LINK_TO_A_MISSING_ANCHOR: &str = "d";
const LABEL_OF_THE_LINK_TO_THE_GAZETTEER: &str = "e";
const LABEL_OF_THE_LINK_TO_THE_LAST_ENTRY: &str = "f";
const ERROR_OF_A_LINK_WITH_NO_TARGET: &str = "error: the link's target is not in the book";

#[test]
fn f_shows_a_link_label_of_one_letter_for_each_link_of_the_page() {
    let mut session = TestSession::open_book(BOOK_OF_LINKS);
    assert_eq!(session.link_labels(), None);
    session.press("f");
    assert_eq!(
        session.link_labels().unwrap(),
        [
            "a the lighthouse",
            "b tide tables",
            "c the lost chart",
            "d torn note",
            "e the gazetteer",
            "f the last entry",
        ]
    );
}

#[test]
fn escape_or_a_key_that_fits_no_link_label_leaves_link_mode_and_does_nothing_else() {
    let mut session = TestSession::open_book(BOOK_OF_LINKS);
    let place = session.place();
    session.press("f");
    session.press_key(Key::Escape);
    assert_eq!(session.link_labels(), None);
    session.press("fj");
    assert_eq!(session.link_labels(), None);
    session.press("f");
    session.press_key(Key::Enter);
    assert_eq!(session.link_labels(), None);
    assert_eq!(session.place(), place);
    assert_eq!(session.command_box(), "closed");
}

#[test]
fn the_letter_of_a_link_label_follows_the_link_to_its_anchor_as_a_jump() {
    let mut session = TestSession::open_book(BOOK_OF_LINKS);
    let place_of_the_index = session.place();
    session.follow(LABEL_OF_THE_LINK_TO_THE_LIGHTHOUSE);
    assert_eq!(session.link_labels(), None);
    assert_eq!(session.chapter(), CHAPTER_OF_THE_COAST);
    assert_ne!(session.first_line(), "The Coast");
    assert!(session.lines().contains(&"The Lighthouse".to_string()));
    session.press_control('o');
    assert_eq!(session.place(), place_of_the_index);
}

#[test]
fn a_link_to_a_chapter_goes_to_its_first_page() {
    let mut session = TestSession::open_book(BOOK_OF_LINKS);
    session.follow(LABEL_OF_THE_LINK_TO_THE_GAZETTEER);
    assert_eq!(session.chapter(), CHAPTER_OF_THE_GAZETTEER);
    assert_eq!(session.first_line(), "The Gazetteer");
}

#[test]
fn a_link_to_an_anchor_of_the_shown_chapter_is_a_jump_too() {
    let mut session = TestSession::open_book(BOOK_OF_LINKS);
    session.follow(LABEL_OF_THE_LINK_TO_THE_LAST_ENTRY);
    assert_eq!(session.chapter(), CHAPTER_OF_THE_INDEX);
    assert_eq!(session.command_box(), "closed");
    session.follow(LABEL_OF_THE_LINK_TO_THE_GAZETTEER);
    session.press_control('o');
    session.press_control('o');
    assert_eq!(session.chapter(), CHAPTER_OF_THE_INDEX);
}

#[test]
fn a_web_link_asks_for_its_address_to_be_opened_and_keeps_the_place() {
    let mut session = TestSession::open_book(BOOK_OF_LINKS);
    let place = session.place();
    let response = session.follow(LABEL_OF_THE_WEB_LINK);
    assert_eq!(
        response.web_address_to_open,
        Some(crate::WebAddress("https://example.org/tides".to_string()))
    );
    assert_eq!(session.place(), place);
    assert_eq!(session.link_labels(), None);
    assert_eq!(session.press_key(Key::Escape).web_address_to_open, None);
}

#[test]
fn a_link_whose_target_is_missing_shows_an_error_and_keeps_the_place() {
    for label in [
        LABEL_OF_THE_LINK_TO_A_MISSING_CHAPTER,
        LABEL_OF_THE_LINK_TO_A_MISSING_ANCHOR,
    ] {
        let mut session = TestSession::open_book(BOOK_OF_LINKS);
        let place = session.place();
        let first_line = session.first_line();
        session.follow(label);
        assert_eq!(session.command_box(), ERROR_OF_A_LINK_WITH_NO_TARGET);
        assert_eq!(session.place(), place);
        assert_eq!(session.first_line(), first_line);
        session.press_control('o');
        assert_eq!(session.place(), place);
        assert_eq!(session.command_box(), "closed");
    }
}

#[test]
fn past_26_links_every_link_label_has_two_letters_and_the_last_letter_follows() {
    let mut session = TestSession::open_book(BOOK_OF_LINKS);
    session.follow(LABEL_OF_THE_LINK_TO_THE_GAZETTEER);
    session.press("f");
    let labels = session.link_labels().unwrap();
    assert_eq!(labels.len(), 27);
    assert_eq!(labels[0], "aa Aldport");
    assert_eq!(labels[25], "az Ashby");
    assert_eq!(labels[26], "ba Byre");
    session.press("b");
    assert_eq!(session.link_labels().unwrap(), ["ba Byre"]);
    assert_eq!(session.chapter(), CHAPTER_OF_THE_GAZETTEER);
    session.press("a");
    assert_eq!(session.link_labels(), None);
    assert_eq!(session.chapter(), CHAPTER_OF_THE_INDEX);
}

#[test]
fn a_click_on_a_link_follows_it_and_a_click_beside_it_does_nothing() {
    let mut session = TestSession::open_book(BOOK_OF_LINKS);
    let place = session.place();
    session.click_on_the_word("pilot");
    assert_eq!(session.place(), place);
    session.click_on_the_word("gazetteer");
    assert_eq!(session.chapter(), CHAPTER_OF_THE_GAZETTEER);
    session.press_control('o');
    assert_eq!(session.place(), place);
    let response = session.click_on_the_word("tide");
    assert_eq!(
        response.web_address_to_open,
        Some(crate::WebAddress("https://example.org/tides".to_string()))
    );
    session.click_on_the_word("lost");
    assert_eq!(session.command_box(), ERROR_OF_A_LINK_WITH_NO_TARGET);
}

#[test]
fn a_click_on_a_link_under_the_command_box_or_a_box_does_nothing() {
    let mut session = TestSession::open_book(BOOK_OF_LINKS);
    let place = session.place();
    session.press(":");
    session.click_on_the_word("gazetteer");
    assert_eq!(session.command_box(), ":[]");
    session.press_key(Key::Escape);
    session.press("t");
    session.click_on_the_word("gazetteer");
    assert!(session.view().shown_box.is_some());
    assert_eq!(session.place(), place);
}

#[test]
fn a_click_on_a_link_while_link_labels_show_follows_it_and_leaves_link_mode() {
    let mut session = TestSession::open_book(BOOK_OF_LINKS);
    session.press("f");
    session.click_on_the_word("gazetteer");
    assert_eq!(session.link_labels(), None);
    assert_eq!(session.chapter(), CHAPTER_OF_THE_GAZETTEER);
}

#[test]
fn links_runs_by_its_name() {
    let mut session = TestSession::open_book(BOOK_OF_LINKS);
    session.run("links");
    assert_eq!(session.link_labels().unwrap().len(), 6);
}

#[test]
fn f_on_a_page_with_no_link_or_in_the_empty_window_does_nothing() {
    let mut session = TestSession::open();
    session.press("f");
    assert_eq!(session.link_labels(), None);
    session.press("j");
    assert_ne!(session.first_line(), "The Harbour");
    let mut session = TestSession::start(Start::LastBook, &test_folder::empty());
    session.press_key(Key::Character('f'));
    assert!(session.view().link_labels.is_none());
}

#[test]
fn the_link_labels_go_away_when_the_page_is_laid_out_again() {
    let mut session = TestSession::open_book(BOOK_OF_LINKS);
    session.press("f");
    session.send(Event::Resized(NARROW_WINDOW));
    assert_eq!(session.link_labels(), None);
}

#[test]
fn v_shows_the_cursor_on_the_first_word_of_the_page() {
    let mut session = TestSession::open();
    assert_eq!(session.word_under_the_cursor(), None);
    session.press("jv");
    assert_eq!(session.word_under_the_cursor().as_deref(), Some("again,"));
    assert_eq!(session.character_under_the_cursor().as_deref(), Some("a"));
    assert_eq!(session.selected_on_the_page(), None);
}

#[test]
fn v_shows_the_cursor_on_the_search_match_when_there_is_one() {
    let mut session = TestSession::open();
    session.search("quay");
    session.press("v");
    assert_eq!(session.word_under_the_cursor().as_deref(), Some("quay,"));
    assert_eq!(session.character_under_the_cursor().as_deref(), Some("q"));
}

#[test]
fn the_visual_command_runs_by_its_name() {
    let mut session = TestSession::open();
    session.run("visual");
    assert_eq!(session.word_under_the_cursor().as_deref(), Some("The"));
}

#[test]
fn every_motion_of_visual_mode_moves_the_cursor() {
    let mut session = TestSession::open();
    session.press("v");
    let mut after = |keys: &str| {
        session.press(keys);
        (
            session.word_under_the_cursor().unwrap(),
            session.character_under_the_cursor().unwrap(),
        )
    };
    let on = |word: &str, character: &str| (word.to_string(), character.to_string());
    assert_eq!(after("w"), on("Harbour", "H"));
    assert_eq!(after("e"), on("Harbour", "r"));
    assert_eq!(after("b"), on("Harbour", "H"));
    assert_eq!(after("2l"), on("Harbour", "r"));
    assert_eq!(after("h"), on("Harbour", "a"));
    assert_eq!(after("0"), on("The", "T"));
    assert_eq!(after("j"), on("Paragraph", "P"));
    assert_eq!(after("$"), on("and", "d"));
    assert_eq!(after("3j"), on("it.", "."));
    assert_eq!(after("}"), on("Paragraph", "P"));
    assert_eq!(after("3w"), on("the", "t"));
    assert_eq!(after("{"), on("Paragraph", "P"));
    assert_eq!(after("2{"), on("The", "T"));
    assert_eq!(after("k"), on("The", "T"));
}

#[test]
fn a_motion_past_the_last_line_turns_the_page_and_lands_on_its_first_line() {
    let mut session = TestSession::open();
    session.press("v19j");
    assert_eq!(session.first_line(), "The Harbour");
    assert_eq!(session.word_under_the_cursor().as_deref(), Some("it."));
    session.press("j");
    assert_eq!(
        session.first_line(),
        "again, though everyone had an opinion."
    );
    assert_eq!(session.word_under_the_cursor().as_deref(), Some("again,"));
    session.press("k");
    assert_eq!(session.first_line(), "The Harbour");
    assert_eq!(session.word_under_the_cursor().as_deref(), Some("it."));
}

#[test]
fn a_motion_past_the_end_of_a_chapter_lands_in_the_next_chapter() {
    let mut session = TestSession::open();
    session.press("v999j");
    assert_eq!(session.chapter(), 1);
    assert_eq!(session.first_line(), "The Crossing");
    assert_eq!(session.word_under_the_cursor().as_deref(), Some("The"));
    session.press("h");
    assert_eq!(session.chapter(), 0);
    assert_eq!(session.character_under_the_cursor().as_deref(), Some("."));
    session.press("lk");
    assert_eq!(session.chapter(), 0);
    assert_ne!(session.word_under_the_cursor(), None);
}

#[test]
fn no_motion_leaves_the_book_at_its_ends() {
    let mut session = TestSession::open();
    session.press("vk");
    assert_eq!(session.word_under_the_cursor().as_deref(), Some("The"));
    session.press("h{b");
    assert_eq!(session.character_under_the_cursor().as_deref(), Some("T"));
}

#[test]
fn v_selects_by_character_and_y_copies_and_leaves() {
    let mut session = TestSession::open();
    session.press("vv");
    assert_eq!(session.selected_on_the_page().as_deref(), Some("T"));
    session.press("2e");
    assert_eq!(
        session.selected_on_the_page().as_deref(),
        Some("The Harbour")
    );
    assert_eq!(session.copy().as_deref(), Some("The Harbour"));
    assert_eq!(session.word_under_the_cursor(), None);
    assert_eq!(session.selected_on_the_page(), None);
}

#[test]
fn y_with_no_selection_copies_nothing_and_leaves() {
    let mut session = TestSession::open();
    session.press("v");
    assert_eq!(session.copy(), None);
    assert_eq!(session.word_under_the_cursor(), None);
}

#[test]
fn copied_lines_are_running_text_with_no_hyphen_that_the_layout_added() {
    let mut session = TestSession::open();
    session.search("west be");
    session.press("n");
    assert!(
        session.lines().contains(
            &"Paragraph 3 of the harbour. The wind came round to the west be-".to_string()
        )
    );
    session.press("vv2ew");
    assert_eq!(
        session.selected_on_the_page().as_deref(),
        Some("west be fore n")
    );
    assert_eq!(session.copy().as_deref(), Some("west before n"));
}

#[test]
fn capital_v_selects_whole_lines_and_copies_them_as_running_text() {
    let mut session = TestSession::open();
    session.press("vj3wV");
    assert_eq!(
        session.selected_on_the_page().as_deref(),
        Some("Paragraph 1 of the harbour. A boy sat on a coil of rope and")
    );
    session.press("j");
    assert_eq!(
        session.copy().as_deref(),
        Some(
            "Paragraph 1 of the harbour. A boy sat on a coil of rope and \
             counted the masts, as he had done every day since the spring. The"
        )
    );
}

#[test]
fn two_copied_blocks_are_set_apart_by_a_line_break() {
    let mut session = TestSession::open();
    session.press("vVj");
    assert_eq!(
        session.copy().as_deref(),
        Some("The Harbour\nParagraph 1 of the harbour. A boy sat on a coil of rope and")
    );
}

#[test]
fn the_key_of_the_selection_drops_it_and_the_other_key_switches_its_kind() {
    let mut session = TestSession::open();
    session.press("vjvw");
    assert_eq!(
        session.selected_on_the_page().as_deref(),
        Some("Paragraph 1")
    );
    session.press("V");
    assert_eq!(
        session.selected_on_the_page().as_deref(),
        Some("Paragraph 1 of the harbour. A boy sat on a coil of rope and")
    );
    session.press("v");
    assert_eq!(
        session.selected_on_the_page().as_deref(),
        Some("Paragraph 1")
    );
    session.press("v");
    assert_eq!(session.selected_on_the_page(), None);
    assert_eq!(session.word_under_the_cursor().as_deref(), Some("1"));
}

#[test]
fn o_moves_the_cursor_to_the_other_end_of_the_selection() {
    let mut session = TestSession::open();
    session.press("vwvw");
    assert_eq!(session.selected_on_the_page().as_deref(), Some("Harbour P"));
    session.press("o");
    assert_eq!(session.word_under_the_cursor().as_deref(), Some("Harbour"));
    session.press("b");
    assert_eq!(
        session.selected_on_the_page().as_deref(),
        Some("The Harbour P")
    );
}

#[test]
fn a_selection_runs_across_pages_and_chapters() {
    let mut session = TestSession::open();
    session.press("vwv999j");
    assert_eq!(session.chapter(), 1);
    assert_eq!(session.selected_on_the_page().as_deref(), Some("T"));
    session.press("e");
    let copied = session.copy().unwrap();
    assert!(
        copied.starts_with("Harbour\nParagraph 1 of the harbour. A boy"),
        "{copied}"
    );
    assert!(copied.ends_with(".\nThe"), "{copied}");
}

#[test]
fn o_goes_to_the_other_end_in_another_chapter() {
    let mut session = TestSession::open();
    session.press("vwv999jo");
    assert_eq!(session.chapter(), 0);
    assert_eq!(session.first_line(), "The Harbour");
    assert_eq!(session.word_under_the_cursor().as_deref(), Some("Harbour"));
    assert!(
        session
            .selected_on_the_page()
            .unwrap()
            .starts_with("Harbour Paragraph 1")
    );
}

#[test]
fn escape_leaves_visual_mode_at_any_step() {
    let mut session = TestSession::open();
    session.press("vv2w");
    session.press_key(Key::Escape);
    assert_eq!(session.word_under_the_cursor(), None);
    assert_eq!(session.selected_on_the_page(), None);
    session.press("j");
    assert_eq!(
        session.first_line(),
        "again, though everyone had an opinion."
    );
}

#[test]
fn the_keys_of_normal_mode_left_out_of_visual_mode_do_nothing_in_it() {
    let mut session = TestSession::open();
    session.press("Gggvwv");
    let page = session.lines();
    let cursor = session.view().cursor;
    let selected = session.selected_on_the_page();
    let does_nothing = |session: &mut TestSession| {
        assert_eq!(session.view().shown_box, None);
        assert_eq!(session.view().link_labels, None);
        assert_eq!(session.command_box(), "closed");
        assert_eq!(session.lines(), page);
        assert_eq!(session.view().cursor, cursor);
        assert_eq!(session.selected_on_the_page(), selected);
        assert_eq!(session.marks(), "");
    };
    for keys in ["ma", "'a", "''", ":", "t", "f", "q"] {
        for character in keys.chars() {
            let response = session.press_key(Key::Character(character));
            assert!(!response.should_quit);
        }
        does_nothing(&mut session);
    }
    for character in ['o', 'i'] {
        assert!(!session.press_control(character).should_quit);
        does_nothing(&mut session);
    }
}

#[test]
fn gg_capital_g_and_double_brackets_move_the_cursor_as_far_as_in_normal_mode() {
    let mut session = TestSession::open();
    session.press("v3wG");
    assert_eq!(session.chapter(), 2);
    assert_eq!(session.word_under_the_cursor().as_deref(), Some("sand."));
    assert_eq!(session.character_under_the_cursor().as_deref(), Some("."));
    session.press("gg");
    assert_eq!(session.chapter(), 0);
    assert_eq!(session.first_line(), "The Harbour");
    assert_eq!(session.character_under_the_cursor().as_deref(), Some("T"));
    session.press("]]");
    assert_eq!(session.chapter(), 1);
    assert_eq!(session.first_line(), "The Crossing");
    assert_eq!(session.character_under_the_cursor().as_deref(), Some("T"));
    session.press("[[");
    assert_eq!(session.chapter(), 0);
    assert_eq!(session.character_under_the_cursor().as_deref(), Some("T"));
    session.press("3]]");
    assert_eq!(session.chapter(), 2);
    assert_eq!(session.first_line(), "The Island");
    assert_eq!(session.character_under_the_cursor().as_deref(), Some("T"));
}

#[test]
fn a_count_before_gg_or_capital_g_does_nothing_in_visual_mode() {
    let mut session = TestSession::open();
    session.press("vw");
    let cursor = session.view().cursor;
    session.press("5G5gg");
    assert_eq!(session.chapter(), 0);
    assert_eq!(session.view().cursor, cursor);
    assert_eq!(session.pending_key_and_count(), None);
}

#[test]
fn a_count_before_a_percent_sign_moves_the_cursor_to_that_percent_of_the_book() {
    let mut in_normal_mode = TestSession::open();
    in_normal_mode.press("50%");
    let mut session = TestSession::open();
    session.press("v50%");
    assert_eq!(session.place(), in_normal_mode.place());
    assert_eq!(session.lines(), in_normal_mode.lines());
    let cursor = session.view().cursor.unwrap();
    assert!(cursor.start >= session.place().characters_from_chapter_start);
    session.press("%101%");
    assert_eq!(session.view().cursor, Some(cursor));
}

#[test]
fn v_capital_g_and_y_copy_everything_to_the_last_character_of_the_book() {
    let mut session = TestSession::open();
    session.press("]]vvG");
    let copied = session.copy().unwrap();
    assert!(
        copied.starts_with("The Crossing\nParagraph 1 of the crossing."),
        "{copied}"
    );
    assert!(
        copied.ends_with("They found cafés where they had expected only sand."),
        "{copied}"
    );
}

#[test]
fn a_far_motion_of_visual_mode_is_a_jump_that_ctrl_o_goes_back_from_after_escape() {
    let mut session = TestSession::open();
    session.press("j");
    let page_left = session.lines();
    session.press("vG");
    session.press_key(Key::Escape);
    session.press_control('o');
    assert_eq!(session.lines(), page_left);
    assert_eq!(session.word_under_the_cursor(), None);
}

fn half_rows_on_page(session: &mut TestSession) -> usize {
    let text_size = session.text_size();
    let settings = session.view().settings;
    let page_settings = PageSettings {
        window_width: WINDOW.width,
        window_height: WINDOW.height,
        line_spacing: settings.line_spacing,
        vertical_margin_in_lines: settings.vertical_margin_in_lines,
    };
    layout::rows_on_a_page(text_size, &page_settings) / 2
}

#[test]
fn ctrl_d_and_ctrl_u_move_the_cursor_by_half_the_lines_of_a_page() {
    let mut session = TestSession::open();
    let half = half_rows_on_page(&mut session);
    assert!(half > 1);
    let mut by_lines = TestSession::open();
    let mut is_where_lines_take_it = |session: &mut TestSession, lines: &str| {
        by_lines.press(lines);
        assert_eq!(session.view().cursor, by_lines.view().cursor);
        assert_eq!(
            session.selected_on_the_page(),
            by_lines.selected_on_the_page()
        );
        assert_eq!(session.lines(), by_lines.lines());
    };
    session.press("vv");
    session.press_control('d');
    is_where_lines_take_it(&mut session, &format!("vv{half}j"));
    session.press("2");
    session.press_control('d');
    is_where_lines_take_it(&mut session, &format!("{}j", 2 * half));
    session.press_control('u');
    is_where_lines_take_it(&mut session, &format!("{half}k"));
}

#[test]
fn ctrl_d_past_the_end_of_a_chapter_stops_on_its_first_line_and_is_no_jump() {
    let mut session = TestSession::open();
    session.press("v99");
    session.press_control('d');
    assert_eq!(session.chapter(), 1);
    assert_eq!(session.first_line(), "The Crossing");
    assert_eq!(session.word_under_the_cursor().as_deref(), Some("The"));
    session.press_control('u');
    assert_eq!(session.chapter(), 0);
    assert_ne!(session.word_under_the_cursor(), None);
    session.press_control('d');
    session.press_key(Key::Escape);
    session.press_control('o');
    assert_eq!(session.first_line(), "The Crossing");
}

#[test]
fn the_wheel_in_visual_mode_turns_a_page_and_puts_the_cursor_on_its_first_character() {
    let mut session = TestSession::open();
    session.press("vwv");
    session.turn_the_wheel(WheelDirection::TowardsTheUser, KeyHeldWithTheWheel::None);
    assert_eq!(
        session.first_line(),
        "again, though everyone had an opinion."
    );
    assert_eq!(session.character_under_the_cursor().as_deref(), Some("a"));
    assert_eq!(session.selected_on_the_page().as_deref(), Some("a"));
    session.turn_the_wheel(WheelDirection::AwayFromTheUser, KeyHeldWithTheWheel::None);
    assert_eq!(session.first_line(), "The Harbour");
    assert_eq!(session.character_under_the_cursor().as_deref(), Some("T"));
    assert_eq!(session.selected_on_the_page().as_deref(), Some("The H"));
    session.turn_the_wheel(WheelDirection::TowardsTheUser, KeyHeldWithTheWheel::None);
    session.press_key(Key::Escape);
    session.press_control('o');
    assert_eq!(
        session.first_line(),
        "again, though everyone had an opinion."
    );
}

#[test]
fn the_look_keys_and_the_wheel_with_control_keep_the_cursor_and_the_selection() {
    let mut session = TestSession::open();
    session.press("vwv2w");
    let cursor = session.view().cursor;
    let selected = session.selected_on_the_page();
    assert_eq!(selected.as_deref(), Some("Harbour Paragraph 1"));
    let keeps_them = |session: &TestSession| {
        assert_eq!(session.view().cursor, cursor);
        assert_eq!(session.selected_on_the_page(), selected);
    };
    session.press("+");
    assert_eq!(session.text_size(), Pixels(20.0));
    keeps_them(&session);
    session.press("-");
    assert_eq!(session.text_size(), Pixels(18.0));
    keeps_them(&session);
    let theme = session.view().theme;
    session.press_control('r');
    assert_ne!(session.view().theme, theme);
    keeps_them(&session);
    assert!(
        session
            .press_key(Key::Character('F'))
            .should_toggle_fullscreen
    );
    keeps_them(&session);
    session.press_control('g');
    assert!(matches!(
        session.view().shown_box,
        Some(ShownBox::Position(_))
    ));
    keeps_them(&session);
    session.turn_the_wheel(
        WheelDirection::AwayFromTheUser,
        KeyHeldWithTheWheel::Control,
    );
    assert_eq!(session.text_size(), Pixels(20.0));
    keeps_them(&session);
}

const WINDOW_TALL_ENOUGH_FOR_EVERY_KEY: WindowSize = WindowSize {
    width: Pixels(900.0),
    height: Pixels(1400.0),
};

fn rows_of_the_keys_box(session: &TestSession) -> Vec<String> {
    let Some(ShownBox::Keys(keys_box)) = session.view().shown_box else {
        return Vec::new();
    };
    keys_box
        .shown_rows
        .iter()
        .map(|row| match row {
            KeysBoxRow::GroupName(name) => name.to_string(),
            KeysBoxRow::Keys {
                keys,
                what_the_keys_do,
            } => {
                let squares: Vec<&str> = keys
                    .iter()
                    .map(|keys_of_a_binding| keys_of_a_binding.in_the_square.as_str())
                    .collect();
                format!("  {}: {what_the_keys_do}", squares.join(" "))
            }
        })
        .collect()
}

#[test]
fn the_keys_box_of_visual_mode_lists_the_new_keys_in_their_groups() {
    let mut session = TestSession::open();
    session.send(Event::Resized(WINDOW_TALL_ENOUGH_FOR_EVERY_KEY));
    session.press("v?");
    assert_eq!(
        rows_of_the_keys_box(&session),
        [
            "Cursor",
            "  h l: character",
            "  w b e: word",
            "  j k: line",
            "  0 $: ends of the line",
            "  { }: paragraph",
            "  Ctrl-d Ctrl-u: half a page down, up",
            "  gg G: start, end of the book",
            "  ]] [[: next, previous chapter",
            "  N%: percent of the book",
            "  / n N: search",
            "Selection",
            "  v: select by character",
            "  V: select by line",
            "  o: other end",
            "  y: copy and leave",
            "  Esc: leave",
            "Boxes",
            "  Ctrl-g: position",
            "Look",
            "  + -: larger, smaller text",
            "  Ctrl-r: switch the theme",
            "  F: fullscreen",
        ]
    );
}

#[test]
fn a_search_in_visual_mode_moves_the_cursor_and_stretches_the_selection() {
    let mut session = TestSession::open();
    session.press("vv");
    session.search("coil");
    assert_eq!(session.word_under_the_cursor().as_deref(), Some("coil"));
    assert_eq!(
        session.selected_on_the_page().as_deref(),
        Some("The Harbour Paragraph 1 of the harbour. A boy sat on a c")
    );
    session.press("n");
    assert_eq!(session.word_under_the_cursor().as_deref(), Some("coil"));
    assert!(session.selected_on_the_page().unwrap().len() > 500);
    session.press("N");
    assert_eq!(
        session.selected_on_the_page().as_deref(),
        Some("The Harbour Paragraph 1 of the harbour. A boy sat on a c")
    );
}

#[test]
fn the_cursor_keeps_its_character_when_the_window_changes() {
    let mut session = TestSession::open();
    session.press("v30j");
    let cursor_before = session.view().cursor;
    session.send(Event::Resized(WindowSize {
        width: Pixels(500.0),
        height: Pixels(300.0),
    }));
    assert_eq!(session.view().cursor, cursor_before);
    assert_ne!(session.word_under_the_cursor(), None);
}

#[test]
fn a_double_click_selects_the_word_and_enters_visual_mode() {
    let mut session = TestSession::open();
    session.double_click_on_the_word("gulls");
    assert_eq!(session.selected_on_the_page().as_deref(), Some("gulls"));
    assert_eq!(session.character_under_the_cursor().as_deref(), Some("s"));
    session.press("e");
    assert_eq!(session.copy().as_deref(), Some("gulls walked"));
}

#[test]
fn a_drag_selects_from_the_character_of_the_press_to_the_character_under_the_pointer() {
    let mut session = TestSession::open();
    session.drag_from_the_word_to_the_word("boy", "rope");
    assert_eq!(
        session.selected_on_the_page().as_deref(),
        Some("oy sat on a coil of rop")
    );
    assert_eq!(session.character_under_the_cursor().as_deref(), Some("p"));
    session.press("l");
    assert_eq!(session.copy().as_deref(), Some("oy sat on a coil of rope"));
}

#[test]
fn text_copied_after_new_window_size_is_whole_selection() {
    let mut session = TestSession::open();
    session.press("vwv999je");
    session.send(Event::Resized(NARROW_WINDOW));
    let copied = session
        .send(Event::Key(Key::Character('y')))
        .text_to_copy
        .unwrap();
    assert!(
        copied.starts_with("Harbour\nParagraph 1 of the harbour. A boy"),
        "{copied}"
    );
    assert!(copied.ends_with(".\nThe"), "{copied}");
}

#[test]
fn a_click_outside_a_selection_drops_it_and_a_click_inside_keeps_it() {
    let mut session = TestSession::open();
    session.drag_from_the_word_to_the_word("boy", "rope");
    session.click_on_the_word("coil");
    assert_ne!(session.selected_on_the_page(), None);
    session.click_on_the_word("masts,");
    assert_eq!(session.selected_on_the_page(), None);
    assert_eq!(session.word_under_the_cursor(), None);
}

#[test]
fn a_plain_click_on_text_does_nothing() {
    let mut session = TestSession::open();
    session.click_on_the_word("masts,");
    assert_eq!(session.word_under_the_cursor(), None);
    session.press("v");
    session.click_on_the_word("masts,");
    assert_eq!(session.word_under_the_cursor().as_deref(), Some("The"));
}

#[test]
fn new_book_shows_its_page_in_event_that_opens_it() {
    let mut session = TestSession::open();
    let first_line_of_the_book_before = session.first_line();
    let another_book = test_book::zipped("nested-contents");
    session.press(&format!(":open {}", another_book.display()));
    session.press_key(Key::Enter);
    assert_eq!(session.view().title, "A Year at the Harbour");
    assert_ne!(session.first_line(), first_line_of_the_book_before);
}

#[test]
fn the_config_file_sets_the_column_width_from_the_start() {
    let data_folder = test_folder::empty();
    let book_path = test_book::zipped("three-chapters");
    let widest_line = |session: &TestSession| {
        let lengths = session.lines().into_iter().map(|line| line.chars().count());
        lengths.max().unwrap()
    };
    let with_defaults = TestSession::open_at(&book_path, &data_folder, time_of_the_test());
    write_config_file(&data_folder, "column_width = 30\n");
    let with_a_narrow_column = TestSession::open_at(&book_path, &data_folder, time_of_the_test());
    assert!(widest_line(&with_defaults) > 30);
    assert!(widest_line(&with_a_narrow_column) <= 30);
    assert_eq!(with_a_narrow_column.command_box(), "closed");
}

#[test]
fn reload_reads_the_config_file_again_and_keeps_the_place() {
    let mut session = TestSession::open();
    session.press("jj");
    let place = session.place();
    let lines_before = session.lines();
    write_config_file(
        &session.data_folder,
        "column_width = 30\nline_spacing = 2\n",
    );
    session.run("reload");
    assert_eq!(session.command_box(), "closed");
    assert_eq!(session.place(), place);
    assert!(session.view().page.unwrap().start <= place.characters_from_chapter_start);
    assert!(session.lines().len() < lines_before.len());
    std::fs::remove_file(config_folder_of(&session.data_folder).join("config.toml")).unwrap();
    session.run("reload");
    assert_eq!(session.place(), place);
    assert_eq!(session.lines(), lines_before);
}

#[test]
fn a_mistake_in_the_config_file_shows_at_the_start_and_costs_only_its_own_entry() {
    let data_folder = test_folder::empty();
    write_config_file(
        &data_folder,
        "line_spacing = 2\ncolumn_width = \"wide\"\nvertical_margin = 1\n",
    );
    let session = TestSession::open_at(
        &test_book::zipped("three-chapters"),
        &data_folder,
        time_of_the_test(),
    );
    assert_eq!(
        session.command_box(),
        "error: config.toml line 2: column_width must be a number"
    );
    let settings = session.view().settings;
    assert_eq!(settings.line_spacing, 2.0);
    assert_eq!(settings.column_width_in_characters, 66);
    assert_eq!(settings.vertical_margin_in_lines, 1.0);
}

#[test]
fn reload_shows_a_mistake_as_the_start_does_and_the_next_key_removes_it() {
    let mut session = TestSession::open();
    write_config_file(&session.data_folder, "colum_width = 30\n");
    session.run("reload");
    assert_eq!(
        session.command_box(),
        "error: config.toml line 1: unknown setting colum_width"
    );
    session.press("j");
    assert_eq!(session.command_box(), "closed");
}

#[test]
fn the_error_of_the_book_shows_before_a_mistake_in_the_config_file() {
    let data_folder = test_folder::empty();
    write_config_file(&data_folder, "colum_width = 30\n");
    let missing = data_folder.join("missing.epub");
    let session = TestSession::start(Start::Path(missing), &data_folder);
    assert_eq!(session.command_box(), "error: no such file");
}

#[test]
fn a_font_of_the_system_is_taken_and_a_font_it_lacks_falls_back_to_the_shipped_font() {
    let data_folder = test_folder::empty();
    write_config_file(
        &data_folder,
        "reading_font = \"A Font Of The System\"\ncode_font = \"No Such Font\"\n",
    );
    let session = TestSession::start(Start::LastBook, &data_folder);
    let settings = session.view().settings;
    assert_eq!(settings.reading_font.0, "A Font Of The System");
    assert_eq!(settings.code_font.0, "JetBrains Mono");
    assert_eq!(
        session.command_box(),
        "error: config.toml line 2: the system has no font No Such Font"
    );
}

#[test]
fn one_notch_of_the_wheel_turns_one_page() {
    let mut session = TestSession::open();
    let first_page = session.lines();
    session.press("j");
    let second_page = session.lines();
    session.press("k");
    session.turn_the_wheel(WheelDirection::TowardsTheUser, KeyHeldWithTheWheel::None);
    assert_eq!(session.lines(), second_page);
    session.turn_the_wheel(WheelDirection::AwayFromTheUser, KeyHeldWithTheWheel::None);
    assert_eq!(session.lines(), first_page);
}

#[test]
fn several_notches_of_the_wheel_turn_as_many_pages() {
    let mut session = TestSession::open();
    session.press("jj");
    let third_page = session.lines();
    session.press("kk");
    session.send(Event::WheelTurned {
        direction: WheelDirection::TowardsTheUser,
        notches: NotchCount(2),
        held_key: KeyHeldWithTheWheel::None,
    });
    assert_eq!(session.lines(), third_page);
}

#[test]
fn the_wheel_with_control_changes_the_text_size_as_plus_and_minus_do() {
    let mut session = TestSession::open();
    session.turn_the_wheel(
        WheelDirection::AwayFromTheUser,
        KeyHeldWithTheWheel::Control,
    );
    assert_eq!(session.text_size(), Pixels(20.0));
    session.turn_the_wheel(WheelDirection::TowardsTheUser, KeyHeldWithTheWheel::Control);
    session.turn_the_wheel(WheelDirection::TowardsTheUser, KeyHeldWithTheWheel::Control);
    assert_eq!(session.text_size(), Pixels(16.0));
}

#[test]
fn the_wheel_turns_no_page_under_a_box() {
    let mut session = TestSession::open_book("nested-contents");
    let page = session.lines();
    session.press("t");
    session.turn_the_wheel(WheelDirection::TowardsTheUser, KeyHeldWithTheWheel::None);
    session.press_key(Key::Escape);
    assert_eq!(session.lines(), page);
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

const BOOK_OF_EMPTY_CHAPTERS: &str = "empty-chapters";
const BOOK_WHERE_EVERY_CHAPTER_IS_EMPTY: &str = "every-chapter-empty";
const CHAPTER_OF_THE_HARBOUR_AFTER_AN_EMPTY_ONE: usize = 1;
const CHAPTER_OF_THE_CROSSING_AFTER_AN_EMPTY_ONE: usize = 3;
const CHAPTER_OF_THE_ISLAND_AFTER_TWO_EMPTY_ONES: usize = 6;
const ERROR_OF_AN_EMPTY_BOOK: &str = "error: the book is empty";

fn recent_book_count(data_folder: &Path) -> usize {
    SavedState::in_folder(data_folder)
        .books_most_recent_first()
        .len()
}

#[test]
fn a_book_opens_on_its_first_page_that_shows_something() {
    let mut session = TestSession::open_book(BOOK_OF_EMPTY_CHAPTERS);
    assert_eq!(session.first_line(), "The Harbour");
    assert_eq!(session.chapter(), CHAPTER_OF_THE_HARBOUR_AFTER_AN_EMPTY_ONE);
}

#[test]
fn j_and_k_pass_over_empty_chapters() {
    let mut session = TestSession::open_book(BOOK_OF_EMPTY_CHAPTERS);
    session.press("k");
    assert_eq!(session.first_line(), "The Harbour");
    session.turn_to_the_page_that_starts_with("The Crossing");
    assert_eq!(
        session.chapter(),
        CHAPTER_OF_THE_CROSSING_AFTER_AN_EMPTY_ONE
    );
    session.press("k");
    assert_eq!(session.chapter(), CHAPTER_OF_THE_HARBOUR_AFTER_AN_EMPTY_ONE);
    session.turn_to_the_page_that_starts_with("The Island");
    assert_eq!(
        session.chapter(),
        CHAPTER_OF_THE_ISLAND_AFTER_TWO_EMPTY_ONES
    );
    session.press("k");
    assert_eq!(
        session.chapter(),
        CHAPTER_OF_THE_CROSSING_AFTER_AN_EMPTY_ONE
    );
}

#[test]
fn j_on_the_last_page_that_shows_something_does_nothing() {
    let mut session = TestSession::open_book(BOOK_OF_EMPTY_CHAPTERS);
    session.press(&"j".repeat(MORE_TURNS_THAN_ANY_TEST_BOOK_HAS_PAGES));
    let last_page = session.lines();
    let place_on_the_last_page = session.place();
    assert_eq!(
        session.chapter(),
        CHAPTER_OF_THE_ISLAND_AFTER_TWO_EMPTY_ONES
    );
    session.press("j");
    assert_eq!(session.lines(), last_page);
    session.press("5j");
    assert_eq!(session.lines(), last_page);
    assert_eq!(session.place(), place_on_the_last_page);
}

#[test]
fn a_count_turns_pages_across_empty_chapters() {
    let mut session = TestSession::open_book(BOOK_OF_EMPTY_CHAPTERS);
    let mut turns_to_the_island = 0;
    while session.first_line() != "The Island" {
        session.press("j");
        turns_to_the_island += 1;
    }
    session.press("gg");
    session.press(&format!("{turns_to_the_island}j"));
    assert_eq!(session.first_line(), "The Island");
    session.press(&format!("{turns_to_the_island}k"));
    assert_eq!(session.first_line(), "The Harbour");
    session.press("9k");
    assert_eq!(session.first_line(), "The Harbour");
}

#[test]
fn gg_and_capital_g_go_to_the_first_and_the_last_page_that_shows_something() {
    let mut session = TestSession::open_book(BOOK_OF_EMPTY_CHAPTERS);
    session.press(&"j".repeat(MORE_TURNS_THAN_ANY_TEST_BOOK_HAS_PAGES));
    let last_page = session.lines();
    session.press("gg");
    assert_eq!(session.first_line(), "The Harbour");
    session.press("G");
    assert_eq!(session.lines(), last_page);
    assert_ne!(session.first_line(), "The Island");
}

#[test]
fn double_brackets_pass_over_empty_chapters_and_count_only_chapters_that_show_something() {
    let mut session = TestSession::open_book(BOOK_OF_EMPTY_CHAPTERS);
    session.press("]]");
    assert_eq!(session.first_line(), "The Crossing");
    session.press("]]");
    assert_eq!(session.first_line(), "The Island");
    session.press("[[");
    assert_eq!(session.first_line(), "The Crossing");
    session.press("[[");
    assert_eq!(session.first_line(), "The Harbour");
    session.press("2]]");
    assert_eq!(session.first_line(), "The Island");
    session.press("2[[");
    assert_eq!(session.first_line(), "The Harbour");
    session.press("9]]");
    assert_eq!(session.first_line(), "The Island");
    session.press("9[[");
    assert_eq!(session.first_line(), "The Harbour");
}

#[test]
fn double_brackets_do_nothing_where_only_empty_chapters_follow() {
    let mut session = TestSession::open_book(BOOK_OF_EMPTY_CHAPTERS);
    session.press("]]j");
    let second_page_of_the_crossing = session.first_line();
    session.press("]]j");
    let second_page_of_the_island = session.first_line();
    session.press("]]");
    assert_eq!(session.first_line(), second_page_of_the_island);
    session.press_control('o');
    assert_eq!(session.first_line(), second_page_of_the_crossing);
    session.press("gg");
    session.press("[[");
    assert_eq!(session.first_line(), "The Harbour");
    session.press_control('o');
    assert_eq!(session.first_line(), second_page_of_the_crossing);
}

#[test]
fn an_entry_of_the_table_of_contents_for_an_empty_chapter_lands_on_the_next_that_shows_something() {
    let mut session = TestSession::open_book(BOOK_OF_EMPTY_CHAPTERS);
    session.press("G");
    let last_page_of_the_book = session.lines();
    session.press("gg");
    session.press("t");
    assert_eq!(
        shown_rows_of_the_table_of_contents(&session),
        [
            "> The Harbour",
            "The Crossing",
            "A Blank Leaf",
            "The Island",
            "The Back Leaf"
        ]
    );
    session.press("2j");
    session.press_key(Key::Enter);
    assert_eq!(session.first_line(), "The Island");
    session.press("t4j");
    session.press_key(Key::Enter);
    assert_eq!(session.lines(), last_page_of_the_book);
}

#[test]
fn a_saved_place_and_a_mark_in_an_empty_chapter_land_on_the_next_that_shows_something() {
    let mut session = TestSession::open();
    session.press("Gmaggq");
    let book_of_empty_chapters = test_book::zipped(BOOK_OF_EMPTY_CHAPTERS);
    std::fs::copy(&book_of_empty_chapters, session.book_path()).unwrap();
    let mut with_the_place_in_an_empty_chapter = session.start_again();
    assert_eq!(
        with_the_place_in_an_empty_chapter.first_line(),
        "The Harbour"
    );
    with_the_place_in_an_empty_chapter.press("'a");
    assert_eq!(
        with_the_place_in_an_empty_chapter.first_line(),
        "The Crossing"
    );
    with_the_place_in_an_empty_chapter.press("Gq");
    session.press("G");
    std::fs::copy(test_book::zipped("three-chapters"), session.book_path()).unwrap();
    std::fs::copy(&book_of_empty_chapters, session.book_path()).unwrap();
    assert_eq!(
        session.start_again().chapter(),
        CHAPTER_OF_THE_ISLAND_AFTER_TWO_EMPTY_ONES
    );
}

#[test]
fn a_motion_of_visual_mode_passes_over_empty_chapters_and_stays_in_the_book() {
    let mut session = TestSession::open_book(BOOK_OF_EMPTY_CHAPTERS);
    session.press("vk");
    assert_eq!(session.word_under_the_cursor().as_deref(), Some("The"));
    assert_eq!(session.first_line(), "The Harbour");
    session.press("999j");
    assert_eq!(session.first_line(), "The Crossing");
    assert_eq!(session.word_under_the_cursor().as_deref(), Some("The"));
    session.press("h");
    assert_eq!(session.chapter(), CHAPTER_OF_THE_HARBOUR_AFTER_AN_EMPTY_ONE);
    assert_eq!(session.character_under_the_cursor().as_deref(), Some("."));
    session.press_key(Key::Escape);
    session.press("Gv999j");
    let last_page = session.lines();
    let last_word = session.word_under_the_cursor();
    assert_ne!(last_word, None);
    session.press("999j");
    assert_eq!(session.lines(), last_page);
    assert_eq!(session.word_under_the_cursor(), last_word);
}

#[test]
fn gg_and_capital_g_of_visual_mode_land_on_the_ends_of_the_text_that_shows() {
    let mut session = TestSession::open_book(BOOK_OF_EMPTY_CHAPTERS);
    session.press("G");
    let last_page = session.lines();
    session.press("ggvG");
    assert_eq!(session.lines(), last_page);
    let cursor = session.view().cursor;
    assert_ne!(cursor, None);
    session.press("l");
    assert_eq!(session.view().cursor, cursor);
    session.press("gg");
    assert_eq!(session.chapter(), CHAPTER_OF_THE_HARBOUR_AFTER_AN_EMPTY_ONE);
    assert_eq!(session.first_line(), "The Harbour");
    assert_eq!(session.character_under_the_cursor().as_deref(), Some("T"));
}

#[test]
fn a_book_where_every_chapter_is_empty_gives_the_empty_window_and_never_enters_the_saved_state() {
    let data_folder = test_folder::empty();
    let mut session = TestSession::open_at(
        &test_book::zipped(BOOK_WHERE_EVERY_CHAPTER_IS_EMPTY),
        &data_folder,
        time_of_the_test(),
    );
    assert_eq!(session.command_box(), ERROR_OF_AN_EMPTY_BOOK);
    assert!(session.view().hints_of_the_empty_window.is_some());
    assert!(session.view().page.is_none());
    assert_eq!(session.view().title, "lege");
    session.press("q");
    assert_eq!(recent_book_count(&data_folder), 0);
}

#[test]
fn an_empty_book_opened_from_the_command_box_leaves_the_book_behind_untouched() {
    let mut session = TestSession::open();
    session.press("j");
    let page_before = session.lines();
    let place_before = session.place();
    let empty_book = test_book::zipped(BOOK_WHERE_EVERY_CHAPTER_IS_EMPTY);
    let typed = format!("open {}", empty_book.display());
    session.run(&typed);
    assert_eq!(
        session.command_box(),
        format!(":{typed}, {ERROR_OF_AN_EMPTY_BOOK}")
    );
    assert_eq!(session.view().title, "Three Chapters");
    assert_eq!(session.lines(), page_before);
    assert_eq!(session.place(), place_before);
    session.press("j");
    assert_ne!(session.lines(), page_before);
    session.press("q");
    assert_eq!(recent_book_count(&session.data_folder), 1);
    assert_eq!(
        last_book(&session.data_folder).as_deref(),
        Some(session.book_path())
    );
}

#[test]
fn a_last_book_that_became_empty_starts_on_recent_books_and_keeps_its_row() {
    let mut session = TestSession::open();
    session.press("jq");
    let place_before = session.place();
    std::fs::copy(
        test_book::zipped(BOOK_WHERE_EVERY_CHAPTER_IS_EMPTY),
        session.book_path(),
    )
    .unwrap();
    let mut started_again =
        TestSession::start_at(Start::LastBook, &session.data_folder, session.now);
    started_again.send(Event::Resized(WINDOW));
    assert_eq!(started_again.command_box(), ERROR_OF_AN_EMPTY_BOOK);
    assert!(matches!(
        started_again.view().shown_box,
        Some(ShownBox::RecentBooks(_))
    ));
    started_again.press("q");
    let saved_book = SavedState::in_folder(&session.data_folder)
        .last_book()
        .unwrap();
    assert_eq!(saved_book.path, session.book_path());
    assert_eq!(saved_book.place, place_before);
}

fn session_on_first_page() -> TestSession {
    let mut session = TestSession::start_with_no_window("three-chapters");
    let response = session.send(Event::Resized(WINDOW));
    assert_eq!(response.view_change, ViewChange::Changed);
    assert!(session.view().page.is_some());
    session
}

#[test]
fn a_key_that_does_nothing_changes_nothing_to_draw() {
    let mut session = session_on_first_page();
    let response = session.press_key(Key::Escape);
    assert_eq!(response.view_change, ViewChange::Unchanged);
}

#[test]
fn a_page_turn_changes_the_view() {
    let mut session = session_on_first_page();
    let response = session.press_key(Key::Character('j'));
    assert_eq!(response.view_change, ViewChange::Changed);
}

#[test]
fn a_wake_that_writes_the_saved_state_changes_nothing_to_draw() {
    let mut session = session_on_first_page();
    session.press("j");
    let response = session
        .wait(SHORTER_THAN_THE_WAIT_BEFORE_A_WRITE + REST_OF_THE_WAIT_BEFORE_A_WRITE)
        .expect("the saved state is not due");
    assert_eq!(response.view_change, ViewChange::Unchanged);
}

#[test]
fn a_switch_of_the_theme_changes_the_view() {
    let mut session = session_on_first_page();
    let response = session.press_control('r');
    assert_eq!(response.view_change, ViewChange::Changed);
}
