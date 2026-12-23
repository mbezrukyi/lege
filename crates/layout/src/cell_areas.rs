use std::ops::Range;

use content::{RowGroup, RowSpan, Table};

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct CellArea {
    pub(crate) rows: Range<usize>,
    pub(crate) columns: Range<usize>,
}

pub(crate) struct CellAreas {
    pub(crate) areas: Vec<CellArea>,
    pub(crate) slots_in_columns: Vec<Range<usize>>,
}

impl CellAreas {
    pub(crate) fn of(table: &Table) -> CellAreas {
        let mut areas = Vec::new();
        let mut first_row = 0;
        for group in table.row_groups() {
            add_areas_in(group, first_row, &mut areas);
            first_row += group.rows.len();
        }
        let mut starts: Vec<usize> = areas.iter().map(|area| area.columns.start).collect();
        starts.sort_unstable();
        starts.dedup();
        let last_end = areas.iter().map(|area| area.columns.end).max().unwrap_or(0);
        let column_at = |slot: usize| starts.partition_point(|start| *start < slot);
        for area in &mut areas {
            area.columns = column_at(area.columns.start)..column_at(area.columns.end);
        }
        let ends = starts.iter().skip(1).copied().chain([last_end]);
        CellAreas {
            areas,
            slots_in_columns: starts
                .iter()
                .zip(ends)
                .map(|(start, end)| *start..end)
                .collect(),
        }
    }
}

fn add_areas_in(group: &RowGroup, first_row: usize, areas: &mut Vec<CellArea>) {
    let group_end = first_row + group.rows.len();
    let mut slots_taken_until: Vec<usize> = Vec::new();
    for (row, table_row) in (first_row..).zip(&group.rows) {
        let mut slot = 0;
        for cell in &table_row.cells {
            while slots_taken_until.get(slot).is_some_and(|end| *end > row) {
                slot += 1;
            }
            let area = CellArea {
                rows: row..match cell.row_span {
                    RowSpan::Rows(count) => group_end.min(row + count.get()),
                    RowSpan::ToGroupEnd => group_end,
                },
                columns: slot..slot + cell.column_span.0.get(),
            };
            if slots_taken_until.len() < area.columns.end {
                slots_taken_until.resize(area.columns.end, first_row);
            }
            for taken_until in &mut slots_taken_until[area.columns.clone()] {
                *taken_until = area.rows.end.max(*taken_until);
            }
            slot = area.columns.end;
            areas.push(area);
        }
    }
}

#[cfg(test)]
mod tests;
