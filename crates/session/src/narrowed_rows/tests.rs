use super::{NarrowedRows, WholeListIndex};
use crate::Key;
use crate::list_box::Motion;

const ROWS_THAT_FIT: usize = 10;

fn four_book_rows() -> NarrowedRows {
    let names = ["The Harbour", "Winter Tide", "the island", "Summer"]
        .map(str::to_string)
        .to_vec();
    NarrowedRows::of(names, WholeListIndex(0), ROWS_THAT_FIT)
}

fn type_text(rows: &mut NarrowedRows, text: &str) {
    for character in text.chars() {
        rows.press_while_narrowing(Key::Character(character), ROWS_THAT_FIT);
    }
}

fn shown(rows: &NarrowedRows) -> Vec<String> {
    rows.shown(ROWS_THAT_FIT)
        .map(|row| {
            let selection_sign = if row.is_selected { "> " } else { "" };
            format!("{selection_sign}{}", row.index.0)
        })
        .collect()
}

#[test]
fn typed_lowercase_text_leaves_rows_that_hold_it_in_any_case() {
    let mut rows = four_book_rows();
    rows.start_narrowing(ROWS_THAT_FIT);
    type_text(&mut rows, "the");
    assert_eq!(shown(&rows), ["> 0", "2"]);
}

#[test]
fn typed_text_with_capital_leaves_only_rows_in_that_exact_case() {
    let mut rows = four_book_rows();
    rows.start_narrowing(ROWS_THAT_FIT);
    type_text(&mut rows, "The");
    assert_eq!(shown(&rows), ["> 0"]);
}

#[test]
fn enter_keeps_rows_left_and_gives_keys_back_to_list() {
    let mut rows = four_book_rows();
    rows.start_narrowing(ROWS_THAT_FIT);
    type_text(&mut rows, "the");
    rows.press_while_narrowing(Key::Enter, ROWS_THAT_FIT);
    assert!(!rows.is_narrowing_being_typed());
    rows.move_by(Motion::Down, None, ROWS_THAT_FIT);
    assert_eq!(rows.selected(), Some(WholeListIndex(2)));
    assert_eq!(
        rows.narrowing().map(|narrowing| narrowing.typed),
        Some("the".to_string())
    );
}

#[test]
fn escape_brings_every_row_back_and_keeps_selected_row() {
    let mut rows = four_book_rows();
    rows.start_narrowing(ROWS_THAT_FIT);
    type_text(&mut rows, "i");
    rows.press_while_narrowing(Key::Escape, ROWS_THAT_FIT);
    assert_eq!(rows.narrowing(), None);
    assert_eq!(shown(&rows), ["0", "> 1", "2", "3"]);
}

#[test]
fn backspace_widens_list_and_on_no_text_ends_narrowing() {
    let mut rows = four_book_rows();
    rows.start_narrowing(ROWS_THAT_FIT);
    type_text(&mut rows, "su");
    assert_eq!(shown(&rows), ["> 3"]);
    rows.press_while_narrowing(Key::Backspace, ROWS_THAT_FIT);
    rows.press_while_narrowing(Key::Backspace, ROWS_THAT_FIT);
    assert!(rows.is_narrowing_being_typed());
    rows.press_while_narrowing(Key::Backspace, ROWS_THAT_FIT);
    assert_eq!(rows.narrowing(), None);
    assert_eq!(shown(&rows).len(), 4);
}

#[test]
fn text_that_no_row_holds_leaves_no_row_and_no_selection() {
    let mut rows = four_book_rows();
    rows.start_narrowing(ROWS_THAT_FIT);
    type_text(&mut rows, "jabberwock");
    assert_eq!(shown(&rows), Vec::<String>::new());
    assert_eq!(rows.selected(), None);
}

#[test]
fn removing_selected_row_selects_next_or_last_row() {
    let mut rows = four_book_rows();
    rows.move_by(Motion::Down, None, ROWS_THAT_FIT);
    rows.remove_selected(ROWS_THAT_FIT);
    assert_eq!(shown(&rows), ["0", "> 1", "2"]);
    rows.move_by(Motion::ToLastRow, None, ROWS_THAT_FIT);
    rows.remove_selected(ROWS_THAT_FIT);
    assert_eq!(shown(&rows), ["0", "> 1"]);
}
