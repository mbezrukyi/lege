use std::num::NonZeroUsize;

use content::{ColumnSpan, RowGroup, RowSpan, Table, TableCell, TableRow};

use super::CellAreas;

const TO_GROUP_END: usize = 0;

fn cell(column_count: usize, row_count: usize) -> TableCell {
    TableCell {
        column_span: ColumnSpan(NonZeroUsize::new(column_count).unwrap()),
        row_span: match row_count {
            TO_GROUP_END => RowSpan::ToGroupEnd,
            count => RowSpan::Rows(NonZeroUsize::new(count).unwrap()),
        },
        ..TableCell::default()
    }
}

fn group(rows: &[&[(usize, usize)]]) -> RowGroup {
    RowGroup {
        rows: rows
            .iter()
            .map(|cells| TableRow {
                cells: cells
                    .iter()
                    .map(|(column_count, row_count)| cell(*column_count, *row_count))
                    .collect(),
                ..TableRow::default()
            })
            .collect(),
        ..RowGroup::default()
    }
}

fn areas_in(row_groups: Vec<RowGroup>) -> CellAreas {
    CellAreas::of(&Table {
        row_groups,
        ..Table::default()
    })
}

fn picture_of(row_groups: Vec<RowGroup>) -> Vec<String> {
    let row_count = row_groups.iter().map(|group| group.rows.len()).sum();
    let CellAreas {
        areas,
        slots_in_columns,
    } = areas_in(row_groups);
    let mut slots = vec![vec!['.'; slots_in_columns.len()]; row_count];
    for (name, area) in ('a'..).zip(areas) {
        for row in &mut slots[area.rows] {
            row[area.columns.clone()].fill(name);
        }
    }
    slots.into_iter().map(String::from_iter).collect()
}

#[test]
fn each_cell_takes_first_slot_in_its_row_that_no_cell_from_above_spans() {
    let titles_over_arrows = group(&[
        &[(1, 2), (2, 1), (1, 2), (1, 1)],
        &[(1, 1), (1, 1), (1, 1)],
        &[(1, 1), (1, 1), (1, 1), (1, 1), (1, 1)],
    ]);
    assert_eq!(
        picture_of(vec![titles_over_arrows]),
        ["abbcd", "aefcg", "hijkl"]
    );
}

#[test]
fn row_that_cells_from_above_fill_holds_no_cell() {
    assert_eq!(
        picture_of(vec![group(&[&[(1, 2), (1, 2)], &[], &[(1, 1), (1, 1)]])]),
        ["ab", "ab", "cd"]
    );
}

#[test]
fn cell_ends_with_its_row_group() {
    assert_eq!(
        picture_of(vec![
            group(&[&[(1, 9), (1, 1)], &[(1, 1)]]),
            group(&[&[(1, 1), (1, 1)]]),
        ]),
        ["ab", "ac", "de"]
    );
}

#[test]
fn cell_over_no_rows_runs_to_its_row_group_end() {
    assert_eq!(
        picture_of(vec![
            group(&[
                &[(1, 1), (1, 1)],
                &[(1, TO_GROUP_END), (1, 1)],
                &[(1, 1)],
                &[(1, 1)],
            ]),
            group(&[&[(1, 1), (1, 1)]]),
        ]),
        ["ab", "cd", "ce", "cf", "gh"]
    );
}

#[test]
fn later_cell_lies_over_earlier_one_that_spans_into_its_row() {
    assert_eq!(
        picture_of(vec![group(&[&[(1, 1), (1, 2)], &[(2, 1)]])]),
        ["ab", "cc"]
    );
    let CellAreas { areas, .. } = areas_in(vec![group(&[&[(1, 1), (1, 2)], &[(2, 1)]])]);
    assert_eq!(
        (areas[1].rows.clone(), areas[1].columns.clone()),
        (0..2, 1..2)
    );
}

#[test]
fn longer_cell_keeps_its_slots_below_cell_that_lies_over_it() {
    assert_eq!(
        picture_of(vec![group(&[
            &[(1, 1), (1, 3)],
            &[(2, 1)],
            &[(1, 1), (1, 1)],
        ])]),
        ["ab.", "cc.", "dbe"]
    );
}

#[test]
fn row_with_fewer_cells_leaves_its_last_slots_empty() {
    assert_eq!(
        picture_of(vec![group(&[
            &[(1, 1), (1, 1), (1, 2)],
            &[(1, 1)],
            &[(1, 1)],
        ])]),
        ["abc", "d.c", "e.."]
    );
}

#[test]
fn table_column_is_one_where_some_cell_starts() {
    let slots_in = |rows: &[&[(usize, usize)]]| areas_in(vec![group(rows)]).slots_in_columns;
    assert_eq!(slots_in(&[&[(1, 1), (1, 1)]]), [0..1, 1..2]);
    assert_eq!(
        slots_in(&[&[(1000, 1)], &[(1, 1), (1, 1)]]),
        [0..1, 1..1000]
    );
    assert_eq!(
        slots_in(&[&[(2, 1), (3, 1)], &[(2, 1), (1, 1)]]),
        [0..2, 2..5]
    );
    assert_eq!(slots_in(&[&[], &[]]), []);
    assert_eq!(
        picture_of(vec![group(&[&[(1000, 1)], &[(1, 1), (1, 1)]])]),
        ["aa", "bc"]
    );
}
