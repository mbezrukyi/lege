use crate::test_window::TestWindow;

const BOOK: &str = "three-chapters";

fn first_line(window: &mut TestWindow) -> String {
    let lines = window.page_lines();
    let first = lines.lines().next().unwrap_or_default();
    first.split("  ").last().unwrap_or_default().to_string()
}

#[test]
fn gg_and_capital_g_go_to_book_start_and_end() {
    let mut window = TestWindow::open(BOOK);
    let first_page = window.page_lines();
    window.press("shift-g");
    let last_page = window.page_lines();
    assert_ne!(last_page, first_page);
    window.press("j");
    assert_eq!(window.page_lines(), last_page);
    window.type_keys("gg");
    assert_eq!(window.page_lines(), first_page);
}

#[test]
fn double_brackets_go_to_next_and_previous_chapter() {
    let mut window = TestWindow::open(BOOK);
    window.type_keys("]]");
    assert_eq!(first_line(&mut window), "The Crossing");
    window.type_keys("]]");
    assert_eq!(first_line(&mut window), "The Island");
    window.type_keys("[[");
    assert_eq!(first_line(&mut window), "The Crossing");
    window.type_keys("2[[");
    assert_eq!(first_line(&mut window), "The Harbour");
    window.type_keys("2]]");
    assert_eq!(first_line(&mut window), "The Island");
}

#[test]
fn count_and_percent_sign_go_to_that_book_percent() {
    let mut window = TestWindow::open(BOOK);
    let first_page = window.page_lines();
    window.type_keys("50");
    assert_eq!(window.words(), "a page\npending key: 50\n");
    window.press("%");
    assert_eq!(window.words(), "a page\n");
    let page_at_50_percent = window.page_lines();
    assert_ne!(page_at_50_percent, first_page);
    window.type_keys("100%");
    let page_at_100_percent = window.page_lines();
    window.press("shift-g");
    assert_eq!(window.page_lines(), page_at_100_percent);
    window.type_keys(":percent 50");
    window.press("enter");
    assert_eq!(window.page_lines(), page_at_50_percent);
}

#[test]
fn ctrl_o_and_ctrl_i_go_back_and_forward_in_jump_list() {
    let mut window = TestWindow::open(BOOK);
    window.press("j");
    let second_page = window.page_lines();
    window.type_keys("]]");
    window.press("shift-g");
    let last_page = window.page_lines();
    window.press("ctrl-o");
    assert_eq!(first_line(&mut window), "The Crossing");
    window.press("ctrl-o");
    assert_eq!(window.page_lines(), second_page);
    window.press("ctrl-o");
    assert_eq!(window.page_lines(), second_page);
    window.press("ctrl-i");
    assert_eq!(first_line(&mut window), "The Crossing");
    window.press("ctrl-i");
    assert_eq!(window.page_lines(), last_page);
}

#[test]
fn two_quotes_go_back_to_place_before_last_jump() {
    let mut window = TestWindow::open(BOOK);
    window.press("j");
    let second_page = window.page_lines();
    window.press("shift-g");
    let last_page = window.page_lines();
    window.type_keys("'");
    assert!(window.words().ends_with("pending key: '\n"));
    window.type_keys("'");
    assert_eq!(window.page_lines(), second_page);
    window.type_keys("''");
    assert_eq!(window.page_lines(), last_page);
}

#[test]
fn m_and_letter_set_mark_and_quote_and_letter_jump_to_it() {
    let mut window = TestWindow::open(BOOK);
    window.type_keys("jj");
    let third_page = window.page_lines();
    window.press("m");
    assert_eq!(window.words(), "a page\npending key: m\n");
    window.press("a");
    assert_eq!(window.words(), "a page\n");
    window.type_keys("]]'a");
    assert_eq!(window.page_lines(), third_page);
    window.press("ctrl-o");
    assert_eq!(first_line(&mut window), "The Crossing");
}

#[test]
fn quote_and_letter_with_no_mark_show_error_with_typed_keys() {
    let mut window = TestWindow::open(BOOK);
    let first_page = window.page_lines();
    window.type_keys("'a");
    assert_eq!(
        window.words(),
        "a page\ncommand box: 'a, error: mark not set\n"
    );
    assert_eq!(window.page_lines(), first_page);
    window.press("j");
    assert_eq!(window.words(), "a page\n");
}

#[test]
fn delmarks_deletes_mark() {
    let mut window = TestWindow::open(BOOK);
    window.type_keys("mamb:delmarks a");
    window.press("enter");
    assert_eq!(window.words(), "a page\n");
    window.type_keys("'a");
    assert_eq!(
        window.words(),
        "a page\ncommand box: 'a, error: mark not set\n"
    );
    window.type_keys("'b");
    assert_eq!(window.words(), "a page\n");
}

#[test]
fn marks_survive_restart() {
    let mut window = TestWindow::open(BOOK);
    window.type_keys("jj");
    let third_page = window.page_lines();
    window.type_keys("magg");
    window.press("q");
    let mut started_again = window.start_again();
    assert_ne!(started_again.page_lines(), third_page);
    started_again.type_keys("'a");
    assert_eq!(started_again.page_lines(), third_page);
}

#[test]
fn commands_that_move_through_book_run_by_their_names() {
    let mut window = TestWindow::open(BOOK);
    let run = |window: &mut TestWindow, command: &'static str| {
        window.type_keys(command);
        window.press("enter");
    };
    run(&mut window, ":next-chapter");
    assert_eq!(first_line(&mut window), "The Crossing");
    run(&mut window, ":mark c");
    run(&mut window, ":next-chapter");
    run(&mut window, ":previous-chapter");
    assert_eq!(first_line(&mut window), "The Crossing");
    run(&mut window, ":start");
    run(&mut window, ":back");
    assert_eq!(first_line(&mut window), "The Crossing");
    run(&mut window, ":forward");
    assert_eq!(first_line(&mut window), "The Harbour");
    run(&mut window, ":return");
    assert_eq!(first_line(&mut window), "The Crossing");
    run(&mut window, ":end");
    run(&mut window, ":jump c");
    assert_eq!(first_line(&mut window), "The Crossing");
}
