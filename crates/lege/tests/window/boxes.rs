use crate::reference_picture::assert_matches_reference;
use crate::test_reader::TestReader;

const BOOK: &str = "nested-contents";
const BOOK_WITH_NO_TABLE_OF_CONTENTS: &str = "no-contents";

fn first_line(reader: &mut TestReader) -> String {
    let lines = reader.lines_of_the_page();
    let first = lines.lines().next().unwrap_or_default();
    first.split("  ").last().unwrap_or_default().to_string()
}

fn selected_row(reader: &mut TestReader) -> String {
    let words = reader.words_of_the_window();
    let selected = words.lines().find(|line| line.starts_with('>'));
    selected
        .unwrap_or("no selected row")
        .trim_start_matches('>')
        .trim()
        .to_string()
}

fn book_strip(reader: &mut TestReader) -> String {
    let words = reader.words_of_the_window();
    let strip = words.lines().find(|line| line.starts_with("book strip"));
    strip.unwrap_or("no book strip").to_string()
}

#[test]
fn t_opens_the_table_of_contents_with_every_level_and_the_book_strip() {
    let mut reader = TestReader::open(BOOK);
    reader.press("t");
    insta::assert_snapshot!(reader.words_of_the_window());
}

#[test]
fn the_table_of_contents_opens_with_the_selection_on_the_chapter_the_user_is_in() {
    let mut reader = TestReader::open(BOOK);
    reader.type_keys("]]]]]]t");
    assert_eq!(selected_row(&mut reader), "The Crossing");
    assert_eq!(
        book_strip(&mut reader),
        "book strip: 73% place selected | 27% | 1%"
    );
}

#[test]
fn the_keys_of_box_mode_move_the_selection_and_the_outlined_piece_follows() {
    let mut reader = TestReader::open(BOOK);
    reader.type_keys("tj");
    assert_eq!(selected_row(&mut reader), "The Harbour");
    reader.type_keys("3j");
    assert_eq!(selected_row(&mut reader), "Part Two: Summer");
    assert_eq!(
        book_strip(&mut reader),
        "book strip: 73% place | 27% selected | 1%"
    );
    reader.press("k");
    assert_eq!(selected_row(&mut reader), "The Tide");
    reader.press("shift-g");
    assert_eq!(selected_row(&mut reader), "Afterword");
    reader.press("g");
    assert_eq!(selected_row(&mut reader), "Afterword");
    reader.press("g");
    assert_eq!(selected_row(&mut reader), "Part One: Winter");
    reader.press("ctrl-d");
    assert_eq!(selected_row(&mut reader), "Afterword");
    reader.press("ctrl-u");
    assert_eq!(selected_row(&mut reader), "Part One: Winter");
}

#[test]
fn enter_jumps_to_the_selected_chapter_and_closes_the_table_of_contents() {
    let mut reader = TestReader::open(BOOK);
    let first_page = reader.lines_of_the_page();
    reader.type_keys("t5j");
    reader.press("enter");
    assert_eq!(reader.words_of_the_window(), "a page\n");
    assert_eq!(first_line(&mut reader), "The Island");
    reader.press("ctrl-o");
    assert_eq!(reader.lines_of_the_page(), first_page);
}

#[test]
fn only_escape_closes_the_table_of_contents() {
    let mut reader = TestReader::open(BOOK);
    let first_page = reader.lines_of_the_page();
    reader.press("t");
    let open_table_of_contents = reader.words_of_the_window();
    reader.type_keys("t?q:");
    assert!(reader.is_open());
    assert_eq!(reader.words_of_the_window(), open_table_of_contents);
    reader.press("escape");
    assert_eq!(reader.words_of_the_window(), "a page\n");
    assert_eq!(reader.lines_of_the_page(), first_page);
}

#[test]
fn a_book_with_no_table_of_contents_shows_a_message_that_the_next_key_removes() {
    let mut reader = TestReader::open(BOOK_WITH_NO_TABLE_OF_CONTENTS);
    let first_page = reader.lines_of_the_page();
    reader.press("t");
    assert_eq!(
        reader.words_of_the_window(),
        "a page\ncommand box, message: this book has no table of contents\n"
    );
    reader.press("j");
    assert_eq!(reader.words_of_the_window(), "a page\n");
    assert_ne!(reader.lines_of_the_page(), first_page);
}

#[test]
fn ctrl_g_shows_the_position_box_until_the_next_key_which_also_does_its_action() {
    let mut reader = TestReader::open(BOOK);
    reader.type_keys("]]]]]]");
    let page_of_the_crossing = reader.lines_of_the_page();
    reader.press("ctrl-g");
    assert_eq!(
        reader.words_of_the_window(),
        "a page\nposition box: The Crossing, 55%\nbook strip: 73% place | 27% | 1%\n"
    );
    reader.press("j");
    assert_eq!(reader.words_of_the_window(), "a page\n");
    assert_ne!(reader.lines_of_the_page(), page_of_the_crossing);
}

#[test]
fn the_position_box_names_the_book_before_the_first_chapter_of_the_table_of_contents() {
    let mut reader = TestReader::open(BOOK);
    reader.press("ctrl-g");
    assert_eq!(
        reader.words_of_the_window(),
        "a page\nposition box: A Year at the Harbour, 0%\nbook strip: 73% place | 27% | 1%\n"
    );
}

#[test]
fn the_percent_is_counted_to_the_end_of_the_page_so_it_is_never_under_a_percent_jumped_to() {
    let mut reader = TestReader::open(BOOK);
    for (keys, percent_jumped_to) in [("1%", 1), ("25%", 25), ("50%", 50), ("99%", 99)] {
        reader.type_keys(keys);
        reader.press("ctrl-g");
        let words = reader.words_of_the_window();
        let line_of_the_position_box = words.lines().nth(1).unwrap_or_default();
        let shown_percent: usize = line_of_the_position_box
            .rsplit(", ")
            .next()
            .and_then(|percent| percent.trim_end_matches('%').parse().ok())
            .unwrap();
        assert!(
            shown_percent >= percent_jumped_to,
            "{keys} shows {line_of_the_position_box}"
        );
    }
}

#[test]
fn the_last_page_of_the_book_is_at_100_percent() {
    let mut reader = TestReader::open(BOOK);
    reader.press("shift-g");
    reader.press("ctrl-g");
    assert_eq!(
        reader.words_of_the_window(),
        "a page\nposition box: Afterword, 100%\nbook strip: 73% | 27% | 1% place\n"
    );
}

#[test]
fn a_book_with_no_table_of_contents_has_a_piece_for_each_chapter() {
    let mut reader = TestReader::open(BOOK_WITH_NO_TABLE_OF_CONTENTS);
    reader.type_keys("]]");
    reader.press("ctrl-g");
    assert_eq!(
        reader.words_of_the_window(),
        "a page\nposition box: No Contents, 100%\nbook strip: 95% | 5% place\n"
    );
}

#[test]
fn after_a_quote_the_letters_of_the_marks_sit_on_the_book_strip() {
    let mut reader = TestReader::open(BOOK);
    reader.type_keys("]]]]ma]]]]mbgg");
    let first_page = reader.lines_of_the_page();
    reader.press("'");
    assert_eq!(
        reader.words_of_the_window(),
        "a page\nposition box: A Year at the Harbour, 0%\n\
         book strip: 73% place | 27% | 1%\n\
         mark a in piece 1 at 1%\nmark b in piece 2 at 0%\npending key: '\n"
    );
    reader.press("b");
    assert_eq!(reader.words_of_the_window(), "a page\n");
    assert_eq!(first_line(&mut reader), "Part Two: Summer");
    reader.press("'");
    reader.press("escape");
    assert_eq!(reader.words_of_the_window(), "a page\n");
    reader.type_keys("gg");
    assert_eq!(reader.lines_of_the_page(), first_page);
}

#[test]
fn the_table_of_contents_and_the_position_box_open_by_the_names_of_their_commands() {
    let mut reader = TestReader::open(BOOK);
    reader.type_keys(":contents");
    reader.press("enter");
    assert_eq!(selected_row(&mut reader), "Part One: Winter");
    reader.press("escape");
    reader.type_keys(":position");
    reader.press("enter");
    assert!(
        reader
            .words_of_the_window()
            .starts_with("a page\nposition box: A Year at the Harbour")
    );
}

#[test]
fn the_empty_window_opens_no_box() {
    let mut reader = TestReader::start(session::Start::LastBook);
    let empty_window = reader.words_of_the_window();
    reader.press("t");
    assert_eq!(reader.words_of_the_window(), empty_window);
    reader.press("ctrl-g");
    assert_eq!(reader.words_of_the_window(), empty_window);
}

#[test]
fn the_table_of_contents_is_drawn_over_the_dimmed_page_as_its_reference_image() {
    let mut reader = TestReader::open(BOOK);
    reader.type_keys("]]]]]]tjj");
    assert_matches_reference(
        "the-table-of-contents-over-the-dimmed-page",
        &reader.picture_of_the_window(),
    );
}

#[test]
fn the_position_box_with_marks_is_drawn_as_its_reference_image() {
    let mut reader = TestReader::open(BOOK);
    reader.type_keys("]]]]jma]]]]mbgg'");
    assert_matches_reference(
        "the-position-box-with-marks",
        &reader.picture_of_the_window(),
    );
}
