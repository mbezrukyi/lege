use content::{
    Block, BlockStyle, Border, BorderModel, BorderStyle, CellVerticalAlign, ColumnGroup,
    Decoration, Inside, Length, RowGroup, Sides, Size, Table, TableCell, TableRow, TextDirection,
    TextSizes,
};

use super::{
    COLUMN, DIMENSIONS, empty_block, english, holding, over_columns, over_rows,
    pages_in_tall_window, picture, plain, px,
};
use crate::pages::{Page, Side, lay_out};
use crate::{FixedWidthMeasurer, Pixels};

const NO_LINES: Decoration = Decoration {
    border: Sides {
        top: Border::NONE,
        right: Border::NONE,
        bottom: Border::NONE,
        left: Border::NONE,
    },
    has_ground: false,
    painted_pictures: None,
};
const GROUND: Decoration = Decoration {
    has_ground: true,
    painted_pictures: None,
    ..NO_LINES
};

fn border(width: f32, style: BorderStyle) -> Border {
    Border {
        width: Size::Pixels(Pixels(width)),
        style,
    }
}

fn lines(width: f32, style: BorderStyle) -> Decoration {
    Decoration {
        border: Sides::all(border(width, style)),
        has_ground: false,
        painted_pictures: None,
    }
}

fn above_and_below(width: f32) -> Decoration {
    let solid = border(width, BorderStyle::Solid);
    Decoration {
        border: Sides {
            top: solid,
            bottom: solid,
            ..NO_LINES.border
        },
        has_ground: false,
        painted_pictures: None,
    }
}

fn separated_by(space: f32) -> BorderModel {
    let space = Size::Pixels(Pixels(space));
    BorderModel::Separated {
        space_between_columns: space,
        space_between_rows: space,
    }
}

fn cell(decoration: Decoration, text: &str) -> TableCell {
    cell_with(decoration, vec![plain(text)])
}

fn cell_with(decoration: Decoration, blocks: Vec<Block>) -> TableCell {
    TableCell {
        decoration,
        vertical_align: CellVerticalAlign::Top,
        blocks,
        ..TableCell::default()
    }
}

fn row(decoration: Decoration, cells: Vec<TableCell>) -> TableRow {
    TableRow {
        decoration,
        cells,
        ..TableRow::default()
    }
}

fn table_of(border_model: BorderModel, rows: Vec<TableRow>) -> Table {
    Table {
        border_model,
        bodies: vec![RowGroup {
            rows,
            ..RowGroup::default()
        }],
        ..Table::default()
    }
}

fn shown(decoration: Decoration, table: Table) -> Block {
    Block {
        style: BlockStyle {
            decoration,
            ..BlockStyle::default()
        },
        inside: Inside::Table(table),
    }
}

fn with_height(height: f32, block: Block) -> Block {
    Block {
        style: BlockStyle {
            height: px(height),
            ..block.style
        },
        inside: block.inside,
    }
}

fn pages_in_low_window(blocks: Vec<Block>) -> Vec<Page> {
    lay_out(&english(blocks), COLUMN, &DIMENSIONS, &FixedWidthMeasurer)
}

fn page_with(decoration: Decoration, table: Table) -> Page {
    pages_in_tall_window(vec![shown(decoration, table)]).remove(0)
}

fn words_on(page: &Page) -> Vec<(&str, f32, f32)> {
    page.lines
        .iter()
        .flat_map(|line| {
            line.words
                .iter()
                .map(|word| (word.text.as_str(), word.left.0, line.top.0))
        })
        .collect()
}

fn lines_on(page: &Page) -> Vec<String> {
    page.borders
        .iter()
        .map(|border| {
            format!(
                "{:?} {:?} {}-{} by {}-{}",
                border.side,
                border.style,
                border.left.0,
                (border.left + border.width).0,
                border.top.0,
                (border.top + border.height).0
            )
        })
        .collect()
}

fn border_heights(page: &Page, side: Side) -> Vec<(f32, f32)> {
    page.borders
        .iter()
        .filter(|border| border.side == side)
        .map(|border| (border.top.0, (border.top + border.height).0))
        .collect()
}

fn border_corners(page: &Page, side: Side) -> Vec<(f32, f32)> {
    page.borders
        .iter()
        .filter(|border| border.side == side)
        .map(|border| (border.corners.start.0, border.corners.end.0))
        .collect()
}

fn grounds_on(page: &Page) -> Vec<String> {
    page.grounds
        .iter()
        .map(|ground| {
            format!(
                "{}-{} by {}-{}",
                ground.left.0,
                (ground.left + ground.width).0,
                ground.top.0,
                (ground.top + ground.height).0
            )
        })
        .collect()
}

fn numbered_cells(decoration: Decoration, count: usize) -> Vec<TableRow> {
    (1..=count)
        .map(|number| row(NO_LINES, vec![cell(decoration, &format!("r{number}"))]))
        .collect()
}

fn numbered_lines(count: usize) -> Vec<Block> {
    (1..=count)
        .map(|number| plain(&format!("a{number}")))
        .collect()
}

#[test]
fn space_between_cells_and_padding_inside_them_come_from_book() {
    let padded = |text: &str| TableCell {
        padding: Sides::all(px(1.0)),
        ..cell(NO_LINES, text)
    };
    let table = table_of(
        separated_by(2.0),
        vec![
            row(NO_LINES, vec![padded("Rope"), padded("Sail")]),
            row(NO_LINES, vec![padded("Gull"), padded("Tern")]),
        ],
    );
    let pages = pages_in_tall_window(vec![
        plain("Before"),
        shown(NO_LINES, table),
        plain("After"),
    ]);
    assert_eq!(
        words_on(&pages[0]),
        [
            ("Before", 125.0, 20.0),
            ("Rope", 128.0, 43.0),
            ("Sail", 152.0, 43.0),
            ("Gull", 128.0, 67.0),
            ("Tern", 152.0, 67.0),
            ("After", 125.0, 90.0),
        ]
    );
    assert_eq!(pages[0].borders, []);
    assert_eq!(pages[0].grounds, []);
}

#[test]
fn table_and_its_cells_have_their_own_borders_when_they_stand_apart() {
    let padded = |text: &str| TableCell {
        padding: Sides::all(px(1.0)),
        ..cell(lines(1.0, BorderStyle::Inset), text)
    };
    let table = table_of(
        separated_by(2.0),
        vec![row(
            lines(9.0, BorderStyle::Solid),
            vec![padded("Rope"), padded("Sail")],
        )],
    );
    let page = page_with(lines(1.0, BorderStyle::Outset), table);
    assert_eq!(
        lines_on(&page),
        [
            "Top Outset 125-181 by 20-21",
            "Bottom Outset 125-181 by 49-50",
            "Left Outset 125-126 by 20-50",
            "Right Outset 180-181 by 20-50",
            "Top Inset 128-152 by 23-24",
            "Bottom Inset 128-152 by 46-47",
            "Left Inset 128-129 by 23-47",
            "Right Inset 151-152 by 23-47",
            "Top Inset 154-178 by 23-24",
            "Bottom Inset 154-178 by 46-47",
            "Left Inset 154-155 by 23-47",
            "Right Inset 177-178 by 23-47",
        ]
    );
    assert_eq!(
        words_on(&page),
        [("Rope", 130.0, 25.0), ("Sail", 156.0, 25.0)]
    );
}

#[test]
fn collapsed_lines_are_shared_and_stand_on_edges_between_cells() {
    let solid = lines(2.0, BorderStyle::Solid);
    let table = table_of(
        BorderModel::Collapsing,
        vec![
            row(NO_LINES, vec![cell(solid, "Rope"), cell(solid, "Sail")]),
            row(NO_LINES, vec![cell(solid, "Gull"), cell(solid, "Tern")]),
        ],
    );
    let page = page_with(NO_LINES, table);
    assert_eq!(
        lines_on(&page),
        [
            "Top Solid 125-171 by 20-22",
            "Top Solid 127-169 by 42-44",
            "Bottom Solid 125-171 by 64-66",
            "Left Solid 125-127 by 20-66",
            "Left Solid 147-149 by 22-42",
            "Left Solid 147-149 by 44-64",
            "Right Solid 169-171 by 20-66",
        ]
    );
    assert_eq!(
        words_on(&page),
        [
            ("Rope", 127.0, 22.0),
            ("Sail", 149.0, 22.0),
            ("Gull", 127.0, 44.0),
            ("Tern", 149.0, 44.0),
        ]
    );
}

#[test]
fn lines_around_cell_share_its_corners() {
    let decoration = Decoration {
        border: Sides {
            top: border(1.0, BorderStyle::Inset),
            right: border(2.0, BorderStyle::Inset),
            bottom: Border::NONE,
            left: border(3.0, BorderStyle::Inset),
        },
        has_ground: false,
        painted_pictures: None,
    };
    let table = table_of(
        separated_by(2.0),
        vec![row(NO_LINES, vec![cell(decoration, "Rope")])],
    );
    let page = page_with(NO_LINES, table);
    assert_eq!(border_corners(&page, Side::Top), [(3.0, 2.0)]);
    assert_eq!(border_corners(&page, Side::Right), [(1.0, 0.0)]);
    assert_eq!(border_corners(&page, Side::Bottom), []);
    assert_eq!(border_corners(&page, Side::Left), [(1.0, 0.0)]);
}

#[test]
fn collapsed_lines_share_corner_only_where_no_other_line_meets_them() {
    let ridge = lines(2.0, BorderStyle::Ridge);
    let table = table_of(
        BorderModel::Collapsing,
        vec![
            row(NO_LINES, vec![cell(ridge, "Rope"), cell(ridge, "Sail")]),
            row(NO_LINES, vec![cell(ridge, "Gull"), cell(NO_LINES, "Tern")]),
        ],
    );
    let page = page_with(NO_LINES, table);
    assert_eq!(
        lines_on(&page),
        [
            "Top Ridge 125-171 by 20-22",
            "Top Ridge 127-171 by 42-44",
            "Bottom Ridge 125-149 by 64-66",
            "Left Ridge 125-127 by 20-66",
            "Left Ridge 147-149 by 22-42",
            "Left Ridge 147-149 by 44-66",
            "Right Ridge 169-171 by 20-44",
        ]
    );
    assert_eq!(border_corners(&page, Side::Top), [(2.0, 2.0), (0.0, 2.0)]);
    assert_eq!(border_corners(&page, Side::Bottom), [(2.0, 2.0)]);
    assert_eq!(
        border_corners(&page, Side::Left),
        [(2.0, 2.0), (0.0, 0.0), (0.0, 2.0)]
    );
    assert_eq!(border_corners(&page, Side::Right), [(2.0, 2.0)]);
}

#[test]
fn collapsed_line_stops_at_wider_one_that_crosses_it() {
    let thin = lines(1.0, BorderStyle::Solid);
    let mut above_wide_line = cell(thin, "Rope");
    above_wide_line.decoration.border.bottom = border(3.0, BorderStyle::Double);
    let table = table_of(
        BorderModel::Collapsing,
        vec![
            row(NO_LINES, vec![above_wide_line.clone(), above_wide_line]),
            row(NO_LINES, vec![cell(thin, "Gull"), cell(thin, "Tern")]),
        ],
    );
    assert_eq!(
        lines_on(&page_with(NO_LINES, table)),
        [
            "Top Solid 125-168 by 20-21",
            "Top Double 125-168 by 41-44",
            "Bottom Solid 125-168 by 64-65",
            "Left Solid 125-126 by 20-41",
            "Left Solid 125-126 by 44-65",
            "Left Solid 146-147 by 21-41",
            "Left Solid 146-147 by 44-64",
            "Right Solid 167-168 by 20-41",
            "Right Solid 167-168 by 44-65",
        ]
    );
}

#[test]
fn stronger_collapsed_border_shows() {
    let line_between = |left: Border, right: Border| {
        let mut left_cell = cell(NO_LINES, "Rope");
        left_cell.decoration.border.right = left;
        let mut right_cell = cell(NO_LINES, "Sail");
        right_cell.decoration.border.left = right;
        let table = table_of(
            BorderModel::Collapsing,
            vec![row(NO_LINES, vec![left_cell, right_cell])],
        );
        let page = page_with(NO_LINES, table);
        let line = page.borders.first()?;
        Some((line.width.0, line.style))
    };
    let hidden = Border {
        style: BorderStyle::Hidden,
        ..Border::NONE
    };
    let cases = [
        (
            border(3.0, BorderStyle::Inset),
            border(1.0, BorderStyle::Double),
            Some((3.0, BorderStyle::Ridge)),
        ),
        (
            border(1.0, BorderStyle::Dashed),
            border(1.0, BorderStyle::Solid),
            Some((1.0, BorderStyle::Solid)),
        ),
        (
            border(1.0, BorderStyle::Double),
            border(1.0, BorderStyle::Solid),
            Some((1.0, BorderStyle::Double)),
        ),
        (
            border(1.0, BorderStyle::Outset),
            border(1.0, BorderStyle::Inset),
            Some((1.0, BorderStyle::Groove)),
        ),
        (
            Border::NONE,
            border(1.0, BorderStyle::Dotted),
            Some((1.0, BorderStyle::Dotted)),
        ),
        (hidden, border(5.0, BorderStyle::Solid), None),
        (Border::NONE, Border::NONE, None),
    ];
    for (left, right, line) in cases {
        assert_eq!(line_between(left, right), line, "{left:?} {right:?}");
        assert_eq!(line_between(right, left), line, "{right:?} {left:?}");
    }
}

#[test]
fn collapsed_borders_on_rows_groups_and_table_columns_stand_at_their_edges() {
    let columns = ColumnGroup {
        decoration: NO_LINES,
        columns: vec![NO_LINES, lines(2.0, BorderStyle::Solid)],
    };
    let two_cells = |row_decoration: Decoration| {
        row(
            row_decoration,
            vec![cell(NO_LINES, "Rope"), cell(NO_LINES, "Sail")],
        )
    };
    let table = Table {
        border_model: BorderModel::Collapsing,
        column_groups: vec![columns],
        bodies: vec![
            RowGroup {
                decoration: above_and_below(4.0),
                rows: vec![two_cells(NO_LINES), two_cells(NO_LINES)],
            },
            RowGroup {
                decoration: NO_LINES,
                rows: vec![two_cells(NO_LINES), two_cells(above_and_below(2.0))],
            },
        ],
        ..Table::default()
    };
    let page = page_with(NO_LINES, table);
    assert_eq!(
        lines_on(&page),
        [
            "Top Solid 125-169 by 20-24",
            "Top Solid 125-169 by 64-68",
            "Top Solid 125-167 by 88-90",
            "Bottom Solid 125-169 by 110-112",
            "Left Solid 145-147 by 24-64",
            "Left Solid 145-147 by 68-88",
            "Left Solid 145-147 by 90-110",
            "Right Solid 167-169 by 20-64",
            "Right Solid 167-169 by 68-112",
        ]
    );
}

#[test]
fn column_group_line_stands_past_table_column_where_no_cell_starts() {
    let group = ColumnGroup {
        decoration: lines(2.0, BorderStyle::Solid),
        columns: vec![NO_LINES, NO_LINES],
    };
    let cells = vec![
        over_columns(2, cell(NO_LINES, "Rope")),
        cell(NO_LINES, "Sail"),
    ];
    let table = Table {
        column_groups: vec![group],
        ..table_of(BorderModel::Collapsing, vec![row(NO_LINES, cells)])
    };
    let page = page_with(NO_LINES, table);
    assert_eq!(
        lines_on(&page),
        [
            "Top Solid 125-149 by 20-22",
            "Bottom Solid 125-149 by 42-44",
            "Left Solid 125-127 by 20-44",
            "Left Solid 147-149 by 20-44",
        ]
    );
}

#[test]
fn table_columns_from_right_to_left_take_their_borders_and_grounds_with_them() {
    let columns = vec![ColumnGroup {
        decoration: lines(4.0, BorderStyle::Solid),
        columns: vec![NO_LINES, GROUND],
    }];
    let line_at_left = Decoration {
        border: Sides {
            left: border(2.0, BorderStyle::Solid),
            ..NO_LINES.border
        },
        has_ground: false,
        painted_pictures: None,
    };
    let cells = vec![
        cell(line_at_left, "Rope"),
        cell(NO_LINES, "Gull"),
        cell(NO_LINES, "Sails"),
    ];
    let table = Table {
        column_groups: columns,
        ..table_of(BorderModel::Collapsing, vec![row(NO_LINES, cells)])
    };
    let block = Block {
        style: BlockStyle {
            text_direction: TextDirection::RightToLeft,
            ..BlockStyle::default()
        },
        inside: Inside::Table(table),
    };
    let page = pages_in_tall_window(vec![block]).remove(0);
    assert_eq!(
        words_on(&page),
        [
            ("Rope", 176.0, 24.0),
            ("Gull", 154.0, 24.0),
            ("Sails", 125.0, 22.0)
        ]
    );
    assert_eq!(
        lines_on(&page),
        [
            "Top Solid 150-200 by 20-24",
            "Bottom Solid 150-200 by 44-48",
            "Left Solid 150-154 by 20-48",
            "Left Solid 174-176 by 24-44",
            "Right Solid 196-200 by 20-48",
        ]
    );
    assert_eq!(grounds_on(&page), ["152-175 by 22-46"]);
}

#[test]
fn row_and_group_borders_do_not_show_when_cells_stand_apart() {
    let solid = lines(3.0, BorderStyle::Solid);
    let table = Table {
        column_groups: vec![ColumnGroup {
            decoration: solid,
            columns: vec![solid],
        }],
        bodies: vec![RowGroup {
            decoration: solid,
            rows: vec![row(solid, vec![cell(NO_LINES, "Rope")])],
        }],
        border_model: separated_by(2.0),
        ..Table::default()
    };
    let page = page_with(NO_LINES, table);
    assert_eq!(page.borders, []);
    assert_eq!(words_on(&page), [("Rope", 127.0, 22.0)]);
}

#[test]
fn line_is_whole_pixels_wide_and_at_least_one() {
    let width_of = |width: Size| {
        let decoration = Decoration {
            border: Sides::all(Border {
                width,
                style: BorderStyle::Solid,
            }),
            has_ground: false,
            painted_pictures: None,
        };
        let table = table_of(
            separated_by(0.0),
            vec![row(NO_LINES, vec![cell(decoration, "Rope")])],
        );
        page_with(NO_LINES, table).borders[0].height
    };
    assert_eq!(width_of(Size::Pixels(Pixels(0.2))), Pixels(1.0));
    assert_eq!(width_of(Size::Pixels(Pixels(2.9))), Pixels(2.0));
    assert_eq!(width_of(Size::TextSizes(TextSizes(0.35))), Pixels(3.0));
}

#[test]
fn cell_or_row_ground_fills_cells_and_not_space_between_them() {
    let table = table_of(
        separated_by(2.0),
        vec![
            row(NO_LINES, vec![cell(GROUND, "Rope"), cell(NO_LINES, "Sail")]),
            row(GROUND, vec![cell(NO_LINES, "Gull"), cell(NO_LINES, "Tern")]),
        ],
    );
    let page = page_with(NO_LINES, table);
    assert_eq!(
        grounds_on(&page),
        ["127-147 by 22-42", "127-147 by 44-64", "149-169 by 44-64",]
    );
    assert_eq!(page.borders, []);
    assert!(page.has_ground_at(Pixels(130.0), Pixels(30.0)));
    assert!(!page.has_ground_at(Pixels(148.0), Pixels(50.0)));
    assert!(!page.has_ground_at(Pixels(150.0), Pixels(30.0)));
}

#[test]
fn table_ground_fills_it_whole_and_group_or_table_column_ground_fills_its_cells() {
    let two_rows = || {
        vec![
            row(
                NO_LINES,
                vec![cell(NO_LINES, "Rope"), cell(NO_LINES, "Sail")],
            ),
            row(
                NO_LINES,
                vec![cell(NO_LINES, "Gull"), cell(NO_LINES, "Tern")],
            ),
        ]
    };
    let whole = page_with(GROUND, table_of(separated_by(2.0), two_rows()));
    assert_eq!(grounds_on(&whole), ["125-171 by 20-66"]);
    let table_column = Table {
        column_groups: vec![ColumnGroup {
            decoration: NO_LINES,
            columns: vec![NO_LINES, GROUND],
        }],
        ..table_of(BorderModel::Collapsing, two_rows())
    };
    assert_eq!(
        grounds_on(&page_with(NO_LINES, table_column)),
        ["145-165 by 20-40", "145-165 by 40-60"]
    );
    let group = Table {
        border_model: BorderModel::Collapsing,
        bodies: two_rows()
            .into_iter()
            .zip([NO_LINES, GROUND])
            .map(|(row, decoration)| RowGroup {
                decoration,
                rows: vec![row],
            })
            .collect(),
        ..Table::default()
    };
    assert_eq!(
        grounds_on(&page_with(NO_LINES, group)),
        ["125-145 by 40-60", "145-165 by 40-60"]
    );
}

#[test]
fn row_with_fewer_cells_leaves_its_last_places_with_no_line_and_no_ground() {
    let solid = Decoration {
        has_ground: true,
        painted_pictures: None,
        ..lines(2.0, BorderStyle::Solid)
    };
    let rows = || {
        vec![
            row(NO_LINES, vec![cell(solid, "Rope"), cell(solid, "Sail")]),
            row(GROUND, vec![cell(solid, "Gull")]),
        ]
    };
    let apart = page_with(NO_LINES, table_of(separated_by(2.0), rows()));
    assert_eq!(apart.borders.len(), 3 * 4);
    assert_eq!(
        grounds_on(&apart),
        ["127-151 by 22-46", "153-177 by 22-46", "127-151 by 48-72",]
    );
    let collapsed = page_with(NO_LINES, table_of(BorderModel::Collapsing, rows()));
    assert_eq!(
        lines_on(&collapsed),
        [
            "Top Solid 125-171 by 20-22",
            "Top Solid 127-171 by 42-44",
            "Bottom Solid 125-149 by 64-66",
            "Left Solid 125-127 by 20-66",
            "Left Solid 147-149 by 22-42",
            "Left Solid 147-149 by 44-66",
            "Right Solid 169-171 by 20-44",
        ]
    );
    assert_eq!(
        grounds_on(&collapsed),
        ["126-148 by 21-43", "148-170 by 21-43", "126-148 by 43-65",]
    );
}

#[test]
fn row_with_only_empty_cells_keeps_its_borders_and_padding() {
    let empty = TableCell {
        padding: Sides::all(px(1.0)),
        ..cell_with(lines(1.0, BorderStyle::Solid), Vec::new())
    };
    let table = table_of(
        separated_by(2.0),
        vec![
            row(NO_LINES, vec![cell(NO_LINES, "Rope")]),
            row(NO_LINES, vec![empty]),
        ],
    );
    let pages = pages_in_tall_window(vec![shown(NO_LINES, table), plain("After")]);
    assert_eq!(border_heights(&pages[0], Side::Left), [(44.0, 48.0)]);
    assert_eq!(
        words_on(&pages[0]),
        [("Rope", 127.0, 22.0), ("After", 125.0, 50.0)]
    );
}

#[test]
fn height_that_book_gives_table_goes_to_its_rows_inside_frame() {
    let solid = lines(1.0, BorderStyle::Solid);
    let table = table_of(
        separated_by(2.0),
        vec![
            row(NO_LINES, vec![cell(solid, "Rope")]),
            row(NO_LINES, vec![cell_with(solid, numbered_lines(2))]),
        ],
    );
    let tall_table = with_height(104.0, shown(solid, table));
    let pages = pages_in_tall_window(vec![tall_table, plain("After")]);
    assert_eq!(
        border_heights(&pages[0], Side::Left),
        [(20.0, 124.0), (23.0, 56.0), (58.0, 121.0)]
    );
    assert_eq!(
        words_on(&pages[0]),
        [
            ("Rope", 129.0, 24.0),
            ("a1", 129.0, 59.0),
            ("a2", 129.0, 79.0),
            ("After", 125.0, 124.0),
        ]
    );
}

#[test]
fn height_that_book_gives_table_goes_evenly_to_its_rows_when_all_are_empty() {
    let empty_cell = TableCell {
        padding: Sides {
            left: px(10.0),
            ..Sides::all(Length::ZERO)
        },
        ..cell_with(GROUND, Vec::new())
    };
    let table = table_of(
        separated_by(0.0),
        vec![
            row(NO_LINES, vec![empty_cell.clone()]),
            row(NO_LINES, Vec::new()),
            row(NO_LINES, vec![empty_cell]),
        ],
    );
    let tall_table = with_height(90.0, shown(NO_LINES, table));
    let pages = pages_in_tall_window(vec![tall_table, plain("After")]);
    assert_eq!(
        grounds_on(&pages[0]),
        ["125-135 by 20-50", "125-135 by 80-110"]
    );
    assert_eq!(words_on(&pages[0]), [("After", 125.0, 110.0)]);
}

#[test]
fn height_that_book_gives_table_never_makes_its_rows_lower() {
    let table = table_of(
        separated_by(0.0),
        vec![row(NO_LINES, vec![cell(NO_LINES, "Rope")])],
    );
    let low_table = with_height(10.0, shown(NO_LINES, table));
    let pages = pages_in_tall_window(vec![low_table, plain("After")]);
    assert_eq!(
        words_on(&pages[0]),
        [("Rope", 125.0, 20.0), ("After", 125.0, 40.0)]
    );
}

#[test]
fn page_that_ends_between_rows_leaves_frame_open_and_rows_whole() {
    let solid = lines(1.0, BorderStyle::Solid);
    let framed = Decoration {
        has_ground: true,
        painted_pictures: None,
        ..solid
    };
    let table = table_of(separated_by(2.0), numbered_cells(solid, 8));
    let pages = pages_in_low_window(vec![shown(framed, table), plain("After")]);
    assert_eq!(pages.len(), 2);
    assert_eq!(
        border_heights(&pages[0], Side::Left),
        [
            (20.0, 180.0),
            (23.0, 45.0),
            (47.0, 69.0),
            (71.0, 93.0),
            (95.0, 117.0),
            (119.0, 141.0),
            (143.0, 165.0),
        ]
    );
    assert_eq!(border_heights(&pages[0], Side::Top).len(), 7);
    assert_eq!(border_heights(&pages[0], Side::Bottom).len(), 6);
    assert_eq!(border_corners(&pages[0], Side::Left)[0], (1.0, 0.0));
    assert_eq!(border_corners(&pages[1], Side::Left)[0], (0.0, 1.0));
    assert_eq!(
        border_heights(&pages[1], Side::Left),
        [(20.0, 69.0), (20.0, 42.0), (44.0, 66.0)]
    );
    assert_eq!(
        border_heights(&pages[1], Side::Top),
        [(20.0, 21.0), (44.0, 45.0)]
    );
    assert_eq!(
        border_heights(&pages[1], Side::Bottom),
        [(68.0, 69.0), (41.0, 42.0), (65.0, 66.0)]
    );
    assert_eq!(grounds_on(&pages[0]), ["125-143 by 20-180"]);
    assert_eq!(grounds_on(&pages[1]), ["125-143 by 20-69"]);
    assert_eq!(words_on(&pages[1])[2], ("After", 125.0, 69.0));
}

#[test]
fn collapsed_line_between_rows_shows_on_both_pages_that_part_them() {
    let solid = lines(2.0, BorderStyle::Solid);
    let table = table_of(BorderModel::Collapsing, numbered_cells(solid, 9));
    let pages = pages_in_low_window(vec![shown(GROUND, table), plain("After")]);
    assert_eq!(pages.len(), 2);
    assert_eq!(border_heights(&pages[0], Side::Top).len(), 7);
    assert_eq!(border_heights(&pages[0], Side::Bottom), [(174.0, 176.0)]);
    assert_eq!(border_heights(&pages[0], Side::Left), [(20.0, 176.0)]);
    assert_eq!(
        border_heights(&pages[1], Side::Top),
        [(20.0, 22.0), (42.0, 44.0)]
    );
    assert_eq!(border_heights(&pages[1], Side::Bottom), [(64.0, 66.0)]);
    assert_eq!(border_heights(&pages[1], Side::Left), [(20.0, 66.0)]);
    assert_eq!(grounds_on(&pages[0]), ["125-139 by 20-176"]);
    assert_eq!(grounds_on(&pages[1]), ["125-139 by 20-66"]);
    assert_eq!(words_on(&pages[1])[0], ("r8", 127.0, 22.0));
    assert_eq!(words_on(&pages[1])[2], ("After", 125.0, 66.0));
}

#[test]
fn side_line_that_no_line_crosses_reaches_table_edge_only_where_page_cuts_table() {
    let wide = lines(6.0, BorderStyle::Solid);
    let line_at_left = Decoration {
        border: Sides {
            left: border(2.0, BorderStyle::Solid),
            ..NO_LINES.border
        },
        has_ground: false,
        painted_pictures: None,
    };
    let rows = [true, false, true, true, true, true, false, false, true].map(|has_line| {
        let decoration = match has_line {
            true => line_at_left,
            false => NO_LINES,
        };
        row(NO_LINES, vec![cell(decoration, "a"), cell(wide, "b")])
    });
    let table = table_of(BorderModel::Collapsing, rows.into());
    let pages = pages_in_low_window(vec![plain("Before"), shown(NO_LINES, table)]);
    assert_eq!(pages.len(), 2);
    assert_eq!(
        border_heights(&pages[0], Side::Left),
        [(43.0, 69.0), (95.0, 176.0), (40.0, 176.0)]
    );
    assert_eq!(
        border_heights(&pages[1], Side::Left),
        [(20.0, 49.0), (101.0, 127.0), (20.0, 130.0)]
    );
}

#[test]
fn side_line_turns_corner_where_page_cuts_table_and_other_cells_have_wider_lines() {
    let thin = lines(2.0, BorderStyle::Solid);
    let wide = lines(6.0, BorderStyle::Solid);
    let rows = vec![row(NO_LINES, vec![cell(thin, "a"), cell(wide, "b")]); 9];
    let table = table_of(BorderModel::Collapsing, rows);
    let pages = pages_in_low_window(vec![plain("Before"), shown(NO_LINES, table)]);
    assert_eq!(pages.len(), 2);
    assert_eq!(border_heights(&pages[0], Side::Left)[0], (42.0, 174.0));
    assert_eq!(border_heights(&pages[1], Side::Left)[0], (22.0, 128.0));
}

#[test]
fn cut_cells_are_open_at_page_end_and_shorter_one_goes_on_empty() {
    let solid = Decoration {
        has_ground: true,
        painted_pictures: None,
        ..lines(1.0, BorderStyle::Solid)
    };
    let table = table_of(
        separated_by(2.0),
        vec![row(
            NO_LINES,
            vec![cell_with(solid, numbered_lines(10)), cell(solid, "b1")],
        )],
    );
    let pages = pages_in_low_window(vec![
        shown(lines(1.0, BorderStyle::Solid), table),
        plain("After"),
    ]);
    assert_eq!(pages.len(), 2);
    assert_eq!(
        border_heights(&pages[0], Side::Top),
        [(20.0, 21.0), (23.0, 24.0), (23.0, 24.0)]
    );
    assert_eq!(
        border_heights(&pages[0], Side::Left),
        [(20.0, 180.0), (23.0, 180.0), (23.0, 180.0)]
    );
    assert_eq!(border_heights(&pages[0], Side::Bottom), []);
    assert_eq!(
        grounds_on(&pages[0]),
        ["128-145 by 23-180", "147-159 by 23-180"]
    );
    assert_eq!(border_heights(&pages[1], Side::Top), []);
    assert_eq!(
        border_heights(&pages[1], Side::Left),
        [(20.0, 84.0), (20.0, 81.0), (20.0, 81.0)]
    );
    assert_eq!(
        border_heights(&pages[1], Side::Bottom),
        [(83.0, 84.0), (80.0, 81.0), (80.0, 81.0)]
    );
    assert_eq!(
        words_on(&pages[1]),
        [
            ("a8", 129.0, 20.0),
            ("a9", 129.0, 40.0),
            ("a10", 129.0, 60.0),
            ("After", 125.0, 84.0),
        ]
    );
}

#[test]
fn collapsed_lines_beside_cut_cells_run_to_page_end() {
    let solid = lines(2.0, BorderStyle::Solid);
    let table = table_of(
        BorderModel::Collapsing,
        vec![row(
            NO_LINES,
            vec![cell_with(solid, numbered_lines(10)), cell(solid, "b1")],
        )],
    );
    let pages = pages_in_low_window(vec![shown(NO_LINES, table)]);
    assert_eq!(border_heights(&pages[0], Side::Top), [(20.0, 22.0)]);
    assert_eq!(
        border_heights(&pages[0], Side::Left),
        [(20.0, 180.0), (22.0, 180.0)]
    );
    assert_eq!(border_corners(&pages[0], Side::Left)[0], (2.0, 0.0));
    assert_eq!(border_corners(&pages[1], Side::Left)[0], (0.0, 2.0));
    assert_eq!(border_heights(&pages[0], Side::Bottom), []);
    assert_eq!(border_heights(&pages[1], Side::Top), []);
    assert_eq!(
        border_heights(&pages[1], Side::Left),
        [(20.0, 82.0), (20.0, 80.0)]
    );
    assert_eq!(border_heights(&pages[1], Side::Bottom), [(80.0, 82.0)]);
}

#[test]
fn last_cell_line_goes_to_next_page_when_border_under_it_does_not_fit() {
    let padded = TableCell {
        padding: Sides::all(px(10.0)),
        ..cell_with(lines(1.0, BorderStyle::Solid), numbered_lines(7))
    };
    let table = table_of(separated_by(2.0), vec![row(NO_LINES, vec![padded])]);
    let pages = pages_in_low_window(vec![shown(lines(1.0, BorderStyle::Solid), table)]);
    assert_eq!(pages[0].lines.len(), 6);
    assert_eq!(words_on(&pages[1]), [("a7", 139.0, 20.0)]);
    assert_eq!(
        border_heights(&pages[1], Side::Bottom),
        [(53.0, 54.0), (50.0, 51.0)]
    );
}

#[test]
fn line_stays_inside_its_cell_when_space_below_it_does_not_fit_on_page() {
    let padded = TableCell {
        padding: Sides::all(px(10.0)),
        ..cell_with(
            lines(1.0, BorderStyle::Solid),
            vec![plain("Rope"), empty_block(px(120.0))],
        )
    };
    let table = table_of(separated_by(0.0), vec![row(NO_LINES, vec![padded])]);
    let pages = pages_in_low_window(vec![shown(NO_LINES, table)]);
    assert_eq!(words_on(&pages[0]), [("Rope", 136.0, 31.0)]);
}

#[test]
fn line_stays_on_page_that_padding_above_it_fills() {
    let padded = TableCell {
        padding: Sides {
            top: px(150.0),
            ..Sides::all(Length::ZERO)
        },
        ..cell_with(lines(1.0, BorderStyle::Solid), vec![plain("Rope")])
    };
    let table = table_of(separated_by(0.0), vec![row(NO_LINES, vec![padded])]);
    let pages = pages_in_low_window(vec![shown(NO_LINES, table)]);
    assert_eq!(words_on(&pages[0]), [("Rope", 126.0, 159.0)]);
}

#[test]
fn last_line_in_spanning_cell_goes_to_next_page_when_lines_under_its_last_row_do_not_fit() {
    let solid = lines(1.0, BorderStyle::Solid);
    let spanning_cell = over_rows(2, cell_with(solid, numbered_lines(7)));
    let table = table_of(
        separated_by(2.0),
        vec![
            row(NO_LINES, vec![spanning_cell, cell(solid, "Rope")]),
            row(NO_LINES, vec![cell(solid, "Sail")]),
        ],
    );
    let pages = pages_in_low_window(vec![empty_block(px(14.0)), shown(solid, table)]);
    assert_eq!(words_on(&pages[1]), [("a7", 129.0, 20.0)]);
}

#[test]
fn last_row_in_inner_table_goes_to_next_page_when_space_under_it_does_not_fit() {
    let inner = shown(
        NO_LINES,
        table_of(separated_by(6.0), numbered_cells(NO_LINES, 6)),
    );
    let outer_cell = cell_with(lines(1.0, BorderStyle::Solid), vec![inner]);
    let table = table_of(separated_by(0.0), vec![row(NO_LINES, vec![outer_cell])]);
    let pages = pages_in_low_window(vec![shown(NO_LINES, table)]);
    assert_eq!(pages[0].lines.len(), 5);
    assert_eq!(words_on(&pages[1]), [("r6", 132.0, 20.0)]);
}

#[test]
fn row_that_does_not_fit_with_its_lines_goes_to_next_page_whole() {
    let solid = lines(1.0, BorderStyle::Solid);
    let mut blocks = numbered_lines(7);
    blocks.push(shown(
        solid,
        table_of(separated_by(2.0), numbered_cells(solid, 1)),
    ));
    let pages = pages_in_low_window(blocks);
    assert_eq!(pages[0].borders, []);
    assert_eq!(
        border_heights(&pages[1], Side::Left),
        [(20.0, 48.0), (23.0, 45.0)]
    );
}

#[test]
fn table_with_no_lines_lets_page_end_take_space_after_its_last_line() {
    let mut blocks = numbered_lines(7);
    let padded = TableCell {
        padding: Sides {
            bottom: px(10.0),
            ..Sides::all(Length::ZERO)
        },
        ..cell(NO_LINES, "Rope")
    };
    blocks.push(shown(
        NO_LINES,
        table_of(separated_by(0.0), vec![row(NO_LINES, vec![padded])]),
    ));
    assert_eq!(pages_in_low_window(blocks).len(), 1);
}

#[test]
fn picture_taller_than_page_shrinks_until_its_cell_borders_fit_too() {
    let solid = lines(1.0, BorderStyle::Solid);
    let page_with_rows = |rows: Vec<TableRow>| {
        let table = table_of(separated_by(2.0), rows);
        let mut pages = pages_in_low_window(vec![shown(solid, table)]);
        assert_eq!(pages.len(), 1);
        pages.remove(0)
    };
    let page_of =
        |blocks: Vec<Block>| page_with_rows(vec![row(NO_LINES, vec![cell_with(solid, blocks)])]);
    let picture_edges = |page: &Page| {
        let picture = page.pictures().next().unwrap();
        (picture.top.0, (picture.top + picture.height).0)
    };
    let alone = page_of(vec![picture(50, 400)]);
    assert_eq!(picture_edges(&alone), (24.0, 176.0));
    assert_eq!(
        border_heights(&alone, Side::Left),
        [(20.0, 180.0), (23.0, 177.0)]
    );
    let in_block_with_margin = holding(
        BlockStyle {
            margin: Sides::all(px(10.0)),
            ..BlockStyle::default()
        },
        vec![picture(50, 400)],
    );
    let in_spanning_cell = page_with_rows(vec![
        row(
            NO_LINES,
            vec![over_rows(2, cell_with(solid, vec![picture(50, 400)]))],
        ),
        row(NO_LINES, Vec::new()),
    ]);
    assert_eq!(picture_edges(&in_spanning_cell), (24.0, 176.0));
    let with_margin = page_of(vec![in_block_with_margin]);
    assert_eq!(picture_edges(&with_margin), (28.0, 180.0));
    assert_eq!(
        border_heights(&with_margin, Side::Left),
        [(20.0, 180.0), (23.0, 180.0)]
    );
}

#[test]
fn picture_that_fits_only_without_space_and_line_below_it_takes_its_row_to_next_page() {
    let solid = lines(1.0, BorderStyle::Solid);
    let padded_picture = TableCell {
        padding: Sides::all(px(10.0)),
        ..cell_with(solid, vec![picture(60, 45)])
    };
    let cells = vec![padded_picture, cell(solid, "Beside")];
    let table = table_of(separated_by(0.0), vec![row(NO_LINES, cells)]);
    let mut blocks = vec![plain("Before"); 5];
    blocks.push(shown(NO_LINES, table));
    let pages = pages_in_low_window(blocks);
    assert_eq!((pages[0].lines.len(), pages[0].borders.len()), (5, 0));
    assert_eq!(pages[1].pictures().next().unwrap().top, Pixels(31.0));
    assert_eq!(words_on(&pages[1])[0].0, "Beside");
}

#[test]
fn table_inside_cell_shows_its_own_lines_there() {
    let solid = lines(1.0, BorderStyle::Solid);
    let inner = shown(
        solid,
        table_of(
            separated_by(2.0),
            vec![row(NO_LINES, vec![cell(GROUND, "Rope")])],
        ),
    );
    let outer = table_of(
        separated_by(2.0),
        vec![row(NO_LINES, vec![cell_with(solid, vec![inner])])],
    );
    let page = page_with(NO_LINES, outer);
    assert_eq!(
        lines_on(&page),
        [
            "Top Solid 128-154 by 23-24",
            "Bottom Solid 128-154 by 48-49",
            "Left Solid 128-129 by 23-49",
            "Right Solid 153-154 by 23-49",
            "Top Solid 127-155 by 22-23",
            "Bottom Solid 127-155 by 49-50",
            "Left Solid 127-128 by 22-50",
            "Right Solid 154-155 by 22-50",
        ]
    );
    assert_eq!(grounds_on(&page), ["131-151 by 26-46"]);
}

fn table_with_spanning_cells(border_model: BorderModel, decoration: Decoration) -> Table {
    table_of(
        border_model,
        vec![
            row(
                NO_LINES,
                vec![
                    over_rows(2, cell(decoration, "Rope")),
                    over_columns(2, cell(decoration, "Sail")),
                ],
            ),
            row(
                NO_LINES,
                vec![cell(decoration, "Gull"), cell(decoration, "Tern")],
            ),
        ],
    )
}

#[test]
fn lines_go_around_all_that_spanning_cell_covers_when_cells_stand_apart() {
    let page = page_with(
        NO_LINES,
        table_with_spanning_cells(separated_by(2.0), lines(1.0, BorderStyle::Solid)),
    );
    assert_eq!(
        lines_on(&page)[..8],
        [
            "Top Solid 127-149 by 22-23",
            "Bottom Solid 127-149 by 67-68",
            "Left Solid 127-128 by 22-68",
            "Right Solid 148-149 by 22-68",
            "Top Solid 151-197 by 22-23",
            "Bottom Solid 151-197 by 43-44",
            "Left Solid 151-152 by 22-44",
            "Right Solid 196-197 by 22-44",
        ]
    );
}

#[test]
fn no_collapsed_line_runs_inside_spanning_cell() {
    let page = page_with(
        NO_LINES,
        table_with_spanning_cells(BorderModel::Collapsing, lines(2.0, BorderStyle::Solid)),
    );
    assert_eq!(
        lines_on(&page),
        [
            "Top Solid 125-193 by 20-22",
            "Top Solid 149-191 by 42-44",
            "Bottom Solid 125-193 by 64-66",
            "Left Solid 125-127 by 20-66",
            "Left Solid 147-149 by 22-64",
            "Left Solid 169-171 by 44-64",
            "Right Solid 191-193 by 20-66",
        ]
    );
}

#[test]
fn spanning_cell_ground_covers_all_it_spans_and_row_ground_only_cells_that_start_in_it() {
    let table = |row_decorations: [Decoration; 2], cell_decoration: Decoration| {
        table_of(
            separated_by(2.0),
            vec![
                row(
                    row_decorations[0],
                    vec![
                        over_rows(2, cell(cell_decoration, "Rope")),
                        cell(NO_LINES, "Sail"),
                    ],
                ),
                row(row_decorations[1], vec![cell(NO_LINES, "Gull")]),
            ],
        )
    };
    let spanning_cell = "127-147 by 22-64";
    assert_eq!(
        grounds_on(&page_with(NO_LINES, table([NO_LINES; 2], GROUND))),
        [spanning_cell]
    );
    assert_eq!(
        grounds_on(&page_with(NO_LINES, table([GROUND, NO_LINES], NO_LINES))),
        [spanning_cell, "149-169 by 22-42"]
    );
    assert_eq!(
        grounds_on(&page_with(NO_LINES, table([NO_LINES, GROUND], NO_LINES))),
        ["149-169 by 44-64"]
    );
}

#[test]
fn short_row_has_no_line_and_no_ground_where_no_cell_stands() {
    let short = |border_model: BorderModel| {
        let decoration = Decoration {
            has_ground: true,
            painted_pictures: None,
            ..lines(2.0, BorderStyle::Solid)
        };
        let rows = vec![
            row(
                NO_LINES,
                vec![cell(decoration, "Rope"), cell(decoration, "Sail")],
            ),
            row(NO_LINES, vec![cell(decoration, "Gull")]),
        ];
        page_with(NO_LINES, table_of(border_model, rows))
    };
    let apart = short(separated_by(0.0));
    assert_eq!(
        grounds_on(&apart),
        ["125-149 by 20-44", "149-173 by 20-44", "125-149 by 44-68"]
    );
    assert_eq!(border_heights(&apart, Side::Right).len(), 3);
    assert_eq!(
        lines_on(&short(BorderModel::Collapsing)),
        [
            "Top Solid 125-171 by 20-22",
            "Top Solid 127-171 by 42-44",
            "Bottom Solid 125-149 by 64-66",
            "Left Solid 125-127 by 20-66",
            "Left Solid 147-149 by 22-42",
            "Left Solid 147-149 by 44-66",
            "Right Solid 169-171 by 20-44",
        ]
    );
}

fn table_cut_inside_spanning_cell(border_model: BorderModel, decoration: Decoration) -> Vec<Page> {
    let table = table_of(
        border_model,
        vec![
            row(
                NO_LINES,
                vec![
                    over_rows(3, cell_with(decoration, numbered_lines(5))),
                    cell_with(decoration, numbered_lines(2)),
                ],
            ),
            row(NO_LINES, vec![cell_with(decoration, numbered_lines(2))]),
            row(NO_LINES, vec![cell(decoration, "d1")]),
        ],
    );
    let mut blocks: Vec<Block> = (0..5).map(|_| plain("Before")).collect();
    blocks.push(shown(GROUND, table));
    pages_in_low_window(blocks)
}

#[test]
fn spanning_cell_that_stands_apart_stays_open_where_page_cuts_it() {
    let decoration = Decoration {
        has_ground: true,
        painted_pictures: None,
        ..lines(1.0, BorderStyle::Solid)
    };
    let pages = table_cut_inside_spanning_cell(separated_by(2.0), decoration);
    assert_eq!(
        grounds_on(&pages[0]),
        [
            "125-155 by 120-180",
            "127-139 by 122-180",
            "141-153 by 122-164"
        ]
    );
    assert_eq!(
        lines_on(&pages[0])[..3],
        [
            "Top Solid 127-139 by 122-123",
            "Left Solid 127-128 by 122-180",
            "Right Solid 138-139 by 122-180",
        ]
    );
    assert_eq!(
        grounds_on(&pages[1]),
        [
            "125-155 by 20-88",
            "127-139 by 20-86",
            "141-153 by 20-62",
            "141-153 by 64-86"
        ]
    );
    assert_eq!(
        lines_on(&pages[1])[..4],
        [
            "Bottom Solid 127-139 by 85-86",
            "Left Solid 127-128 by 20-86",
            "Right Solid 138-139 by 20-86",
            "Top Solid 141-153 by 20-21",
        ]
    );
}

#[test]
fn collapsed_lines_and_grounds_beside_cut_spanning_cell_end_with_last_whole_row() {
    let decoration = Decoration {
        has_ground: true,
        painted_pictures: None,
        ..lines(2.0, BorderStyle::Solid)
    };
    let pages = table_cut_inside_spanning_cell(BorderModel::Collapsing, decoration);
    assert_eq!(
        grounds_on(&pages[0]),
        [
            "125-151 by 120-164",
            "126-138 by 121-164",
            "138-150 by 121-163"
        ]
    );
    assert_eq!(
        lines_on(&pages[0]),
        [
            "Top Solid 125-151 by 120-122",
            "Bottom Solid 137-151 by 162-164",
            "Left Solid 125-127 by 120-164",
            "Left Solid 137-139 by 122-164",
            "Right Solid 149-151 by 120-164",
        ]
    );
    assert_eq!(
        grounds_on(&pages[1]),
        [
            "125-151 by 20-86",
            "126-138 by 20-85",
            "138-150 by 21-63",
            "138-150 by 63-85"
        ]
    );
    assert_eq!(
        lines_on(&pages[1]),
        [
            "Top Solid 137-151 by 20-22",
            "Top Solid 139-149 by 62-64",
            "Bottom Solid 125-151 by 84-86",
            "Left Solid 125-127 by 20-86",
            "Left Solid 137-139 by 20-84",
            "Right Solid 149-151 by 20-86",
        ]
    );
}

#[test]
fn grounds_cover_words_that_cut_spanning_cell_has_below_last_whole_row() {
    let decoration = Decoration {
        has_ground: true,
        painted_pictures: None,
        ..lines(2.0, BorderStyle::Solid)
    };
    let table = table_of(
        BorderModel::Collapsing,
        vec![
            row(
                NO_LINES,
                vec![
                    over_rows(2, cell_with(decoration, numbered_lines(3))),
                    cell(decoration, "b1"),
                ],
            ),
            row(
                NO_LINES,
                vec![cell_with(decoration, vec![picture(10, 100)])],
            ),
        ],
    );
    let mut blocks = vec![plain("Before"); 4];
    blocks.push(shown(GROUND, table));
    let pages = pages_in_low_window(blocks);
    assert_eq!(
        words_on(&pages[0])[4..],
        [
            ("a1", 127.0, 102.0),
            ("a2", 127.0, 122.0),
            ("a3", 127.0, 142.0),
            ("b1", 139.0, 102.0),
        ]
    );
    assert_eq!(
        grounds_on(&pages[0]),
        [
            "125-151 by 100-162",
            "126-138 by 101-162",
            "138-150 by 101-123"
        ]
    );
    assert_eq!(
        border_heights(&pages[0], Side::Left),
        [(100.0, 124.0), (102.0, 124.0)]
    );
}

#[test]
fn cut_table_inside_cell_has_its_ground_end_with_its_rows_beside_longer_cell() {
    let rows = vec![row(NO_LINES, vec![cell_with(NO_LINES, vec![picture(10, 100)])]); 2];
    let inner = shown(GROUND, table_of(BorderModel::Collapsing, rows));
    let cells = vec![
        cell_with(NO_LINES, numbered_lines(8)),
        cell_with(NO_LINES, vec![inner]),
    ];
    let outer = table_of(BorderModel::Collapsing, vec![row(NO_LINES, cells)]);
    let pages = pages_in_low_window(vec![shown(NO_LINES, outer)]);
    assert_eq!(words_on(&pages[0])[7], ("a8", 125.0, 160.0));
    assert_eq!(grounds_on(&pages[0]), ["135-145 by 20-120"]);
    assert_eq!(grounds_on(&pages[1]), ["135-145 by 20-120"]);
}

#[test]
fn table_that_ends_on_page_has_its_ground_end_with_its_rows_when_words_go_lower() {
    let raised = BlockStyle {
        margin: Sides {
            bottom: px(-10.0),
            ..Sides::default()
        },
        ..BlockStyle::default()
    };
    let table = table_of(
        BorderModel::Collapsing,
        vec![row(
            NO_LINES,
            vec![cell_with(GROUND, vec![holding(raised, vec![plain("a1")])])],
        )],
    );
    let page = page_with(GROUND, table);
    assert_eq!(words_on(&page), [("a1", 125.0, 20.0)]);
    assert_eq!(grounds_on(&page), ["125-135 by 20-30", "125-135 by 20-30"]);
}

#[test]
fn row_that_fills_page_has_its_bottom_line_on_it() {
    let page_end = 180.0;
    let decoration = lines(4.0, BorderStyle::Solid);
    let pages_with = |blocks_beside: Vec<Block>| {
        let table = table_of(
            BorderModel::Collapsing,
            vec![
                row(
                    NO_LINES,
                    vec![
                        over_rows(2, cell_with(decoration, numbered_lines(14))),
                        cell_with(decoration, blocks_beside),
                    ],
                ),
                row(NO_LINES, vec![cell(decoration, "c1")]),
            ],
        );
        let mut blocks = vec![plain("Before"); 5];
        blocks.push(shown(NO_LINES, table));
        pages_in_low_window(blocks)
    };
    let whole = pages_with(vec![plain("b1")]);
    assert_eq!(
        border_heights(&whole[0], Side::Bottom),
        [(page_end - 4.0, page_end)]
    );
    let cut = pages_with(numbered_lines(6));
    assert_eq!(border_heights(&cut[0], Side::Bottom), []);
    assert_eq!(
        border_heights(&cut[1], Side::Bottom),
        [(page_end - 4.0, page_end)]
    );
}
