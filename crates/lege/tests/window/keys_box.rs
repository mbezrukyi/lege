use crate::reference_picture::assert_matches_reference;
use crate::test_window::TestWindow;
use session::Start;

const BOOK: &str = "three-chapters";
const TITLE: &str = "keys box";
const NARROWING_PREFIX: &str = "narrowed by";

const NORMAL_MODE_ROWS: &str = "\
Pages
  [j] [k]  next, previous page
  [gg] [G]  start, end of the book
  []]] [[[]  next, previous chapter
  [N%]  percent of the book
  [l] [h]  next, previous table column
Search
  [/]  search
  [n] [N]  next, previous match
Jumps
  [f]  follow a link
  [Ctrl-o] [Ctrl-i]  back, forward
  [m] letter  set a mark
  ['] letter  jump to a mark
  ['']  back to the place before the jump
Boxes
  [t]  table of contents
  [b]  recent books
  [o]  open a book
  [s]  settings
  [Ctrl-g]  position
  [:]  command
  [?]  keys
Look
  [+] [-]  larger, smaller text
  [Ctrl-r]  switch the theme
  [F]  fullscreen
Other
  [v]  visual mode
  [Esc]  clear
  [q]  quit
";

const VISUAL_MODE_ROWS: &str = "\
Cursor
  [h] [l]  character
  [w] [b] [e]  word
  [j] [k]  line
  [0] [$]  ends of the line
  [{] [}]  paragraph
  [Ctrl-d] [Ctrl-u]  half a page down, up
  [gg] [G]  start, end of the book
  []]] [[[]  next, previous chapter
  [N%]  percent of the book
  [/] [n] [N]  search
Selection
  [v]  select by character
  [V]  select by line
  [o]  other end
  [y]  copy and leave
  [Esc]  leave
Boxes
  [Ctrl-g]  position
Look
  [+] [-]  larger, smaller text
  [Ctrl-r]  switch the theme
  [F]  fullscreen
";

fn shown_rows(window: &mut TestWindow) -> Vec<String> {
    let words = window.words();
    words
        .lines()
        .skip_while(|line| *line != TITLE)
        .skip(1)
        .filter(|line| !line.starts_with(NARROWING_PREFIX))
        .map(str::to_string)
        .collect()
}

fn every_row_found_by_scrolling(window: &mut TestWindow) -> String {
    let mut rows = Vec::new();
    loop {
        let shown = shown_rows(window);
        window.press("j");
        if shown_rows(window) == shown {
            rows.extend(shown);
            break;
        }
        rows.extend(shown.into_iter().next());
    }
    rows.join("\n") + "\n"
}

#[test]
fn question_mark_lists_every_normal_mode_binding_in_its_group() {
    let mut window = TestWindow::open(BOOK);
    window.type_text("?");
    assert_eq!(every_row_found_by_scrolling(&mut window), NORMAL_MODE_ROWS);
}

#[test]
fn question_mark_in_visual_mode_lists_every_visual_mode_binding_but_itself() {
    let mut window = TestWindow::open(BOOK);
    window.type_text("v?");
    assert_eq!(every_row_found_by_scrolling(&mut window), VISUAL_MODE_ROWS);
}

#[test]
fn keys_command_opens_keys_box() {
    let mut window = TestWindow::open(BOOK);
    window.type_text(":keys");
    window.press("enter");
    assert_eq!(every_row_found_by_scrolling(&mut window), NORMAL_MODE_ROWS);
}

#[test]
fn box_mode_keys_scroll_keys_box() {
    let mut window = TestWindow::open(BOOK);
    window.type_text("?");
    assert_eq!(shown_rows(&mut window)[0], "Pages");
    window.press("j");
    assert_eq!(shown_rows(&mut window)[0], "  [j] [k]  next, previous page");
    window.type_keys("3j");
    assert_eq!(shown_rows(&mut window)[0], "  [N%]  percent of the book");
    window.press("k");
    assert_eq!(
        shown_rows(&mut window)[0],
        "  []]] [[[]  next, previous chapter"
    );
    window.press("shift-g");
    assert_eq!(shown_rows(&mut window).last().unwrap(), "  [q]  quit");
    window.press("j");
    assert_eq!(shown_rows(&mut window).last().unwrap(), "  [q]  quit");
    window.type_keys("gg");
    assert_eq!(shown_rows(&mut window)[0], "Pages");
    window.press("k");
    assert_eq!(shown_rows(&mut window)[0], "Pages");
    window.press("ctrl-d");
    let rows_after_half_box = shown_rows(&mut window);
    assert_ne!(rows_after_half_box[0], "Pages");
    window.press("ctrl-u");
    assert_eq!(shown_rows(&mut window)[0], "Pages");
}

#[test]
fn slash_narrows_keys_box_to_rows_that_hold_typed_text() {
    let mut window = TestWindow::open(BOOK);
    window.type_text("?/mark");
    assert_eq!(
        window.words(),
        "a page\nkeys box\nnarrowed by: mark|\nJumps\n  [m] letter  set a mark\n  ['] letter  jump to a mark\n"
    );
    window.press("enter");
    assert_eq!(
        window.words(),
        "a page\nkeys box\nnarrowed by: mark\nJumps\n  [m] letter  set a mark\n  ['] letter  jump to a mark\n"
    );
    window.press("escape");
    assert_eq!(window.words(), "a page\n");
}

#[test]
fn narrowing_finds_row_by_its_key() {
    let mut window = TestWindow::open(BOOK);
    window.type_text("?/Ctrl-g");
    assert_eq!(shown_rows(&mut window), ["Boxes", "  [Ctrl-g]  position"]);
    window.press("escape");
    assert_eq!(every_row_found_by_scrolling(&mut window), NORMAL_MODE_ROWS);
}

#[test]
fn only_escape_closes_keys_box_and_no_key_acts_through_it() {
    let mut window = TestWindow::open(BOOK);
    let first_page = window.page_lines();
    window.type_text("?");
    let open_keys_box = window.words();
    window.type_text("?q:tbo");
    window.press("enter");
    assert!(window.is_open());
    assert_eq!(window.words(), open_keys_box);
    window.press("escape");
    assert_eq!(window.words(), "a page\n");
    assert_eq!(window.page_lines(), first_page);
}

#[test]
fn escape_in_visual_mode_keys_box_goes_back_to_visual_mode() {
    let mut window = TestWindow::open(BOOK);
    window.type_text("v");
    let cursor = window.cursor();
    assert!(cursor.is_some());
    window.type_text("?");
    window.press("escape");
    assert_eq!(window.words(), "a page\n");
    assert_eq!(window.cursor(), cursor);
    window.press("escape");
    assert_eq!(window.cursor(), None);
}

#[test]
fn question_mark_opens_keys_box_in_empty_window() {
    let mut window = TestWindow::start(Start::LastBook);
    window.type_text("?");
    assert_eq!(shown_rows(&mut window)[0], "Pages");
    window.press("escape");
    assert_eq!(shown_rows(&mut window), Vec::<String>::new());
}

#[test]
fn keys_box_draws_each_key_in_square_under_grey_group_names() {
    let mut window = TestWindow::open(BOOK);
    let page_grey_pixels = window.grey_text_pixel_count();
    window.type_text("?");
    assert!(window.grey_text_pixel_count() > page_grey_pixels);
}

#[test]
fn keys_box_is_drawn_as_its_reference_picture() {
    let mut window = TestWindow::open(BOOK);
    window.type_text("?");
    assert_matches_reference("keys-box", &window.picture());
}
