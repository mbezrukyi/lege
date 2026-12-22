use std::ops::Range;

use content::Sides;

use super::table_grid::{Borders, CollapsedBorders, Edge, TableGrid};
use super::{Border, Corners, Ground, Page, Side};
use crate::{Pixels, wide_tables};

pub(super) struct TableLook {
    pub(super) grid: TableGrid,
    pub(super) edges: Range<Pixels>,
    pub(super) table_columns: Vec<Range<Pixels>>,
    pub(super) wide_table_part: Option<wide_tables::Part>,
}

#[derive(Clone, Copy)]
pub(super) struct Slice {
    pub(super) top: Pixels,
    pub(super) bottom: Pixels,
    pub(super) is_cut_above: bool,
    pub(super) is_cut_below: bool,
}

pub(super) struct RowSlice {
    pub(super) row: usize,
    pub(super) page: usize,
    pub(super) slice: Slice,
}

#[derive(Clone, Copy)]
enum Boundary {
    BetweenRows,
    BesideColumn,
}

#[derive(Clone, Copy)]
struct Crossing {
    widest: Pixels,
    goes_on: bool,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Joint {
    Passes,
    Stops,
    TurnsCorner,
}

struct Run {
    places: Range<usize>,
    edge: Edge,
    start: RunEnd,
    end: RunEnd,
}

struct RunEnd {
    reach: Pixels,
    corner: Pixels,
}

impl Crossing {
    fn of(edges: [Edge; 2]) -> Crossing {
        let [one, other] = edges;
        Crossing {
            widest: one.width.max(other.width),
            goes_on: one.is_drawn() && other.is_drawn(),
        }
    }
}

impl Joint {
    fn of(boundary: Boundary, edge: Edge, goes_on: bool, crossing: Crossing) -> Joint {
        match (goes_on, crossing.goes_on) {
            (false, false) => Joint::TurnsCorner,
            _ if edge.width > crossing.widest => Joint::Passes,
            _ if edge.width < crossing.widest => Joint::Stops,
            (true, false) => Joint::Passes,
            (false, true) => Joint::Stops,
            (true, true) => match boundary {
                Boundary::BetweenRows => Joint::Passes,
                Boundary::BesideColumn => Joint::Stops,
            },
        }
    }
}

impl Run {
    fn corners(&self) -> Corners {
        Corners {
            start: self.start.corner,
            end: self.end.corner,
        }
    }
}

impl RunEnd {
    fn of(joint: Joint, crossing: Crossing) -> RunEnd {
        let half_of_crossing = crossing.widest / 2.0;
        RunEnd {
            reach: match joint {
                Joint::Passes | Joint::TurnsCorner => half_of_crossing,
                Joint::Stops => -half_of_crossing,
            },
            corner: match joint {
                Joint::TurnsCorner => crossing.widest,
                Joint::Passes | Joint::Stops => Pixels::ZERO,
            },
        }
    }
}

impl Slice {
    pub(super) fn whole(top: Pixels, height: Pixels) -> Slice {
        Slice {
            top,
            bottom: top + height,
            is_cut_above: false,
            is_cut_below: false,
        }
    }
}

impl TableLook {
    pub(super) fn draw_on(&self, page: &mut Page, rows: &[RowSlice], page_edges: &Range<Pixels>) {
        let (Some(first), Some(last)) = (rows.first(), rows.last()) else {
            return;
        };
        let table = self.slice_between(first, last, page_edges);
        if self.grid.has_ground {
            page.grounds.push(self.ground(&self.edges, table));
        }
        for RowSlice { row, slice, .. } in rows {
            let cells = self
                .table_columns
                .iter()
                .zip(&self.grid.cells_with_ground[*row]);
            for (table_column, _) in cells.filter(|(_, has_ground)| **has_ground) {
                page.grounds.push(self.ground(table_column, *slice));
            }
        }
        match &self.grid.borders {
            Borders::Separated {
                around_table,
                around_cells,
            } => {
                self.add_borders_around(page, &self.edges, table, around_table);
                for RowSlice { row, slice, .. } in rows {
                    for (table_column, edges) in self.table_columns.iter().zip(&around_cells[*row])
                    {
                        self.add_borders_around(page, table_column, *slice, edges);
                    }
                }
            }
            Borders::Collapsed(borders) => {
                self.add_borders_between_rows(page, rows, borders);
                self.add_borders_beside_columns(page, rows, borders);
            }
        }
    }

    fn slice_between(
        &self,
        first: &RowSlice,
        last: &RowSlice,
        page_edges: &Range<Pixels>,
    ) -> Slice {
        let starts_table = first.row == 0 && !first.slice.is_cut_above;
        let ends_table = last.row + 1 == self.grid.row_count && !last.slice.is_cut_below;
        let ends_with_row = match &self.grid.borders {
            Borders::Separated { .. } => ends_table,
            Borders::Collapsed(_) => !last.slice.is_cut_below,
        };
        Slice {
            top: match starts_table {
                true => first.slice.top - self.grid.space_above(first.row),
                false => page_edges.start,
            },
            bottom: match ends_with_row {
                true => {
                    let bottom = last.slice.bottom + self.grid.space_below(last.row);
                    bottom.min(page_edges.end)
                }
                false => page_edges.end,
            },
            is_cut_above: !starts_table,
            is_cut_below: !ends_table,
        }
    }

    fn ground(&self, sides: &Range<Pixels>, slice: Slice) -> Ground {
        Ground {
            left: sides.start,
            top: slice.top,
            width: sides.end - sides.start,
            height: slice.bottom - slice.top,
            wide_table_part: self.wide_table_part.clone(),
        }
    }

    fn add_borders_around(
        &self,
        page: &mut Page,
        sides: &Range<Pixels>,
        slice: Slice,
        edges: &Sides<Edge>,
    ) {
        let edges = Sides {
            top: match slice.is_cut_above {
                true => Edge::NONE,
                false => edges.top,
            },
            bottom: match slice.is_cut_below {
                true => Edge::NONE,
                false => edges.bottom,
            },
            ..*edges
        };
        let Slice { top, bottom, .. } = slice;
        let left_and_right = Corners {
            start: edges.left.width,
            end: edges.right.width,
        };
        let mut add_horizontal = |side, edge, heights| {
            self.add_border(page, side, edge, left_and_right, sides.clone(), heights);
        };
        add_horizontal(Side::Top, edges.top, top..top + edges.top.width);
        add_horizontal(
            Side::Bottom,
            edges.bottom,
            bottom - edges.bottom.width..bottom,
        );
        let top_and_bottom = Corners {
            start: edges.top.width,
            end: edges.bottom.width,
        };
        let mut add_vertical = |side, edge, sides| {
            self.add_border(page, side, edge, top_and_bottom, sides, top..bottom);
        };
        let Range {
            start: left,
            end: right,
        } = *sides;
        add_vertical(Side::Left, edges.left, left..left + edges.left.width);
        add_vertical(Side::Right, edges.right, right - edges.right.width..right);
    }

    fn add_borders_between_rows(
        &self,
        page: &mut Page,
        rows: &[RowSlice],
        borders: &CollapsedBorders,
    ) {
        for boundary in 0..=rows.len() {
            let row_above = boundary.checked_sub(1).and_then(|above| rows.get(above));
            let row_below = rows.get(boundary);
            let (side, centre, edges) = match (row_above, row_below) {
                (_, Some(RowSlice { row, slice, .. })) if !slice.is_cut_above => {
                    (Side::Top, slice.top, &borders.between_rows[*row])
                }
                (Some(RowSlice { row, slice, .. }), None) if !slice.is_cut_below => {
                    (Side::Bottom, slice.bottom, &borders.between_rows[row + 1])
                }
                _ => continue,
            };
            let crossing_at = |column: usize| {
                Crossing::of([row_above, row_below].map(|row_slice| match row_slice {
                    Some(RowSlice { row, .. }) => borders.beside_columns[*row][column],
                    None => Edge::NONE,
                }))
            };
            for run in runs_of(Boundary::BetweenRows, edges, crossing_at) {
                let left = self.boundary(run.places.start) - run.start.reach;
                let right = self.boundary(run.places.end) + run.end.reach;
                let half_width = run.edge.width / 2.0;
                let heights = centre - half_width..centre + half_width;
                self.add_border(page, side, run.edge, run.corners(), left..right, heights);
            }
        }
    }

    fn add_borders_beside_columns(
        &self,
        page: &mut Page,
        rows: &[RowSlice],
        borders: &CollapsedBorders,
    ) {
        for boundary in 0..=self.grid.column_count {
            let side = match boundary == self.grid.column_count {
                true => Side::Right,
                false => Side::Left,
            };
            let centre = self.boundary(boundary);
            let edges: Vec<Edge> = rows
                .iter()
                .map(|row_slice| borders.beside_columns[row_slice.row][boundary])
                .collect();
            let crossing_at = |place: usize| {
                let crossing = match rows.get(place) {
                    Some(RowSlice { row, slice, .. }) => (!slice.is_cut_above).then_some(*row),
                    None => rows
                        .last()
                        .filter(|last| !last.slice.is_cut_below)
                        .map(|last| last.row + 1),
                }
                .map(|row_boundary| &borders.between_rows[row_boundary]);
                Crossing::of([boundary.checked_sub(1), Some(boundary)].map(|column| {
                    crossing
                        .zip(column)
                        .and_then(|(edges, column)| edges.get(column).copied())
                        .unwrap_or(Edge::NONE)
                }))
            };
            for run in runs_of(Boundary::BesideColumn, &edges, crossing_at) {
                let top = rows[run.places.start].slice.top - run.start.reach;
                let bottom = rows[run.places.end - 1].slice.bottom + run.end.reach;
                let half_width = run.edge.width / 2.0;
                let sides = centre - half_width..centre + half_width;
                self.add_border(page, side, run.edge, run.corners(), sides, top..bottom);
            }
        }
    }

    fn boundary(&self, column: usize) -> Pixels {
        match self.table_columns.get(column) {
            Some(table_column) => table_column.start,
            None => self.edges.end - self.grid.space_around_cells.right,
        }
    }

    fn add_border(
        &self,
        page: &mut Page,
        side: Side,
        edge: Edge,
        corners: Corners,
        sides: Range<Pixels>,
        heights: Range<Pixels>,
    ) {
        if edge.is_drawn() {
            page.borders.push(Border {
                left: sides.start,
                top: heights.start,
                width: sides.end - sides.start,
                height: heights.end - heights.start,
                side,
                style: edge.style,
                corners,
                wide_table_part: self.wide_table_part.clone(),
            });
        }
    }
}

fn runs_of(
    boundary: Boundary,
    edges: &[Edge],
    crossing_at: impl Fn(usize) -> Crossing,
) -> Vec<Run> {
    let end_at = |place: usize, edge: Edge, next_edge: Option<Edge>| {
        let crossing = crossing_at(place);
        let goes_on = next_edge.is_some_and(Edge::is_drawn);
        RunEnd::of(Joint::of(boundary, edge, goes_on, crossing), crossing)
    };
    let places: Vec<(usize, Edge)> = edges.iter().copied().enumerate().collect();
    places
        .chunk_by(|(_, edge), (next_place, next_edge)| {
            let joint = Joint::of(boundary, *edge, true, crossing_at(*next_place));
            edge == next_edge && joint == Joint::Passes
        })
        .filter(|run| run[0].1.is_drawn())
        .map(|run| {
            let (start, edge) = run[0];
            let end = start + run.len();
            let edge_before = start.checked_sub(1).map(|before| edges[before]);
            Run {
                places: start..end,
                edge,
                start: end_at(start, edge, edge_before),
                end: end_at(end, edge, edges.get(end).copied()),
            }
        })
        .collect()
}
