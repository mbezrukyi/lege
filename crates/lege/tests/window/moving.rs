use crate::test_reader::TestReader;

const BOOK: &str = "three-chapters";

fn first_line(reader: &mut TestReader) -> String {
    let lines = reader.lines_of_the_page();
    let first = lines.lines().next().unwrap_or_default();
    first.split("  ").last().unwrap_or_default().to_string()
}

#[test]
fn gg_and_capital_g_go_to_the_start_and_the_end_of_the_book() {
    let mut reader = TestReader::open(BOOK);
    let first_page = reader.lines_of_the_page();
    reader.press("shift-g");
    let last_page = reader.lines_of_the_page();
    assert_ne!(last_page, first_page);
    reader.press("j");
    assert_eq!(reader.lines_of_the_page(), last_page);
    reader.type_keys("gg");
    assert_eq!(reader.lines_of_the_page(), first_page);
}

#[test]
fn double_brackets_go_to_the_next_and_the_previous_chapter() {
    let mut reader = TestReader::open(BOOK);
    reader.type_keys("]]");
    assert_eq!(first_line(&mut reader), "The Crossing");
    reader.type_keys("]]");
    assert_eq!(first_line(&mut reader), "The Island");
    reader.type_keys("[[");
    assert_eq!(first_line(&mut reader), "The Crossing");
    reader.type_keys("2[[");
    assert_eq!(first_line(&mut reader), "The Harbour");
    reader.type_keys("2]]");
    assert_eq!(first_line(&mut reader), "The Island");
}

#[test]
fn a_count_and_a_percent_sign_go_to_that_percent_of_the_book() {
    let mut reader = TestReader::open(BOOK);
    let first_page = reader.lines_of_the_page();
    reader.type_keys("50");
    assert_eq!(reader.words_of_the_window(), "a page\npending key: 50\n");
    reader.press("%");
    assert_eq!(reader.words_of_the_window(), "a page\n");
    let page_at_50_percent = reader.lines_of_the_page();
    assert_ne!(page_at_50_percent, first_page);
    reader.type_keys("100%");
    let page_at_100_percent = reader.lines_of_the_page();
    reader.press("shift-g");
    assert_eq!(reader.lines_of_the_page(), page_at_100_percent);
    reader.type_keys(":percent 50");
    reader.press("enter");
    assert_eq!(reader.lines_of_the_page(), page_at_50_percent);
}

#[test]
fn ctrl_o_and_ctrl_i_go_back_and_forward_in_the_jump_list() {
    let mut reader = TestReader::open(BOOK);
    reader.press("j");
    let second_page = reader.lines_of_the_page();
    reader.type_keys("]]");
    reader.press("shift-g");
    let last_page = reader.lines_of_the_page();
    reader.press("ctrl-o");
    assert_eq!(first_line(&mut reader), "The Crossing");
    reader.press("ctrl-o");
    assert_eq!(reader.lines_of_the_page(), second_page);
    reader.press("ctrl-o");
    assert_eq!(reader.lines_of_the_page(), second_page);
    reader.press("ctrl-i");
    assert_eq!(first_line(&mut reader), "The Crossing");
    reader.press("ctrl-i");
    assert_eq!(reader.lines_of_the_page(), last_page);
}

#[test]
fn two_quotes_go_back_to_the_place_before_the_last_jump() {
    let mut reader = TestReader::open(BOOK);
    reader.press("j");
    let second_page = reader.lines_of_the_page();
    reader.press("shift-g");
    let last_page = reader.lines_of_the_page();
    reader.type_keys("'");
    assert_eq!(reader.words_of_the_window(), "a page\npending key: '\n");
    reader.type_keys("'");
    assert_eq!(reader.lines_of_the_page(), second_page);
    reader.type_keys("''");
    assert_eq!(reader.lines_of_the_page(), last_page);
}

#[test]
fn m_and_a_letter_set_a_mark_and_a_quote_and_the_letter_jump_to_it() {
    let mut reader = TestReader::open(BOOK);
    reader.type_keys("jj");
    let third_page = reader.lines_of_the_page();
    reader.press("m");
    assert_eq!(reader.words_of_the_window(), "a page\npending key: m\n");
    reader.press("a");
    assert_eq!(reader.words_of_the_window(), "a page\n");
    reader.type_keys("]]'a");
    assert_eq!(reader.lines_of_the_page(), third_page);
    reader.press("ctrl-o");
    assert_eq!(first_line(&mut reader), "The Crossing");
}

#[test]
fn a_quote_and_the_letter_of_no_mark_show_an_error_with_the_keys() {
    let mut reader = TestReader::open(BOOK);
    let first_page = reader.lines_of_the_page();
    reader.type_keys("'a");
    assert_eq!(
        reader.words_of_the_window(),
        "a page\ncommand box: 'a, error: mark not set\n"
    );
    assert_eq!(reader.lines_of_the_page(), first_page);
    reader.press("j");
    assert_eq!(reader.words_of_the_window(), "a page\n");
}

#[test]
fn delmarks_deletes_a_mark() {
    let mut reader = TestReader::open(BOOK);
    reader.type_keys("mamb:delmarks a");
    reader.press("enter");
    assert_eq!(reader.words_of_the_window(), "a page\n");
    reader.type_keys("'a");
    assert_eq!(
        reader.words_of_the_window(),
        "a page\ncommand box: 'a, error: mark not set\n"
    );
    reader.type_keys("'b");
    assert_eq!(reader.words_of_the_window(), "a page\n");
}

#[test]
fn the_marks_of_a_book_survive_a_restart() {
    let mut reader = TestReader::open(BOOK);
    reader.type_keys("jj");
    let third_page = reader.lines_of_the_page();
    reader.type_keys("magg");
    reader.press("q");
    let mut started_again = reader.start_again();
    assert_ne!(started_again.lines_of_the_page(), third_page);
    started_again.type_keys("'a");
    assert_eq!(started_again.lines_of_the_page(), third_page);
}

#[test]
fn the_commands_that_move_through_the_book_run_by_their_names() {
    let mut reader = TestReader::open(BOOK);
    let run = |reader: &mut TestReader, command: &'static str| {
        reader.type_keys(command);
        reader.press("enter");
    };
    run(&mut reader, ":next-chapter");
    assert_eq!(first_line(&mut reader), "The Crossing");
    run(&mut reader, ":mark c");
    run(&mut reader, ":next-chapter");
    run(&mut reader, ":previous-chapter");
    assert_eq!(first_line(&mut reader), "The Crossing");
    run(&mut reader, ":start");
    run(&mut reader, ":back");
    assert_eq!(first_line(&mut reader), "The Crossing");
    run(&mut reader, ":forward");
    assert_eq!(first_line(&mut reader), "The Harbour");
    run(&mut reader, ":return");
    assert_eq!(first_line(&mut reader), "The Crossing");
    run(&mut reader, ":end");
    run(&mut reader, ":jump c");
    assert_eq!(first_line(&mut reader), "The Crossing");
}
