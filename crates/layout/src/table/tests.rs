use super::{Widths, column_widths, widen_to_hold};
use crate::Pixels;

fn widths(narrowest: f32, natural: f32) -> Widths {
    Widths::between(Pixels(narrowest), Pixels(natural))
}

fn widths_in(columns: &[Widths], room: f32) -> Vec<f32> {
    column_widths(columns, Pixels(room))
        .into_iter()
        .map(|width| width.0)
        .collect()
}

fn widened<const COUNT: usize>(columns: [Widths; COUNT], cell: Widths) -> [(f32, f32); COUNT] {
    let mut columns = columns;
    widen_to_hold(&mut columns, cell);
    columns.map(|column| (column.narrowest.0, column.natural.0))
}

#[test]
fn table_that_fits_keeps_text_widths() {
    assert_eq!(
        widths_in(&[widths(20.0, 40.0), widths(30.0, 60.0)], 200.0),
        [40.0, 60.0]
    );
}

#[test]
fn wide_table_shrinks_each_column_towards_longest_word() {
    assert_eq!(
        widths_in(&[widths(50.0, 100.0), widths(50.0, 200.0)], 200.0),
        [75.0, 125.0]
    );
}

#[test]
fn table_column_that_can_shrink_to_nothing_has_no_width_when_there_is_no_room() {
    assert_eq!(
        widths_in(&[widths(0.0, 10.0), widths(0.0, 20.0)], 0.0),
        [0.0, 0.0]
    );
}

#[test]
fn table_too_wide_for_column_keeps_narrowest_widths() {
    assert_eq!(
        widths_in(&[widths(100.0, 300.0), widths(300.0, 300.0)], 200.0),
        [100.0, 300.0]
    );
}

#[test]
fn table_columns_wide_enough_for_cell_over_them_stay() {
    let columns = [widths(20.0, 40.0), widths(30.0, 60.0)];
    assert_eq!(
        widened(columns, widths(50.0, 100.0)),
        [(20.0, 40.0), (30.0, 60.0)]
    );
}

#[test]
fn what_cell_over_table_columns_needs_more_goes_to_them_in_proportion_to_their_widths() {
    let columns = [widths(20.0, 40.0), widths(30.0, 60.0)];
    assert_eq!(
        widened(columns, widths(50.0, 200.0)),
        [(20.0, 80.0), (30.0, 120.0)]
    );
    assert_eq!(
        widened(columns, widths(200.0, 200.0)),
        [(80.0, 80.0), (120.0, 120.0)]
    );
}

#[test]
fn narrowest_widths_grow_first_towards_what_table_columns_would_like() {
    let columns = [widths(20.0, 120.0), widths(40.0, 40.0)];
    assert_eq!(
        widened(columns, widths(110.0, 160.0)),
        [(70.0, 120.0), (40.0, 40.0)]
    );
}

#[test]
fn table_column_without_width_gets_nothing_until_all_are_without() {
    let nothing = widths(0.0, 0.0);
    assert_eq!(
        widened([widths(10.0, 10.0), nothing], widths(80.0, 80.0)),
        [(80.0, 80.0), (0.0, 0.0)]
    );
    assert_eq!(
        widened([nothing, nothing], widths(80.0, 80.0)),
        [(40.0, 40.0), (40.0, 40.0)]
    );
}
