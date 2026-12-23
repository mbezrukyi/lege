use std::ops::Range;

use content::Sides;

use super::table_grid::{Borders, Cell, CellGround, CollapsedBorders, LayerKind, TableGrid};
use super::{Corners, Fill, Ground, Page, Side};
use crate::decoration::{Edge, border_in, borders_around, ground_in};
use crate::painting::{Area, Painting, PartsKey, Whole};
use crate::{Pixels, wide_tables};

#[derive(Clone)]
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

#[derive(Clone, Copy)]
pub(super) struct RowSlice {
    pub(super) row: usize,
    pub(super) page: usize,
    pub(super) slice: Slice,
    pub(super) is_repeat: bool,
}

#[derive(Clone, Copy)]
pub(super) struct TableDrawing {
    pub(super) drawing: usize,
    pub(super) grounds_below: usize,
}

struct RowsInOrder<'a> {
    rows: &'a [RowSlice],
    between_repeats: Slice,
    table: Slice,
}

struct RowBoundary {
    centre: Pixels,
    edges: Vec<Edge>,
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
    indices: Range<usize>,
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
        let half_crossing = crossing.widest / 2.0;
        RunEnd {
            reach: match joint {
                Joint::Passes | Joint::TurnsCorner => half_crossing,
                Joint::Stops => -half_crossing,
            },
            corner: match joint {
                Joint::TurnsCorner => crossing.widest,
                Joint::Passes | Joint::Stops => Pixels::ZERO,
            },
        }
    }

    fn meets_border(&self) -> bool {
        self.reach != Pixels::ZERO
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

    pub(super) fn heights(&self) -> Range<Pixels> {
        self.top..self.bottom
    }

    pub(super) fn open_at_cuts(&self, edges: Sides<Edge>) -> Sides<Edge> {
        Sides {
            top: match self.is_cut_above {
                true => Edge::NONE,
                false => edges.top,
            },
            bottom: match self.is_cut_below {
                true => Edge::NONE,
                false => edges.bottom,
            },
            ..edges
        }
    }
}

impl TableLook {
    pub(super) fn move_right(&mut self, distance: Pixels) {
        for edges in self.table_columns.iter_mut().chain([&mut self.edges]) {
            edges.start += distance;
            edges.end += distance;
        }
        if let Some(part) = &mut self.wide_table_part {
            part.move_right(distance);
        }
    }

    pub(super) fn sides_of(&self, columns: &Range<usize>) -> Range<Pixels> {
        self.table_columns[columns.start].start..self.table_columns[columns.end - 1].end
    }

    pub(super) fn draw_on(
        &self,
        page: &mut Page,
        rows: &[RowSlice],
        page_edges: &Range<Pixels>,
        table_drawing: TableDrawing,
    ) {
        let (Some(first), Some(last)) = (rows.first(), rows.last()) else {
            return;
        };
        let table = self.slice_between(first, last, page_edges);
        let ground_slice = match table.is_cut_below {
            true => Slice {
                bottom: table.bottom.max(self.lines_bottom_on(page)),
                ..table
            },
            false => table,
        };
        let TableDrawing {
            drawing,
            grounds_below,
        } = table_drawing;
        let mut grounds = Vec::new();
        let chunks: Vec<RowsInOrder> = rows
            .chunk_by(|above, below| {
                above.is_repeat == below.is_repeat && above.row + 1 == below.row
            })
            .map(|rows_in_order| RowsInOrder {
                rows: rows_in_order,
                between_repeats: self.slice_between_repeats(
                    page,
                    rows_in_order,
                    rows,
                    ground_slice,
                ),
                table: ground_slice,
            })
            .collect();
        if let Some(chunk) = chunks.first() {
            let table_area = Area {
                sides: self.edges.clone(),
                heights: ground_slice.heights(),
            };
            let table_grounds = self.grid.grounds.iter();
            grounds.extend(
                table_grounds
                    .filter_map(|ground| self.ground(*ground, &table_area, chunk, drawing)),
            );
        }
        let mut cells: Vec<(&Cell, Range<Pixels>, Slice)> = Vec::new();
        for chunk in &chunks {
            let first_row = chunk.rows[0].row;
            for cell in self.grid.cells_in(first_row..first_row + chunk.rows.len()) {
                let slice = slice_over(&cell.area.rows, chunk.rows, &chunk.between_repeats);
                let area = Area {
                    sides: self.sides_of(&cell.area.columns),
                    heights: slice.heights(),
                };
                grounds.extend(
                    cell.grounds
                        .iter()
                        .filter_map(|ground| self.ground(*ground, &area, chunk, drawing)),
                );
                cells.push((cell, area.sides, slice));
            }
        }
        page.grounds.splice(grounds_below..grounds_below, grounds);
        match &self.grid.borders {
            Borders::Separated { around_table } => {
                self.add_borders_around(page, &self.edges, table, around_table);
                for (cell, sides, slice) in &cells {
                    self.add_borders_around(page, sides, *slice, &cell.edges);
                }
            }
            Borders::Collapsed(borders) => {
                let boundaries = self.boundaries_of(rows, borders);
                self.add_borders_between_rows(page, rows, &boundaries, borders);
                self.add_borders_beside_columns(page, rows, &table, &boundaries, borders);
            }
        }
    }

    fn slice_between(
        &self,
        first: &RowSlice,
        last: &RowSlice,
        page_edges: &Range<Pixels>,
    ) -> Slice {
        let starts_table = first.row == 0 && !first.is_repeat && !first.slice.is_cut_above;
        let ends_table =
            last.row + 1 == self.grid.row_count && !last.is_repeat && !last.slice.is_cut_below;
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

    pub(super) fn lines_bottom_on(&self, page: &Page) -> Pixels {
        page.drawn_lines()
            .filter(|line| {
                line.word_and_picture_edges()
                    .any(|(left, _)| self.edges.contains(&left))
            })
            .map(|line| line.top + line.height)
            .fold(Pixels::ZERO, Pixels::max)
    }

    fn slice_between_repeats(
        &self,
        page: &Page,
        rows: &[RowSlice],
        rows_on_page: &[RowSlice],
        table: Slice,
    ) -> Slice {
        let (first, last) = (rows[0], rows[rows.len() - 1]);
        let is_under_repeat = rows_on_page[0].is_repeat && !first.is_repeat;
        let is_over_repeat = rows_on_page[rows_on_page.len() - 1].is_repeat && !last.is_repeat;
        Slice {
            top: match is_under_repeat {
                true => first.slice.top,
                false => table.top,
            },
            bottom: match is_over_repeat {
                true => last.slice.bottom.max(self.lines_bottom_on(page)),
                false => table.bottom,
            },
            ..table
        }
    }

    fn boundaries_of(&self, rows: &[RowSlice], borders: &CollapsedBorders) -> Vec<RowBoundary> {
        let edges_at = |row_boundary: usize| &borders.between_rows[row_boundary];
        (0..=rows.len())
            .map(|index| {
                let row_above = index.checked_sub(1).and_then(|above| rows.get(above));
                let row_below = rows.get(index);
                let edges_below_row_above = row_above
                    .filter(|above| !above.slice.is_cut_below)
                    .map(|above| edges_at(above.row + 1));
                let edges_above_row_below = row_below
                    .filter(|below| !below.slice.is_cut_above)
                    .map(|below| edges_at(below.row));
                let mut edges = vec![Edge::NONE; self.grid.column_count];
                for others in [edges_below_row_above, edges_above_row_below]
                    .into_iter()
                    .flatten()
                {
                    for (edge, other) in edges.iter_mut().zip(others) {
                        edge.contend(*other);
                    }
                }
                let centre = match (row_above, row_below) {
                    (Some(above), _) if above.is_repeat => above.slice.bottom,
                    (_, Some(below)) => below.slice.top,
                    (Some(above), None) => above.slice.bottom,
                    (None, None) => Pixels::ZERO,
                };
                RowBoundary { centre, edges }
            })
            .collect()
    }

    fn ground(
        &self,
        ground: CellGround,
        area: &Area,
        chunk: &RowsInOrder,
        drawing: usize,
    ) -> Option<Ground> {
        let fill = match ground {
            CellGround::Grey => Fill::Grey,
            CellGround::Pictures { layer } => {
                Fill::Pictures(self.painting(layer, area, chunk, drawing)?)
            }
        };
        Some(ground_in(area, fill, self.wide_table_part.as_ref()))
    }

    fn painting(
        &self,
        layer: usize,
        area: &Area,
        chunk: &RowsInOrder,
        drawing: usize,
    ) -> Option<Painting> {
        let painted_layer = &self.grid.painted_layers[layer];
        let is_table = painted_layer.kind == LayerKind::Table;
        let rows = &painted_layer.area.rows;
        let first_row = chunk.rows[0].row;
        let is_on_page =
            is_table || rows.start < first_row + chunk.rows.len() && first_row < rows.end;
        if !is_on_page {
            return None;
        }
        let layer_area = match is_table {
            true => Area {
                sides: self.edges.clone(),
                heights: chunk.table.heights(),
            },
            false => Area {
                sides: self.sides_of(&painted_layer.area.columns),
                heights: slice_over(rows, chunk.rows, &chunk.between_repeats).heights(),
            },
        };
        let is_repeat = !is_table && chunk.rows[0].is_repeat;
        Some(Painting {
            pictures: painted_layer.pictures,
            borders: painted_layer.borders,
            padding: painted_layer.padding,
            part: layer_area.moved_by(-area.sides.start, -area.heights.start),
            whole: match is_repeat {
                true => Whole::ThisPart,
                false => Whole::PartsOnPages(PartsKey { drawing, layer }),
            },
            copies: Vec::new(),
        })
    }

    fn add_borders_around(
        &self,
        page: &mut Page,
        sides: &Range<Pixels>,
        slice: Slice,
        edges: &Sides<Edge>,
    ) {
        page.borders.extend(borders_around(
            &slice.open_at_cuts(*edges),
            sides,
            &slice.heights(),
            self.wide_table_part.as_ref(),
        ));
    }

    fn add_borders_between_rows(
        &self,
        page: &mut Page,
        rows: &[RowSlice],
        boundaries: &[RowBoundary],
        borders: &CollapsedBorders,
    ) {
        for (index, RowBoundary { centre, edges }) in boundaries.iter().enumerate() {
            let row_above = index.checked_sub(1).and_then(|above| rows.get(above));
            let row_below = rows.get(index);
            let side = match row_below {
                Some(_) => Side::Top,
                None => Side::Bottom,
            };
            let crossing_at = |column: usize| {
                Crossing::of([row_above, row_below].map(|row_slice| match row_slice {
                    Some(RowSlice { row, .. }) => borders.beside_columns[*row][column],
                    None => Edge::NONE,
                }))
            };
            for run in runs_of(Boundary::BetweenRows, edges, crossing_at) {
                let left = self.boundary(run.indices.start) - run.start.reach;
                let right = self.boundary(run.indices.end) + run.end.reach;
                let half_width = run.edge.width / 2.0;
                let heights = *centre - half_width..*centre + half_width;
                self.add_border(page, side, run.edge, run.corners(), left..right, heights);
            }
        }
    }

    fn add_borders_beside_columns(
        &self,
        page: &mut Page,
        rows: &[RowSlice],
        table: &Slice,
        boundaries: &[RowBoundary],
        borders: &CollapsedBorders,
    ) {
        let is_open_above = table.is_cut_above && !rows[0].is_repeat;
        let is_open_below = table.is_cut_below && !rows[rows.len() - 1].is_repeat;
        for boundary in 0..=self.grid.column_count {
            let side = match boundary == self.grid.column_count {
                true => Side::Right,
                false => Side::Left,
            };
            let centre = self.boundary(boundary);
            let edges = edges_beside_column(boundary, rows, borders);
            let crossing_at = |index: usize| {
                Crossing::of([boundary.checked_sub(1), Some(boundary)].map(|column| {
                    column
                        .and_then(|column| boundaries[index].edges.get(column).copied())
                        .unwrap_or(Edge::NONE)
                }))
            };
            for run in runs_of(Boundary::BesideColumn, &edges, crossing_at) {
                let Range { start, end } = run.indices;
                let top = match is_open_above && start == 0 && !run.start.meets_border() {
                    true => table.top,
                    false => boundaries[start].centre - run.start.reach,
                };
                let bottom = match is_open_below && end == rows.len() && !run.end.meets_border() {
                    true => table.bottom,
                    false => boundaries[end].centre + run.end.reach,
                };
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
        page.borders.extend(border_in(
            side,
            edge,
            corners,
            sides,
            heights,
            self.wide_table_part.as_ref(),
        ));
    }
}

fn slice_over(spanned_rows: &Range<usize>, rows_on_page: &[RowSlice], table: &Slice) -> Slice {
    let first_on_page = rows_on_page[0].row;
    let end_on_page = first_on_page + rows_on_page.len();
    let first = spanned_rows.start.max(first_on_page);
    let end = spanned_rows.end.min(end_on_page);
    let slice_of = |row: usize| rows_on_page[row - first_on_page].slice;
    let is_cut_above = spanned_rows.start < first || slice_of(first).is_cut_above;
    let is_cut_below = end < spanned_rows.end || slice_of(end - 1).is_cut_below;
    Slice {
        top: match is_cut_above {
            true => table.top,
            false => slice_of(first).top,
        },
        bottom: match is_cut_below {
            true => table.bottom,
            false => slice_of(end - 1).bottom,
        },
        is_cut_above,
        is_cut_below,
    }
}

fn edges_beside_column(
    boundary: usize,
    rows: &[RowSlice],
    borders: &CollapsedBorders,
) -> Vec<Edge> {
    rows.iter()
        .map(|row_slice| borders.beside_columns[row_slice.row][boundary])
        .collect()
}

fn runs_of(
    boundary: Boundary,
    edges: &[Edge],
    crossing_at: impl Fn(usize) -> Crossing,
) -> Vec<Run> {
    let end_at = |index: usize, edge: Edge, next_edge: Option<Edge>| {
        let crossing = crossing_at(index);
        let goes_on = next_edge.is_some_and(Edge::is_drawn);
        RunEnd::of(Joint::of(boundary, edge, goes_on, crossing), crossing)
    };
    let indices: Vec<(usize, Edge)> = edges.iter().copied().enumerate().collect();
    indices
        .chunk_by(|(_, edge), (next_index, next_edge)| {
            let joint = Joint::of(boundary, *edge, true, crossing_at(*next_index));
            edge == next_edge && joint == Joint::Passes
        })
        .filter(|run| run[0].1.is_drawn())
        .map(|run| {
            let (start, edge) = run[0];
            let end = start + run.len();
            let edge_before = start.checked_sub(1).map(|before| edges[before]);
            Run {
                indices: start..end,
                edge,
                start: end_at(start, edge, edge_before),
                end: end_at(end, edge, edges.get(end).copied()),
            }
        })
        .collect()
}
