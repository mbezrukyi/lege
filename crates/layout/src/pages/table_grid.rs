use std::ops::Range;

use content::{BorderModel, BorderStyle, Decoration, RowGroup, Sides, Table, TableRow};

use super::{Geometry, Insets};
use crate::Pixels;

#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Edge {
    pub(super) width: Pixels,
    pub(super) style: BorderStyle,
}

pub(super) enum Borders {
    Separated {
        around_table: Sides<Edge>,
        around_cells: Vec<Vec<Sides<Edge>>>,
    },
    Collapsed(CollapsedBorders),
}

pub(super) struct CollapsedBorders {
    pub(super) beside_columns: Vec<Vec<Edge>>,
    pub(super) between_rows: Vec<Vec<Edge>>,
}

pub(super) struct TableGrid {
    pub(super) column_count: usize,
    pub(super) row_count: usize,
    pub(super) gap_between_columns: Pixels,
    pub(super) gap_between_rows: Pixels,
    pub(super) space_around_cells: Sides<Pixels>,
    pub(super) borders: Borders,
    pub(super) has_ground: bool,
    pub(super) cells_with_ground: Vec<Vec<bool>>,
    pub(super) is_visible: bool,
    cell_insets: Vec<Vec<Sides<Pixels>>>,
}

struct GroupedRow<'a> {
    row: &'a TableRow,
    group: Decoration,
    starts_group: bool,
    ends_group: bool,
}

#[derive(Clone, Copy, Default)]
struct GroupedColumn {
    column: Decoration,
    group: Decoration,
    starts_group: bool,
    ends_group: bool,
}

struct Layer {
    decoration: Decoration,
    reaches: Sides<bool>,
}

impl Edge {
    pub(super) const NONE: Edge = Edge {
        width: Pixels::ZERO,
        style: BorderStyle::None,
    };

    pub(super) fn of(border: content::Border, geometry: &Geometry) -> Edge {
        Edge {
            width: geometry.border_width(border.width),
            style: border.style,
        }
    }

    pub(super) fn is_drawn(self) -> bool {
        self.width > Pixels::ZERO
    }

    fn contend(&mut self, other: Edge) {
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

impl Borders {
    fn are_drawn(&self) -> bool {
        match self {
            Borders::Separated {
                around_table,
                around_cells,
            } => around_cells
                .iter()
                .flatten()
                .chain([around_table])
                .flat_map(|edges| [edges.top, edges.right, edges.bottom, edges.left])
                .any(Edge::is_drawn),
            Borders::Collapsed(borders) => borders
                .beside_columns
                .iter()
                .chain(&borders.between_rows)
                .flatten()
                .any(|edge| edge.is_drawn()),
        }
    }
}

impl CollapsedBorders {
    fn of(
        rows: &[GroupedRow<'_>],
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
        for (row, grouped_row) in rows.iter().enumerate() {
            for column in 0..grouped_row.row.cells.len() {
                for layer in layers_at(rows, columns, row, column) {
                    let edges = layer
                        .decoration
                        .border
                        .map(|border| Edge::of(border, geometry));
                    if layer.reaches.top {
                        between_rows[row][column].contend(edges.top);
                    }
                    if layer.reaches.right {
                        beside_columns[row][column + 1].contend(edges.right);
                    }
                    if layer.reaches.bottom {
                        between_rows[row + 1][column].contend(edges.bottom);
                    }
                    if layer.reaches.left {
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

    fn around_cell(&self, row: usize, column: usize) -> Sides<Pixels> {
        Sides {
            top: self.between_rows[row][column],
            right: self.beside_columns[row][column + 1],
            bottom: self.between_rows[row + 1][column],
            left: self.beside_columns[row][column],
        }
        .map(|edge| edge.width / 2.0)
    }

    pub(super) fn widest_between_rows(&self, boundary: usize) -> Pixels {
        widest(self.between_rows[boundary].iter())
    }

    pub(super) fn widest_beside_column(&self, boundary: usize) -> Pixels {
        widest(self.beside_columns.iter().map(|row| &row[boundary]))
    }
}

impl TableGrid {
    pub(super) fn of(
        table: &Table,
        decoration: Decoration,
        insets: &Insets,
        room: Pixels,
        geometry: &Geometry,
    ) -> TableGrid {
        let rows: Vec<GroupedRow<'_>> = table.row_groups.iter().flat_map(grouped_rows).collect();
        let column_count = rows
            .iter()
            .map(|grouped_row| grouped_row.row.cells.len())
            .max()
            .unwrap_or(0);
        let columns = grouped_columns(table, column_count);
        let around_table = decoration.border.map(|border| Edge::of(border, geometry));
        let cells_with_ground = of_each_cell(&rows, |row, column| {
            layers_at(&rows, &columns, row, column)
                .iter()
                .any(|layer| layer.decoration.has_ground)
        });
        let (borders, gap_between_columns, gap_between_rows) = match table.border_model {
            BorderModel::Separated {
                space_between_columns,
                space_between_rows,
            } => (
                Borders::Separated {
                    around_table,
                    around_cells: of_each_cell(&rows, |row, column| {
                        let decoration = rows[row].row.cells[column].decoration;
                        decoration.border.map(|border| Edge::of(border, geometry))
                    }),
                },
                geometry.pixels_of(space_between_columns),
                geometry.pixels_of(space_between_rows),
            ),
            BorderModel::Collapsing => (
                Borders::Collapsed(CollapsedBorders::of(
                    &rows,
                    &columns,
                    around_table,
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
        let cell_insets = of_each_cell(&rows, |row, column| {
            let border = match &borders {
                Borders::Separated { around_cells, .. } => {
                    around_cells[row][column].map(|edge| edge.width)
                }
                Borders::Collapsed(borders) => borders.around_cell(row, column),
            };
            let padding = rows[row].row.cells[column]
                .padding
                .map(|side| geometry.resolved(side, room));
            Sides {
                top: border.top + padding.top,
                right: border.right + padding.right,
                bottom: border.bottom + padding.bottom,
                left: border.left + padding.left,
            }
        });
        let is_visible = borders.are_drawn()
            || decoration.has_ground
            || cells_with_ground
                .iter()
                .flatten()
                .any(|has_ground| *has_ground);
        TableGrid {
            column_count,
            row_count: rows.len(),
            gap_between_columns,
            gap_between_rows,
            space_around_cells,
            borders,
            has_ground: decoration.has_ground,
            cells_with_ground,
            is_visible,
            cell_insets,
        }
    }

    pub(super) fn cell_insets(&self, row: usize, column: usize) -> Sides<Pixels> {
        self.cell_insets[row][column]
    }

    pub(super) fn width_beside_cells(&self) -> Pixels {
        self.space_around_cells.left
            + self.gap_between_columns * self.column_count.saturating_sub(1) as f32
            + self.space_around_cells.right
    }

    pub(super) fn space_above(&self, row: usize) -> Pixels {
        match &self.borders {
            _ if row == 0 => self.space_around_cells.top,
            Borders::Separated { .. } => Pixels::ZERO,
            Borders::Collapsed(borders) => borders.widest_between_rows(row) / 2.0,
        }
    }

    pub(super) fn space_below(&self, row: usize) -> Pixels {
        match &self.borders {
            _ if row + 1 == self.row_count => self.space_around_cells.bottom,
            Borders::Separated { .. } => Pixels::ZERO,
            Borders::Collapsed(borders) => borders.widest_between_rows(row + 1) / 2.0,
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

fn widest<'a>(edges: impl Iterator<Item = &'a Edge>) -> Pixels {
    edges.map(|edge| edge.width).fold(Pixels::ZERO, Pixels::max)
}

fn of_each_cell<T>(rows: &[GroupedRow<'_>], value_of: impl Fn(usize, usize) -> T) -> Vec<Vec<T>> {
    rows.iter()
        .enumerate()
        .map(|(row, grouped_row)| {
            (0..grouped_row.row.cells.len())
                .map(|column| value_of(row, column))
                .collect()
        })
        .collect()
}

fn grouped_rows(group: &RowGroup) -> impl Iterator<Item = GroupedRow<'_>> {
    group
        .rows
        .iter()
        .enumerate()
        .map(|(index, row)| GroupedRow {
            row,
            group: group.decoration,
            starts_group: index == 0,
            ends_group: index + 1 == group.rows.len(),
        })
}

fn grouped_columns(table: &Table, column_count: usize) -> Vec<GroupedColumn> {
    let given = table.column_groups.iter().flat_map(|group| {
        group
            .columns
            .iter()
            .enumerate()
            .map(|(index, column)| GroupedColumn {
                column: *column,
                group: group.decoration,
                starts_group: index == 0,
                ends_group: index + 1 == group.columns.len(),
            })
    });
    let mut columns: Vec<GroupedColumn> = given.take(column_count).collect();
    columns.resize(column_count, GroupedColumn::default());
    columns
}

fn layers_at(
    rows: &[GroupedRow<'_>],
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
            decoration: grouped_row.row.cells[column].decoration,
            reaches: Sides::all(true),
        },
        Layer {
            decoration: grouped_row.row.decoration,
            reaches: Sides {
                top: true,
                right: is_last_column,
                bottom: true,
                left: is_first_column,
            },
        },
        Layer {
            decoration: grouped_row.group,
            reaches: Sides {
                top: grouped_row.starts_group,
                right: is_last_column,
                bottom: grouped_row.ends_group,
                left: is_first_column,
            },
        },
        Layer {
            decoration: grouped_column.column,
            reaches: Sides {
                top: is_first_row,
                right: true,
                bottom: is_last_row,
                left: true,
            },
        },
        Layer {
            decoration: grouped_column.group,
            reaches: Sides {
                top: is_first_row,
                right: grouped_column.ends_group,
                bottom: is_last_row,
                left: grouped_column.starts_group,
            },
        },
    ]
}
