use super::column_widths;
use crate::Pixels;

fn widths(natural: &[f32], narrowest: &[f32], room: f32) -> Vec<f32> {
    let pixels = |values: &[f32]| -> Vec<Pixels> { values.iter().copied().map(Pixels).collect() };
    column_widths(&pixels(natural), &pixels(narrowest), Pixels(room))
        .into_iter()
        .map(|width| width.0)
        .collect()
}

#[test]
fn table_that_fits_keeps_text_widths() {
    assert_eq!(
        widths(&[40.0, 60.0], &[20.0, 30.0], 200.0),
        vec![40.0, 60.0]
    );
}

#[test]
fn wide_table_shrinks_each_column_towards_longest_word() {
    assert_eq!(
        widths(&[100.0, 200.0], &[50.0, 50.0], 200.0),
        vec![75.0, 125.0]
    );
}

#[test]
fn table_column_that_can_shrink_to_nothing_has_no_width_when_there_is_no_room() {
    assert_eq!(widths(&[10.0, 20.0], &[0.0, 0.0], 0.0), vec![0.0, 0.0]);
}

#[test]
fn table_with_long_words_shares_column_by_those_words() {
    assert_eq!(
        widths(&[300.0, 300.0], &[100.0, 300.0], 200.0),
        vec![50.0, 150.0]
    );
}
