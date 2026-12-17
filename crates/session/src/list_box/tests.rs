use super::{ListBox, Motion, RowCounts};

const ROWS: RowCounts = RowCounts {
    in_list: 20,
    that_fit: 6,
};

#[test]
fn box_opens_with_selection_in_its_middle() {
    let list_box = ListBox::open_on(10, ROWS);
    assert_eq!(list_box.selected(), 10);
    assert_eq!(list_box.shown_rows(ROWS), 7..13);
}

#[test]
fn box_opened_near_either_list_end_shows_that_end() {
    assert_eq!(ListBox::open_on(1, ROWS).shown_rows(ROWS), 0..6);
    assert_eq!(ListBox::open_on(19, ROWS).shown_rows(ROWS), 14..20);
}

#[test]
fn list_shorter_than_box_shows_whole() {
    let rows = RowCounts {
        in_list: 3,
        that_fit: 6,
    };
    assert_eq!(ListBox::open_on(2, rows).shown_rows(rows), 0..3);
}

#[test]
fn rows_move_only_when_selection_would_leave_box() {
    let mut list_box = ListBox::open_on(0, ROWS);
    list_box.move_by(Motion::Down, Some(5), ROWS);
    assert_eq!(list_box.shown_rows(ROWS), 0..6);
    list_box.move_by(Motion::Down, None, ROWS);
    assert_eq!(list_box.selected(), 6);
    assert_eq!(list_box.shown_rows(ROWS), 1..7);
    list_box.move_by(Motion::Up, Some(2), ROWS);
    assert_eq!(list_box.shown_rows(ROWS), 1..7);
}

#[test]
fn motion_stops_at_list_ends() {
    let mut list_box = ListBox::open_on(3, ROWS);
    list_box.move_by(Motion::Up, Some(9), ROWS);
    assert_eq!(list_box.selected(), 0);
    list_box.move_by(Motion::Down, Some(99), ROWS);
    assert_eq!(list_box.selected(), 19);
    list_box.move_by(Motion::ToFirstRow, None, ROWS);
    assert_eq!(list_box.selected(), 0);
    list_box.move_by(Motion::ToLastRow, None, ROWS);
    assert_eq!(list_box.selected(), 19);
}

#[test]
fn half_box_moves_selection_by_half_rows_that_fit() {
    let mut list_box = ListBox::open_on(0, ROWS);
    list_box.move_by(Motion::HalfBoxDown, None, ROWS);
    assert_eq!(list_box.selected(), 3);
    list_box.move_by(Motion::HalfBoxDown, Some(2), ROWS);
    assert_eq!(list_box.selected(), 9);
    list_box.move_by(Motion::HalfBoxUp, None, ROWS);
    assert_eq!(list_box.selected(), 6);
}

#[test]
fn count_before_first_or_last_row_does_nothing() {
    let mut list_box = ListBox::open_on(4, ROWS);
    list_box.move_by(Motion::ToLastRow, Some(3), ROWS);
    assert_eq!(list_box.selected(), 4);
}

#[test]
fn smaller_box_keeps_selection_shown() {
    let mut list_box = ListBox::open_on(0, ROWS);
    list_box.move_by(Motion::Down, Some(5), ROWS);
    let smaller = RowCounts {
        in_list: 20,
        that_fit: 3,
    };
    list_box.keep_selection_shown(smaller);
    assert_eq!(list_box.shown_rows(smaller), 3..6);
}
