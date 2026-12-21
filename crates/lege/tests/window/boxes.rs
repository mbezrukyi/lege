use crate::reference_picture::assert_matches_reference;
use crate::test_window::TestWindow;

const BOOK: &str = "nested-contents";
const BOOK_WITH_NO_TABLE_OF_CONTENTS: &str = "no-contents";
const BOOK_WITH_DAMAGED_TABLE_OF_CONTENTS: &str = "contents-entry-never-closed";
const EXCERPT: &str = "excerpt-contents";

fn first_line(window: &mut TestWindow) -> String {
    let lines = window.page_lines();
    let first = lines.lines().next().unwrap_or_default();
    first.split("  ").last().unwrap_or_default().to_string()
}

fn selected_row(window: &mut TestWindow) -> String {
    let words = window.words();
    let selected = words.lines().find(|line| line.starts_with('>'));
    selected
        .unwrap_or("no selected row")
        .trim_start_matches('>')
        .trim()
        .to_string()
}

fn book_edge(window: &mut TestWindow) -> String {
    let words = window.words();
    let edge = words.lines().find(|line| line.starts_with("book edge"));
    edge.unwrap_or("no book edge").to_string()
}

#[test]
fn t_opens_table_of_contents_with_every_level_and_book_edge() {
    let mut window = TestWindow::open(BOOK);
    window.press("t");
    insta::assert_snapshot!(window.words());
}

#[test]
fn table_of_contents_opens_with_selection_on_last_entry_that_starts_on_shown_page() {
    let mut window = TestWindow::open(BOOK);
    window.type_keys("]]]]]]t");
    assert_eq!(selected_row(&mut window), "The Tide");
    assert_eq!(
        book_edge(&mut window),
        "book edge: 1% read | 45% read | 0% read | 27% read 29% selected | 1% | 26% | 1%"
    );
}

#[test]
fn box_mode_keys_move_selection_and_selected_pieces_follow_with_entries_below() {
    let mut window = TestWindow::open(BOOK);
    window.type_keys("tj");
    assert_eq!(selected_row(&mut window), "The Harbour");
    window.type_keys("3j");
    assert_eq!(selected_row(&mut window), "Part Two: Summer");
    assert_eq!(
        book_edge(&mut window),
        "book edge: 1% read 52% | 45% | 0% | 27% | 1% selected | 26% selected | 1%"
    );
    window.press("k");
    assert_eq!(selected_row(&mut window), "The Tide");
    window.press("shift-g");
    assert_eq!(selected_row(&mut window), "Afterword");
    window.press("g");
    assert_eq!(selected_row(&mut window), "Afterword");
    window.press("g");
    assert_eq!(selected_row(&mut window), "Part One: Winter");
    window.press("ctrl-d");
    assert_eq!(selected_row(&mut window), "Afterword");
    window.press("ctrl-u");
    assert_eq!(selected_row(&mut window), "Part One: Winter");
}

#[test]
fn enter_jumps_to_selected_chapter_and_closes_table_of_contents() {
    let mut window = TestWindow::open(BOOK);
    let first_page = window.page_lines();
    window.type_keys("t5j");
    window.press("enter");
    assert_eq!(window.words(), "a page\n");
    assert_eq!(first_line(&mut window), "The Island");
    window.press("ctrl-o");
    assert_eq!(window.page_lines(), first_page);
}

#[test]
fn only_escape_closes_table_of_contents() {
    let mut window = TestWindow::open(BOOK);
    let first_page = window.page_lines();
    window.press("t");
    let open_table_of_contents = window.words();
    window.type_keys("t?q:");
    assert!(window.is_open());
    assert_eq!(window.words(), open_table_of_contents);
    window.press("escape");
    assert_eq!(window.words(), "a page\n");
    assert_eq!(window.page_lines(), first_page);
}

#[test]
fn book_with_no_table_of_contents_shows_message_that_next_key_removes() {
    let mut window = TestWindow::open(BOOK_WITH_NO_TABLE_OF_CONTENTS);
    let first_page = window.page_lines();
    window.press("t");
    assert_eq!(
        window.words(),
        "a page\ncommand box, message: this book has no table of contents\n"
    );
    window.press("j");
    assert_eq!(window.words(), "a page\n");
    assert_ne!(window.page_lines(), first_page);
}

#[test]
fn book_with_damaged_table_of_contents_opens_and_shows_error_only_when_t_is_pressed() {
    let mut window = TestWindow::open(BOOK_WITH_DAMAGED_TABLE_OF_CONTENTS);
    assert_eq!(window.words(), "a page\n");
    window.press("t");
    assert_eq!(
        window.words(),
        "a page\ncommand box, error: the table of contents is damaged\n"
    );
    window.press("j");
    assert_eq!(window.words(), "a page\n");
}

#[test]
fn enter_on_grey_entry_shows_error_and_leaves_table_of_contents_open_on_same_page() {
    let mut window = TestWindow::open(EXCERPT);
    window.press("j");
    let shown_page = window.page_lines();
    window.type_keys("tG");
    window.press("enter");
    insta::assert_snapshot!(window.words());
    assert_eq!(window.page_lines(), shown_page);
}

#[test]
fn ctrl_g_shows_position_box_until_next_key_which_also_does_its_action() {
    let mut window = TestWindow::open(BOOK);
    window.type_keys("]]]]]]");
    let crossing_page = window.page_lines();
    window.press("ctrl-g");
    assert_eq!(
        window.words(),
        "a page\nposition box: The Tide, 53%\n\
         book edge: 1% read | 45% read | 0% read | 27% read 29% | 1% | 26% | 1%\n"
    );
    window.press("j");
    assert_eq!(window.words(), "a page\n");
    assert_ne!(window.page_lines(), crossing_page);
}

#[test]
fn position_box_names_book_before_first_chapter_in_table_of_contents() {
    let mut window = TestWindow::open(BOOK);
    window.press("ctrl-g");
    assert_eq!(
        window.words(),
        "a page\nposition box: A Year at the Harbour, 0%\n\
         book edge: 1% read 52% | 45% | 0% | 27% | 1% | 26% | 1%\n"
    );
}

#[test]
fn percent_is_counted_to_page_end_so_it_is_never_under_percent_jumped_to() {
    let mut window = TestWindow::open(BOOK);
    for (keys, percent_jumped_to) in [("1%", 1), ("25%", 25), ("50%", 50), ("99%", 99)] {
        window.type_keys(keys);
        window.press("ctrl-g");
        let words = window.words();
        let position_box_line = words.lines().nth(1).unwrap_or_default();
        let shown_percent: usize = position_box_line
            .rsplit(", ")
            .next()
            .and_then(|percent| percent.trim_end_matches('%').parse().ok())
            .unwrap();
        assert!(
            shown_percent >= percent_jumped_to,
            "{keys} shows {position_box_line}"
        );
    }
}

#[test]
fn book_last_page_is_at_100_percent() {
    let mut window = TestWindow::open(BOOK);
    window.press("shift-g");
    window.press("ctrl-g");
    assert_eq!(
        window.words(),
        "a page\nposition box: Afterword, 100%\n\
         book edge: 1% read | 45% read | 0% read | 27% read | 1% read | 26% read | 1% read\n"
    );
}

#[test]
fn book_with_no_table_of_contents_has_piece_for_each_chapter() {
    let mut window = TestWindow::open(BOOK_WITH_NO_TABLE_OF_CONTENTS);
    window.type_keys("]]");
    window.press("ctrl-g");
    assert_eq!(
        window.words(),
        "a page\nposition box: No Contents, 100%\nbook edge: 95% read | 5% read\n"
    );
}

#[test]
fn book_with_damaged_table_of_contents_has_piece_for_each_chapter() {
    let mut window = TestWindow::open(BOOK_WITH_DAMAGED_TABLE_OF_CONTENTS);
    window.type_keys("]]");
    window.press("ctrl-g");
    assert_eq!(
        window.words(),
        "a page\nposition box: Entry Never Closed, 100%\nbook edge: 95% read | 5% read\n"
    );
}

#[test]
fn quote_lists_marks_and_sets_their_letters_on_book_edge() {
    let mut window = TestWindow::open(BOOK);
    window.type_keys("]]]]ma]]]]mbgg");
    let first_page = window.page_lines();
    window.press("'");
    assert_eq!(
        window.words(),
        "a page\nposition box with marks\n\
         a The Harbour, 10%\nb Part Two: Summer, 73%\n\
         book edge: 1% read 52% | 45% | 0% | 27% | 1% | 26% | 1%\n\
         mark a in piece 2 at 0%\nmark b in piece 5 at 0%\npending key: '\n"
    );
    window.press("b");
    assert_eq!(window.words(), "a page\n");
    assert_eq!(first_line(&mut window), "Part Two: Summer");
    window.press("'");
    window.press("escape");
    assert_eq!(window.words(), "a page\n");
    window.type_keys("gg");
    assert_eq!(window.page_lines(), first_page);
}

#[test]
fn table_of_contents_and_position_box_open_by_their_command_names() {
    let mut window = TestWindow::open(BOOK);
    window.type_keys(":contents");
    window.press("enter");
    assert_eq!(selected_row(&mut window), "Part One: Winter");
    window.press("escape");
    window.type_keys(":position");
    window.press("enter");
    assert!(
        window
            .words()
            .starts_with("a page\nposition box: A Year at the Harbour")
    );
}

#[test]
fn empty_window_opens_no_box() {
    let mut window = TestWindow::start(session::Start::LastBook);
    let empty_window = window.words();
    window.press("t");
    assert_eq!(window.words(), empty_window);
    window.press("ctrl-g");
    assert_eq!(window.words(), empty_window);
}

#[test]
fn table_of_contents_is_drawn_over_dimmed_page_as_its_reference_picture() {
    let mut window = TestWindow::open(BOOK);
    window.type_keys("]]]]]]tj");
    assert_matches_reference("table-of-contents-over-dimmed-page", &window.picture());
}

#[test]
fn position_box_after_ctrl_g_is_drawn_as_its_reference_picture() {
    let mut window = TestWindow::open(BOOK);
    window.type_keys("]]]]]]");
    window.press("ctrl-g");
    assert_matches_reference("position-box", &window.picture());
}

#[test]
fn position_box_with_marks_is_drawn_as_its_reference_picture() {
    let mut window = TestWindow::open(BOOK);
    window.type_keys("]]]]jma]]]]mbgg'");
    assert_matches_reference("position-box-with-marks", &window.picture());
}

#[test]
fn position_box_with_more_marks_than_rows_is_drawn_as_its_reference_picture() {
    let mut window = TestWindow::open(BOOK);
    window.type_keys("mambmcmd]]memfmgmh]]mimjmkml]]mmmnmomp]]mqmrmsmt]]mumvmwmx]]mymz");
    window.type_keys("gg]]]]]]'");
    assert_matches_reference("position-box-with-pale-rows", &window.picture());
}

#[test]
fn table_of_contents_with_grey_entries_is_drawn_as_its_reference_picture() {
    let mut window = TestWindow::open(EXCERPT);
    window.type_keys("t2j");
    assert_matches_reference("table-of-contents-with-grey-entries", &window.picture());
}

#[test]
fn table_of_contents_in_light_theme_is_drawn_as_its_reference_picture() {
    let mut window = TestWindow::open(BOOK);
    window.press("ctrl-r");
    window.type_keys("]]]]]]tj");
    assert_matches_reference("table-of-contents-in-light-theme", &window.picture());
}
