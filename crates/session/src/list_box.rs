use std::ops::Range;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct RowCounts {
    pub(crate) in_list: usize,
    pub(crate) that_fit: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Motion {
    Down,
    Up,
    ToFirstRow,
    ToLastRow,
    HalfBoxDown,
    HalfBoxUp,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct ListBox {
    selected: usize,
    first_shown_row: usize,
}

pub(crate) fn scrolled(
    first_shown_row: usize,
    motion: Motion,
    count: Option<usize>,
    rows: RowCounts,
) -> usize {
    let last_first_shown_row = rows.in_list.saturating_sub(rows.that_fit.max(1));
    let repeats = count.unwrap_or(1);
    let half_box = (rows.that_fit / 2).max(1);
    let first_shown_row = first_shown_row.min(last_first_shown_row);
    match motion {
        Motion::Down => first_shown_row.saturating_add(repeats),
        Motion::Up => first_shown_row.saturating_sub(repeats),
        Motion::HalfBoxDown => first_shown_row.saturating_add(half_box.saturating_mul(repeats)),
        Motion::HalfBoxUp => first_shown_row.saturating_sub(half_box.saturating_mul(repeats)),
        Motion::ToFirstRow | Motion::ToLastRow if count.is_some() => first_shown_row,
        Motion::ToFirstRow => 0,
        Motion::ToLastRow => last_first_shown_row,
    }
    .min(last_first_shown_row)
}

impl ListBox {
    pub(crate) fn open_on(selected: usize, rows: RowCounts) -> ListBox {
        let mut list_box = ListBox {
            selected,
            first_shown_row: selected.saturating_sub(rows.that_fit / 2),
        };
        list_box.keep_selection_shown(rows);
        list_box
    }

    pub(crate) fn selected(&self) -> usize {
        self.selected
    }

    pub(crate) fn shown_rows(&self, rows: RowCounts) -> Range<usize> {
        let end = (self.first_shown_row + rows.that_fit).min(rows.in_list);
        self.first_shown_row.min(end)..end
    }

    pub(crate) fn move_by(&mut self, motion: Motion, count: Option<usize>, rows: RowCounts) {
        let last_row = rows.in_list.saturating_sub(1);
        let repeats = count.unwrap_or(1);
        let half_box = (rows.that_fit / 2).max(1);
        self.selected = match motion {
            Motion::Down => self.selected.saturating_add(repeats),
            Motion::Up => self.selected.saturating_sub(repeats),
            Motion::HalfBoxDown => self
                .selected
                .saturating_add(half_box.saturating_mul(repeats)),
            Motion::HalfBoxUp => self
                .selected
                .saturating_sub(half_box.saturating_mul(repeats)),
            Motion::ToFirstRow | Motion::ToLastRow if count.is_some() => self.selected,
            Motion::ToFirstRow => 0,
            Motion::ToLastRow => last_row,
        }
        .min(last_row);
        self.keep_selection_shown(rows);
    }

    pub(crate) fn keep_selection_shown(&mut self, rows: RowCounts) {
        let rows_that_fit = rows.that_fit.max(1);
        if self.selected < self.first_shown_row {
            self.first_shown_row = self.selected;
        }
        if self.selected >= self.first_shown_row + rows_that_fit {
            self.first_shown_row = self.selected + 1 - rows_that_fit;
        }
        self.first_shown_row = self
            .first_shown_row
            .min(rows.in_list.saturating_sub(rows_that_fit));
    }
}

#[cfg(test)]
mod tests;
