use std::ops::Range;
use std::rc::Rc;

use super::table_grid::TableGrid;
use super::table_look::{RowSlice, Slice};
use super::table_rows::{self, Row};
use crate::Pixels;

const PAGE_SHARE_TOO_TALL_TO_REPEAT: f32 = 0.25;

#[derive(Clone)]
pub(super) struct RepeatedRows {
    indices: Range<usize>,
    rows: Rc<[Row]>,
    pub(super) height: Pixels,
    pub(super) space_above: Pixels,
    pub(super) space_below: Pixels,
}

#[derive(Clone, Default)]
pub(super) struct Repeats {
    pub(super) head: Option<RepeatedRows>,
    pub(super) foot: Option<RepeatedRows>,
}

impl RepeatedRows {
    pub(super) fn of(
        rows: &[Row],
        indices: Range<usize>,
        grid: &TableGrid,
        page_height: Pixels,
    ) -> Option<RepeatedRows> {
        let height = table_rows::height_of(rows, grid.gap_between_rows);
        let tallest = RepeatedRows::tallest(indices, grid, page_height)?;
        (height < tallest.height).then(|| RepeatedRows {
            rows: rows.into(),
            height,
            ..tallest
        })
    }

    pub(super) fn tallest(
        indices: Range<usize>,
        grid: &TableGrid,
        page_height: Pixels,
    ) -> Option<RepeatedRows> {
        if indices.is_empty() || grid.body_rows.is_empty() {
            return None;
        }
        let space_at = |row_boundary: usize| {
            let gap = match row_boundary == 0 || row_boundary == grid.row_count {
                true => Pixels::ZERO,
                false => grid.gap_between_rows,
            };
            gap + grid.half_border_at(row_boundary)
        };
        Some(RepeatedRows {
            rows: Rc::default(),
            height: page_height * PAGE_SHARE_TOO_TALL_TO_REPEAT,
            space_above: space_at(indices.start),
            space_below: space_at(indices.end),
            indices,
        })
    }

    pub(super) fn slices_at(&self, page: usize, top: Pixels, gap: Pixels) -> Vec<RowSlice> {
        self.rows
            .iter()
            .enumerate()
            .scan(top, |top, (index, row)| {
                let slice = Slice::whole(*top, row.height);
                *top = slice.bottom + gap;
                Some(RowSlice {
                    row: self.indices.start + index,
                    page,
                    slice,
                    is_repeat: false,
                })
            })
            .collect()
    }

    pub(super) fn copied_rows(&self) -> Vec<Row> {
        self.rows.to_vec()
    }

    fn room(&self) -> Pixels {
        self.space_above + self.height + self.space_below
    }
}

impl Repeats {
    pub(super) fn rows_between(&self, row_count: usize) -> Range<usize> {
        let first = self.head.as_ref().map_or(0, |head| head.indices.end);
        let end = self
            .foot
            .as_ref()
            .map_or(row_count, |foot| foot.indices.start);
        first..end
    }

    pub(super) fn room_above_rows(&self) -> Pixels {
        self.head.as_ref().map_or(Pixels::ZERO, RepeatedRows::room)
    }

    pub(super) fn room_below_rows(&self) -> Pixels {
        self.foot.as_ref().map_or(Pixels::ZERO, RepeatedRows::room)
    }

    pub(super) fn space_above(&self, row: usize, grid: &TableGrid) -> Pixels {
        match &self.head {
            Some(head) if row >= head.indices.end => {
                -head.space_below.min(grid.half_border_at(row))
            }
            _ => grid.space_above(row),
        }
    }

    pub(super) fn space_below(&self, row: usize, grid: &TableGrid) -> Pixels {
        match &self.foot {
            Some(foot) if row < foot.indices.start => {
                -foot.space_above.min(grid.half_border_at(row + 1))
            }
            _ => grid.space_below(row),
        }
    }

    pub(super) fn space_above_table(&self, grid: &TableGrid) -> Pixels {
        self.head.as_ref().map_or(Pixels::ZERO, |head| {
            grid.space_above(head.indices.start) - head.space_above
        })
    }

    pub(super) fn space_below_table(&self, grid: &TableGrid) -> Pixels {
        self.foot.as_ref().map_or(Pixels::ZERO, |foot| {
            grid.space_below(foot.indices.end - 1) - foot.space_below
        })
    }

    pub(super) fn height_beside(&self, rows: &Range<usize>, grid: &TableGrid) -> Pixels {
        let rows_between = self.rows_between(grid.row_count);
        let mut height = self.room_above_rows()
            + self.space_above(rows.start, grid)
            + self.space_below(rows.end - 1, grid)
            + self.room_below_rows();
        if rows.start == rows_between.start {
            height += self.space_above_table(grid);
        }
        if rows.end == rows_between.end {
            height += self.space_below_table(grid);
        }
        height
    }
}
