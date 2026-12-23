use std::ops::Range;

use content::{
    BlockStyle, BorderModel, BorderStyle, Decoration, PaintedPicturesIndex, RowGroup, Sides, Table,
};

use super::{Geometry, Insets};
use crate::cell_areas::{CellArea, CellAreas};
use crate::decoration::{Edge, NO_SIDES};
use crate::{Pixels, TextDirection};

#[derive(Clone)]
pub(super) enum Borders {
    Separated { around_table: Sides<Edge> },
    Collapsed(CollapsedBorders),
}

#[derive(Clone)]
pub(super) struct CollapsedBorders {
    pub(super) beside_columns: Vec<Vec<Edge>>,
    pub(super) between_rows: Vec<Vec<Edge>>,
}

#[derive(Clone)]
pub(super) struct Cell {
    pub(super) area: CellArea,
    pub(super) insets: Sides<Pixels>,
    pub(super) edges: Sides<Edge>,
    pub(super) grounds: Vec<CellGround>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum CellGround {
    Grey,
    Pictures { layer: usize },
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum LayerKind {
    Table,
    TableColumnGroup,
    TableColumn,
    RowGroup,
    Row,
    Cell,
}

#[derive(Clone)]
pub(super) struct PaintedLayer {
    pub(super) kind: LayerKind,
    pub(super) area: CellArea,
    pub(super) pictures: PaintedPicturesIndex,
    pub(super) borders: Sides<Pixels>,
    pub(super) padding: Sides<Pixels>,
}

#[derive(Clone)]
pub(super) struct TableGrid {
    pub(super) column_count: usize,
    pub(super) row_count: usize,
    pub(super) body_rows: Range<usize>,
    pub(super) gap_between_columns: Pixels,
    pub(super) gap_between_rows: Pixels,
    pub(super) space_around_cells: Sides<Pixels>,
    pub(super) borders: Borders,
    pub(super) grounds: Vec<CellGround>,
    pub(super) painted_layers: Vec<PaintedLayer>,
    pub(super) cells: Vec<Cell>,
    pub(super) is_visible: bool,
    longest_row_span: usize,
    filled_columns: Vec<Range<usize>>,
}

struct GroupedRow {
    row: Decoration,
    group: Decoration,
    starts_group: bool,
    ends_group: bool,
}

#[derive(Clone, Copy, Default)]
struct GroupedColumn {
    column: Decoration,
    group: Decoration,
    is_leftmost_in_group: bool,
    is_rightmost_in_group: bool,
}

struct Layer {
    kind: LayerKind,
    decoration: Decoration,
    reaches: Sides<bool>,
}

impl Edge {
    pub(super) fn contend(&mut self, other: Edge) {
        let is_hidden = |edge: Edge| edge.style == BorderStyle::Hidden;
        let order = is_hidden(other)
            .cmp(&is_hidden(*self))
            .then(other.width.0.total_cmp(&self.width.0))
            .then(strength_of(other.style).cmp(&strength_of(self.style)));
        if order.is_gt() {
            *self = other;
        }
    }

    fn collapsed(self) -> Edge {
        Edge {
            style: match self.style {
                BorderStyle::Inset => BorderStyle::Ridge,
                BorderStyle::Outset => BorderStyle::Groove,
                style => style,
            },
            ..self
        }
    }
}

impl LayerKind {
    fn area_at(
        self,
        row: usize,
        column: usize,
        rows: &[GroupedRow],
        columns: &[GroupedColumn],
    ) -> CellArea {
        let group_start = || rows[..=row].iter().rposition(|row| row.starts_group);
        let group_end = || rows[row..].iter().position(|row| row.ends_group);
        let is_leftmost = |column: &GroupedColumn| column.is_leftmost_in_group;
        let is_rightmost = |column: &GroupedColumn| column.is_rightmost_in_group;
        CellArea {
            rows: match self {
                LayerKind::Row => row..row + 1,
                LayerKind::RowGroup => {
                    group_start().unwrap_or(0)
                        ..group_end().map_or(rows.len(), |distance| row + distance + 1)
                }
                _ => 0..rows.len(),
            },
            columns: match self {
                LayerKind::TableColumn => column..column + 1,
                LayerKind::TableColumnGroup => {
                    columns[..=column]
                        .iter()
                        .rposition(is_leftmost)
                        .unwrap_or(0)
                        ..columns[column..]
                            .iter()
                            .position(is_rightmost)
                            .map_or(columns.len(), |distance| column + distance + 1)
                }
                _ => 0..columns.len(),
            },
        }
    }
}

impl GroupedColumn {
    fn mirrored(self) -> GroupedColumn {
        GroupedColumn {
            is_leftmost_in_group: self.is_rightmost_in_group,
            is_rightmost_in_group: self.is_leftmost_in_group,
            ..self
        }
    }
}

impl CollapsedBorders {
    fn of(
        cells: &[(Decoration, CellArea)],
        rows: &[GroupedRow],
        columns: &[GroupedColumn],
        around_table: Sides<Edge>,
        geometry: &Geometry,
    ) -> CollapsedBorders {
        let column_count = columns.len();
        let mut beside_columns = vec![vec![Edge::NONE; column_count + 1]; rows.len()];
        let mut between_rows = vec![vec![Edge::NONE; column_count]; rows.len() + 1];
        for beside_columns in &mut beside_columns {
            beside_columns[0].contend(around_table.left);
            beside_columns[column_count].contend(around_table.right);
        }
        for column in 0..column_count {
            between_rows[0][column].contend(around_table.top);
            between_rows[rows.len()][column].contend(around_table.bottom);
        }
        for (decoration, area) in cells {
            for (row, column) in slots_of(area) {
                for layer in layers_at(*decoration, rows, columns, row, column) {
                    let edges = layer
                        .decoration
                        .border
                        .map(|border| Edge::of(border, geometry.text_size));
                    if layer.reaches.top && row == area.rows.start {
                        between_rows[row][column].contend(edges.top);
                    }
                    if layer.reaches.right && column + 1 == area.columns.end {
                        beside_columns[row][column + 1].contend(edges.right);
                    }
                    if layer.reaches.bottom && row + 1 == area.rows.end {
                        between_rows[row + 1][column].contend(edges.bottom);
                    }
                    if layer.reaches.left && column == area.columns.start {
                        beside_columns[row][column].contend(edges.left);
                    }
                }
            }
        }
        for edge in beside_columns.iter_mut().chain(&mut between_rows).flatten() {
            *edge = edge.collapsed();
        }
        CollapsedBorders {
            beside_columns,
            between_rows,
        }
    }

    fn widths_inside(&self, area: &CellArea) -> Sides<Pixels> {
        let widest_between_rows =
            |boundary: usize| widest(&self.between_rows[boundary][area.columns.clone()]);
        let widest_beside_column = |boundary: usize| {
            let rows = &self.beside_columns[area.rows.clone()];
            widest(rows.iter().map(|row| &row[boundary]))
        };
        Sides {
            top: widest_between_rows(area.rows.start),
            right: widest_beside_column(area.columns.end),
            bottom: widest_between_rows(area.rows.end),
            left: widest_beside_column(area.columns.start),
        }
        .map(|width| width / 2.0)
    }

    fn are_drawn(&self) -> bool {
        self.beside_columns
            .iter()
            .chain(&self.between_rows)
            .flatten()
            .any(|edge| edge.is_drawn())
    }

    pub(super) fn widest_between_rows(&self, boundary: usize) -> Pixels {
        widest(&self.between_rows[boundary])
    }

    pub(super) fn widest_beside_column(&self, boundary: usize) -> Pixels {
        widest(self.beside_columns.iter().map(|row| &row[boundary]))
    }
}

impl TableGrid {
    pub(super) fn of(
        table: &Table,
        style: &BlockStyle,
        insets: &Insets,
        room: Pixels,
        geometry: &Geometry,
    ) -> TableGrid {
        let decoration = style.decoration;
        let CellAreas {
            mut areas,
            slots_in_columns,
        } = CellAreas::of(table);
        let rows: Vec<GroupedRow> = table.row_groups().flat_map(grouped_rows).collect();
        let mut columns = grouped_columns(table, &slots_in_columns);
        let column_count = columns.len();
        if style.text_direction == TextDirection::RightToLeft {
            for area in &mut areas {
                area.columns = column_count - area.columns.end..column_count - area.columns.start;
            }
            columns = columns
                .into_iter()
                .rev()
                .map(GroupedColumn::mirrored)
                .collect();
        }
        let cells: Vec<(Decoration, CellArea)> = table
            .cells()
            .map(|cell| cell.decoration)
            .zip(areas)
            .collect();
        let edges_of = |decoration: Decoration| {
            decoration
                .border
                .map(|border| Edge::of(border, geometry.text_size))
        };
        let (borders, gap_between_columns, gap_between_rows) = match table.border_model {
            BorderModel::Separated {
                space_between_columns,
                space_between_rows,
            } => (
                Borders::Separated {
                    around_table: edges_of(decoration),
                },
                geometry.pixels_of(space_between_columns),
                geometry.pixels_of(space_between_rows),
            ),
            BorderModel::Collapsing => (
                Borders::Collapsed(CollapsedBorders::of(
                    &cells,
                    &rows,
                    &columns,
                    edges_of(decoration),
                    geometry,
                )),
                Pixels::ZERO,
                Pixels::ZERO,
            ),
        };
        let space_around_cells = match &borders {
            Borders::Separated { .. } => Sides {
                top: insets.border.top + insets.padding.top + gap_between_rows,
                right: insets.border.right + insets.padding.right + gap_between_columns,
                bottom: insets.border.bottom + insets.padding.bottom + gap_between_rows,
                left: insets.border.left + insets.padding.left + gap_between_columns,
            },
            Borders::Collapsed(borders) => Sides {
                top: borders.widest_between_rows(0),
                right: borders.widest_beside_column(column_count),
                bottom: borders.widest_between_rows(rows.len()),
                left: borders.widest_beside_column(0),
            }
            .map(|width| width / 2.0),
        };
        let mut filled_columns = vec![column_count..0; rows.len()];
        for (_, area) in &cells {
            for filled in &mut filled_columns[area.rows.clone()] {
                filled.start = area.columns.start.min(filled.start);
                filled.end = area.columns.end.max(filled.end);
            }
        }
        let mut painted_layers = Vec::new();
        let grounds = grounds_of(
            PaintedLayer {
                kind: LayerKind::Table,
                area: CellArea {
                    rows: 0..rows.len(),
                    columns: 0..column_count,
                },
                pictures: PaintedPicturesIndex(0),
                borders: insets.border,
                padding: insets.padding,
            },
            decoration,
            &mut painted_layers,
        );
        let cells: Vec<Cell> = table
            .cells()
            .zip(cells)
            .map(|(cell, (decoration, area))| {
                let (edges, border) = match &borders {
                    Borders::Separated { .. } => {
                        let edges = edges_of(decoration);
                        (edges, edges.map(|edge| edge.width))
                    }
                    Borders::Collapsed(borders) => {
                        (Sides::all(Edge::NONE), borders.widths_inside(&area))
                    }
                };
                let padding = cell.padding.map(|side| geometry.resolved(side, room));
                let Range { start: row, .. } = area.rows;
                let Range { start: column, .. } = area.columns;
                let mut grounds: Vec<CellGround> =
                    layers_at(decoration, &rows, &columns, row, column)
                        .into_iter()
                        .rev()
                        .flat_map(|layer| {
                            let is_cell = layer.kind == LayerKind::Cell;
                            let painted_layer = PaintedLayer {
                                kind: layer.kind,
                                area: match is_cell {
                                    true => area.clone(),
                                    false => layer.kind.area_at(row, column, &rows, &columns),
                                },
                                pictures: PaintedPicturesIndex(0),
                                borders: if is_cell { border } else { NO_SIDES },
                                padding: if is_cell { padding } else { NO_SIDES },
                            };
                            grounds_of(painted_layer, layer.decoration, &mut painted_layers)
                        })
                        .collect();
                grounds.dedup();
                Cell {
                    insets: Sides {
                        top: border.top + padding.top,
                        right: border.right + padding.right,
                        bottom: border.bottom + padding.bottom,
                        left: border.left + padding.left,
                    },
                    edges,
                    grounds,
                    area,
                }
            })
            .collect();
        let first_body_row = table.head.iter().map(|head| head.rows.len()).sum();
        let body_row_count: usize = table.bodies.iter().map(|body| body.rows.len()).sum();
        let has_borders = match &borders {
            Borders::Separated { around_table } => cells
                .iter()
                .map(|cell| &cell.edges)
                .chain([around_table])
                .flat_map(|edges| [edges.top, edges.right, edges.bottom, edges.left])
                .any(Edge::is_drawn),
            Borders::Collapsed(borders) => borders.are_drawn(),
        };
        TableGrid {
            column_count,
            row_count: rows.len(),
            body_rows: first_body_row..first_body_row + body_row_count,
            gap_between_columns,
            gap_between_rows,
            space_around_cells,
            borders,
            is_visible: has_borders
                || !grounds.is_empty()
                || cells.iter().any(|cell| !cell.grounds.is_empty()),
            grounds,
            painted_layers,
            longest_row_span: cells
                .iter()
                .map(|cell| cell.area.rows.len())
                .max()
                .unwrap_or(0),
            cells,
            filled_columns,
        }
    }

    pub(super) fn cells_starting_in(&self, row: usize) -> &[Cell] {
        let start_of = |cell: &Cell| cell.area.rows.start;
        let first = self.cells.partition_point(|cell| start_of(cell) < row);
        let end = self.cells.partition_point(|cell| start_of(cell) <= row);
        &self.cells[first..end]
    }

    pub(super) fn cells_in(&self, rows: Range<usize>) -> impl Iterator<Item = &Cell> {
        let first = self
            .cells
            .partition_point(|cell| cell.area.rows.start + self.longest_row_span <= rows.start);
        let end = self
            .cells
            .partition_point(|cell| cell.area.rows.start < rows.end);
        self.cells[first..end]
            .iter()
            .filter(move |cell| rows.start < cell.area.rows.end)
    }

    pub(super) fn is_leftmost_in_its_rows(&self, area: &CellArea) -> bool {
        self.filled_columns[area.rows.clone()]
            .iter()
            .all(|filled| area.columns.start <= filled.start)
    }

    pub(super) fn is_rightmost_in_its_rows(&self, area: &CellArea) -> bool {
        self.filled_columns[area.rows.clone()]
            .iter()
            .all(|filled| filled.end <= area.columns.end)
    }

    pub(super) fn width_beside_cells(&self) -> Pixels {
        self.space_around_cells.left
            + self.gap_between_columns * self.column_count.saturating_sub(1) as f32
            + self.space_around_cells.right
    }

    pub(super) fn space_above(&self, row: usize) -> Pixels {
        match row {
            0 => self.space_around_cells.top,
            _ => self.half_border_at(row),
        }
    }

    pub(super) fn space_below(&self, row: usize) -> Pixels {
        match row + 1 == self.row_count {
            true => self.space_around_cells.bottom,
            false => self.half_border_at(row + 1),
        }
    }

    pub(super) fn half_border_at(&self, row_boundary: usize) -> Pixels {
        match &self.borders {
            Borders::Separated { .. } => Pixels::ZERO,
            Borders::Collapsed(borders) => borders.widest_between_rows(row_boundary) / 2.0,
        }
    }

    pub(super) fn with_borders(
        &self,
        column: usize,
        table_column: &Range<Pixels>,
    ) -> Range<Pixels> {
        match &self.borders {
            Borders::Separated { .. } => table_column.clone(),
            Borders::Collapsed(borders) => {
                table_column.start - borders.widest_beside_column(column) / 2.0
                    ..table_column.end + borders.widest_beside_column(column + 1) / 2.0
            }
        }
    }

    pub(super) fn widest_space_between_columns(&self) -> Pixels {
        match &self.borders {
            Borders::Separated { .. } => self.gap_between_columns,
            Borders::Collapsed(borders) => (0..=self.column_count)
                .map(|boundary| borders.widest_beside_column(boundary))
                .fold(Pixels::ZERO, Pixels::max),
        }
    }
}

fn grounds_of(
    layer: PaintedLayer,
    decoration: Decoration,
    painted_layers: &mut Vec<PaintedLayer>,
) -> Vec<CellGround> {
    let mut grounds = Vec::new();
    if decoration.has_ground {
        grounds.push(CellGround::Grey);
    }
    if let Some(pictures) = decoration.painted_pictures {
        let known = painted_layers
            .iter()
            .position(|known| known.kind == layer.kind && known.area == layer.area);
        grounds.push(CellGround::Pictures {
            layer: known.unwrap_or(painted_layers.len()),
        });
        if known.is_none() {
            painted_layers.push(PaintedLayer { pictures, ..layer });
        }
    }
    grounds
}

fn strength_of(style: BorderStyle) -> u8 {
    match style {
        BorderStyle::None | BorderStyle::Hidden => 0,
        BorderStyle::Inset => 1,
        BorderStyle::Groove => 2,
        BorderStyle::Outset => 3,
        BorderStyle::Ridge => 4,
        BorderStyle::Dotted => 5,
        BorderStyle::Dashed => 6,
        BorderStyle::Solid => 7,
        BorderStyle::Double => 8,
    }
}

fn widest<'a>(edges: impl IntoIterator<Item = &'a Edge>) -> Pixels {
    edges
        .into_iter()
        .map(|edge| edge.width)
        .fold(Pixels::ZERO, Pixels::max)
}

fn slots_of(area: &CellArea) -> impl Iterator<Item = (usize, usize)> {
    area.rows
        .clone()
        .flat_map(|row| area.columns.clone().map(move |column| (row, column)))
}

fn grouped_rows(group: &RowGroup) -> impl Iterator<Item = GroupedRow> {
    group
        .rows
        .iter()
        .enumerate()
        .map(|(index, row)| GroupedRow {
            row: row.decoration,
            group: group.decoration,
            starts_group: index == 0,
            ends_group: index + 1 == group.rows.len(),
        })
}

fn grouped_columns(table: &Table, slots_in_columns: &[Range<usize>]) -> Vec<GroupedColumn> {
    let given: Vec<GroupedColumn> = table
        .column_groups
        .iter()
        .flat_map(|group| {
            group
                .columns
                .iter()
                .enumerate()
                .map(|(index, column)| GroupedColumn {
                    column: *column,
                    group: group.decoration,
                    is_leftmost_in_group: index == 0,
                    is_rightmost_in_group: index + 1 == group.columns.len(),
                })
        })
        .collect();
    slots_in_columns
        .iter()
        .map(|slots| {
            let mut given = given.iter().take(slots.end).skip(slots.start).copied();
            let first = given.next().unwrap_or_default();
            GroupedColumn {
                is_rightmost_in_group: first.is_rightmost_in_group
                    || given.any(|column| column.is_rightmost_in_group),
                ..first
            }
        })
        .collect()
}

fn layers_at(
    cell: Decoration,
    rows: &[GroupedRow],
    columns: &[GroupedColumn],
    row: usize,
    column: usize,
) -> [Layer; 5] {
    let grouped_row = &rows[row];
    let grouped_column = &columns[column];
    let is_first_row = row == 0;
    let is_last_row = row + 1 == rows.len();
    let is_first_column = column == 0;
    let is_last_column = column + 1 == columns.len();
    [
        Layer {
            kind: LayerKind::Cell,
            decoration: cell,
            reaches: Sides::all(true),
        },
        Layer {
            kind: LayerKind::Row,
            decoration: grouped_row.row,
            reaches: Sides {
                top: true,
                right: is_last_column,
                bottom: true,
                left: is_first_column,
            },
        },
        Layer {
            kind: LayerKind::RowGroup,
            decoration: grouped_row.group,
            reaches: Sides {
                top: grouped_row.starts_group,
                right: is_last_column,
                bottom: grouped_row.ends_group,
                left: is_first_column,
            },
        },
        Layer {
            kind: LayerKind::TableColumn,
            decoration: grouped_column.column,
            reaches: Sides {
                top: is_first_row,
                right: true,
                bottom: is_last_row,
                left: true,
            },
        },
        Layer {
            kind: LayerKind::TableColumnGroup,
            decoration: grouped_column.group,
            reaches: Sides {
                top: is_first_row,
                right: grouped_column.is_rightmost_in_group,
                bottom: is_last_row,
                left: grouped_column.is_leftmost_in_group,
            },
        },
    ]
}
