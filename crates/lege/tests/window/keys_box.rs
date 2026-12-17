use crate::test_reader::TestReader;
use session::Start;

const BOOK: &str = "three-chapters";
const TITLE_OF_THE_KEYS_BOX: &str = "keys box";
const SIGN_OF_A_NARROWING: &str = "narrowed by";

const ROWS_OF_NORMAL_MODE: &str = "\
Pages
  [j] [k]  next, previous page
  [gg] [G]  start, end of the book
  []]] [[[]  next, previous chapter
  [N%]  percent of the book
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

const ROWS_OF_VISUAL_MODE: &str = "\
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

fn shown_rows(reader: &mut TestReader) -> Vec<String> {
    let words = reader.words_of_the_window();
    words
        .lines()
        .skip_while(|line| *line != TITLE_OF_THE_KEYS_BOX)
        .skip(1)
        .filter(|line| !line.starts_with(SIGN_OF_A_NARROWING))
        .map(str::to_string)
        .collect()
}

fn every_row_found_by_scrolling(reader: &mut TestReader) -> String {
    let mut rows = Vec::new();
    loop {
        let shown = shown_rows(reader);
        reader.press("j");
        if shown_rows(reader) == shown {
            rows.extend(shown);
            break;
        }
        rows.extend(shown.into_iter().next());
    }
    rows.join("\n") + "\n"
}

#[test]
fn a_question_mark_lists_every_binding_of_normal_mode_in_its_group() {
    let mut reader = TestReader::open(BOOK);
    reader.type_text("?");
    assert_eq!(
        every_row_found_by_scrolling(&mut reader),
        ROWS_OF_NORMAL_MODE
    );
}

#[test]
fn a_question_mark_in_visual_mode_lists_every_binding_of_visual_mode_but_itself() {
    let mut reader = TestReader::open(BOOK);
    reader.type_text("v?");
    assert_eq!(
        every_row_found_by_scrolling(&mut reader),
        ROWS_OF_VISUAL_MODE
    );
}

#[test]
fn the_command_keys_opens_the_keys_box() {
    let mut reader = TestReader::open(BOOK);
    reader.type_text(":keys");
    reader.press("enter");
    assert_eq!(
        every_row_found_by_scrolling(&mut reader),
        ROWS_OF_NORMAL_MODE
    );
}

#[test]
fn the_keys_of_box_mode_scroll_the_keys_box() {
    let mut reader = TestReader::open(BOOK);
    reader.type_text("?");
    assert_eq!(shown_rows(&mut reader)[0], "Pages");
    reader.press("j");
    assert_eq!(shown_rows(&mut reader)[0], "  [j] [k]  next, previous page");
    reader.type_keys("3j");
    assert_eq!(shown_rows(&mut reader)[0], "  [N%]  percent of the book");
    reader.press("k");
    assert_eq!(
        shown_rows(&mut reader)[0],
        "  []]] [[[]  next, previous chapter"
    );
    reader.press("shift-g");
    assert_eq!(shown_rows(&mut reader).last().unwrap(), "  [q]  quit");
    reader.press("j");
    assert_eq!(shown_rows(&mut reader).last().unwrap(), "  [q]  quit");
    reader.type_keys("gg");
    assert_eq!(shown_rows(&mut reader)[0], "Pages");
    reader.press("k");
    assert_eq!(shown_rows(&mut reader)[0], "Pages");
    reader.press("ctrl-d");
    let rows_after_half_a_box = shown_rows(&mut reader);
    assert_ne!(rows_after_half_a_box[0], "Pages");
    reader.press("ctrl-u");
    assert_eq!(shown_rows(&mut reader)[0], "Pages");
}

#[test]
fn a_slash_narrows_the_keys_box_to_the_rows_that_hold_the_typed_text() {
    let mut reader = TestReader::open(BOOK);
    reader.type_text("?/mark");
    assert_eq!(
        reader.words_of_the_window(),
        "a page\nkeys box\nnarrowed by: mark|\nJumps\n  [m] letter  set a mark\n  ['] letter  jump to a mark\n"
    );
    reader.press("enter");
    assert_eq!(
        reader.words_of_the_window(),
        "a page\nkeys box\nnarrowed by: mark\nJumps\n  [m] letter  set a mark\n  ['] letter  jump to a mark\n"
    );
    reader.press("escape");
    assert_eq!(reader.words_of_the_window(), "a page\n");
}

#[test]
fn a_narrowing_finds_a_row_by_its_key() {
    let mut reader = TestReader::open(BOOK);
    reader.type_text("?/Ctrl-g");
    assert_eq!(shown_rows(&mut reader), ["Boxes", "  [Ctrl-g]  position"]);
    reader.press("escape");
    assert_eq!(
        every_row_found_by_scrolling(&mut reader),
        ROWS_OF_NORMAL_MODE
    );
}

#[test]
fn only_escape_closes_the_keys_box_and_no_key_acts_through_it() {
    let mut reader = TestReader::open(BOOK);
    let first_page = reader.lines_of_the_page();
    reader.type_text("?");
    let open_keys_box = reader.words_of_the_window();
    reader.type_text("?q:tbo");
    reader.press("enter");
    assert!(reader.is_open());
    assert_eq!(reader.words_of_the_window(), open_keys_box);
    reader.press("escape");
    assert_eq!(reader.words_of_the_window(), "a page\n");
    assert_eq!(reader.lines_of_the_page(), first_page);
}

#[test]
fn escape_in_the_keys_box_of_visual_mode_goes_back_to_visual_mode() {
    let mut reader = TestReader::open(BOOK);
    reader.type_text("v");
    let cursor = reader.cursor();
    assert!(cursor.is_some());
    reader.type_text("?");
    reader.press("escape");
    assert_eq!(reader.words_of_the_window(), "a page\n");
    assert_eq!(reader.cursor(), cursor);
    reader.press("escape");
    assert_eq!(reader.cursor(), None);
}

#[test]
fn a_question_mark_opens_the_keys_box_in_the_empty_window() {
    let mut reader = TestReader::start(Start::LastBook);
    reader.type_text("?");
    assert_eq!(shown_rows(&mut reader)[0], "Pages");
    reader.press("escape");
    assert_eq!(shown_rows(&mut reader), Vec::<String>::new());
}

#[test]
fn the_keys_box_draws_each_key_in_a_square_under_grey_group_names() {
    let mut reader = TestReader::open(BOOK);
    let grey_pixels_of_the_page = reader.pixel_count_of_the_grey_text();
    reader.type_text("?");
    assert!(reader.pixel_count_of_the_grey_text() > grey_pixels_of_the_page);
}
