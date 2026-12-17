use super::{BoxAction, KindOfBox, ListBox, Motion, RowCounts, bindings_of};
use crate::Key;
use crate::pending_keys::{PendingKeys, Pressed};

const ROWS: RowCounts = RowCounts {
    in_the_list: 20,
    that_fit_in_the_box: 6,
};

#[test]
fn a_box_opens_with_the_selection_in_its_middle() {
    let list_box = ListBox::open_on(10, ROWS);
    assert_eq!(list_box.selected(), 10);
    assert_eq!(list_box.shown_rows(ROWS), 7..13);
}

#[test]
fn a_box_opened_near_an_end_of_the_list_shows_that_end() {
    assert_eq!(ListBox::open_on(1, ROWS).shown_rows(ROWS), 0..6);
    assert_eq!(ListBox::open_on(19, ROWS).shown_rows(ROWS), 14..20);
}

#[test]
fn a_list_shorter_than_the_box_shows_whole() {
    let rows = RowCounts {
        in_the_list: 3,
        that_fit_in_the_box: 6,
    };
    assert_eq!(ListBox::open_on(2, rows).shown_rows(rows), 0..3);
}

#[test]
fn the_rows_move_only_when_the_selection_would_leave_the_box() {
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
fn a_motion_stops_at_the_ends_of_the_list() {
    let mut list_box = ListBox::open_on(3, ROWS);
    list_box.move_by(Motion::Up, Some(9), ROWS);
    assert_eq!(list_box.selected(), 0);
    list_box.move_by(Motion::Down, Some(99), ROWS);
    assert_eq!(list_box.selected(), 19);
    list_box.move_by(Motion::ToTheFirstRow, None, ROWS);
    assert_eq!(list_box.selected(), 0);
    list_box.move_by(Motion::ToTheLastRow, None, ROWS);
    assert_eq!(list_box.selected(), 19);
}

#[test]
fn half_a_box_moves_the_selection_by_half_the_rows_that_fit() {
    let mut list_box = ListBox::open_on(0, ROWS);
    list_box.move_by(Motion::HalfABoxDown, None, ROWS);
    assert_eq!(list_box.selected(), 3);
    list_box.move_by(Motion::HalfABoxDown, Some(2), ROWS);
    assert_eq!(list_box.selected(), 9);
    list_box.move_by(Motion::HalfABoxUp, None, ROWS);
    assert_eq!(list_box.selected(), 6);
}

#[test]
fn a_count_before_the_first_or_the_last_row_does_nothing() {
    let mut list_box = ListBox::open_on(4, ROWS);
    list_box.move_by(Motion::ToTheLastRow, Some(3), ROWS);
    assert_eq!(list_box.selected(), 4);
}

#[test]
fn a_smaller_box_keeps_the_selection_shown() {
    let mut list_box = ListBox::open_on(0, ROWS);
    list_box.move_by(Motion::Down, Some(5), ROWS);
    let smaller = RowCounts {
        in_the_list: 20,
        that_fit_in_the_box: 3,
    };
    list_box.keep_the_selection_shown(smaller);
    assert_eq!(list_box.shown_rows(smaller), 3..6);
}

fn action_of(characters: &str, kind: KindOfBox) -> Option<BoxAction> {
    let mut pending_keys = PendingKeys::default();
    let pressed = characters
        .chars()
        .map(|character| pending_keys.press(Key::Character(character), bindings_of(kind)))
        .last()?;
    match pressed {
        Pressed::Action { action, .. } => Some(action),
        Pressed::MoreKeysToCome | Pressed::Nothing => None,
    }
}

#[test]
fn g_waits_for_a_second_g_in_a_box() {
    assert_eq!(action_of("g", KindOfBox::TableOfContents), None);
    assert_eq!(
        action_of("gg", KindOfBox::TableOfContents),
        Some(BoxAction::Move(Motion::ToTheFirstRow))
    );
}

#[test]
fn a_key_of_normal_mode_does_nothing_in_a_box() {
    for key in ["?", "t", ":"] {
        assert_eq!(action_of(key, KindOfBox::TableOfContents), None, "{key}");
    }
}

#[test]
fn each_box_has_its_own_keys_beside_the_keys_of_every_box() {
    assert_eq!(action_of("/", KindOfBox::TableOfContents), None);
    assert_eq!(
        action_of("/", KindOfBox::RecentBooks),
        Some(BoxAction::Narrow)
    );
    assert_eq!(
        action_of("dd", KindOfBox::RecentBooks),
        Some(BoxAction::RemoveTheSelectedRow)
    );
    assert_eq!(action_of("dd", KindOfBox::FilePicker), None);
    assert_eq!(
        action_of("h", KindOfBox::FilePicker),
        Some(BoxAction::GoUpAFolder)
    );
    assert_eq!(action_of("h", KindOfBox::RecentBooks), None);
}
