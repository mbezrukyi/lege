use content::{
    Block, BlockStyle, Border, BorderModel, BorderStyle, CellVerticalAlign, Decoration, Font,
    Inline, Inside, Marker, RowGroup, Sides, Size, Span, Table, TableCell, TableRow, TextSizes,
};

use super::{
    COLUMN, DIMENSIONS, SENTENCE, english, lines_with, list, over_rows, page_break, paragraph,
    picture, plain, px, span,
};
use crate::pages::{Dimensions, Line, Page, lay_out, page_holding, rows_on_page};
use crate::{FixedWidthMeasurer, Pixels};

const PAGE_TOP: Pixels = Pixels(20.0);
const LINES_ON_PAGE: usize = 8;
const PAGE_QUARTER: f32 = 40.0;

fn cell(blocks: Vec<Block>) -> TableCell {
    TableCell {
        vertical_align: CellVerticalAlign::Top,
        blocks,
        ..TableCell::default()
    }
}

fn row(cells: Vec<TableCell>) -> TableRow {
    TableRow {
        cells,
        ..TableRow::default()
    }
}

fn row_of(text: &str) -> TableRow {
    row(vec![cell(vec![plain(text)])])
}

fn rows_named(name: &str, count: usize) -> Vec<TableRow> {
    (1..=count)
        .map(|number| row_of(&format!("{name}{number}")))
        .collect()
}

fn lines_named(name: &str, count: usize) -> Vec<Block> {
    (1..=count)
        .map(|number| plain(&format!("{name}{number}")))
        .collect()
}

fn group(rows: Vec<TableRow>) -> RowGroup {
    RowGroup {
        rows,
        ..RowGroup::default()
    }
}

fn table_with(head: Vec<TableRow>, body: Vec<TableRow>, foot: Vec<TableRow>) -> Table {
    let group_of = |rows: Vec<TableRow>| (!rows.is_empty()).then(|| group(rows));
    Table {
        head: group_of(head),
        bodies: vec![group(body)],
        foot: group_of(foot),
        ..Table::default()
    }
}

fn shown(table: Table) -> Block {
    decorated(Decoration::default(), table)
}

fn decorated(decoration: Decoration, table: Table) -> Block {
    Block {
        style: BlockStyle {
            decoration,
            ..BlockStyle::default()
        },
        inside: Inside::Table(table),
    }
}

fn pages_of(blocks: Vec<Block>) -> Vec<Page> {
    lay_out(&english(blocks), COLUMN, &DIMENSIONS, &FixedWidthMeasurer)
}

fn table_pages(table: Table) -> Vec<Page> {
    pages_of(vec![shown(table)])
}

fn pages_after_lines(count: usize, table: Table) -> Vec<Page> {
    let mut blocks = lines_named("x", count);
    blocks.push(shown(table));
    pages_of(blocks)
}

fn words_in<'a>(lines: impl IntoIterator<Item = &'a Line>) -> Vec<(&'a str, f32)> {
    lines
        .into_iter()
        .flat_map(|line| {
            line.words
                .iter()
                .map(|word| (word.text.as_str(), line.top.0))
        })
        .collect()
}

fn text_on(page: &Page) -> Vec<(&str, f32)> {
    words_in(&page.lines)
}

fn repeats_on(page: &Page) -> Vec<(&str, f32)> {
    words_in(&page.repeated_lines)
}

fn solid(width: f32) -> Decoration {
    Decoration {
        border: Sides::all(Border {
            width: Size::Pixels(Pixels(width)),
            style: BorderStyle::Solid,
        }),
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

fn with_cells(decoration: Decoration, rows: Vec<TableRow>) -> Vec<TableRow> {
    rows.into_iter()
        .map(|row| TableRow {
            cells: row
                .cells
                .into_iter()
                .map(|cell| TableCell { decoration, ..cell })
                .collect(),
            ..row
        })
        .collect()
}

fn borders_on(page: &Page) -> Vec<String> {
    page.borders
        .iter()
        .map(|border| {
            format!(
                "{:?} {}-{} by {}-{}",
                border.side,
                border.left.0,
                (border.left + border.width).0,
                border.top.0,
                (border.top + border.height).0
            )
        })
        .collect()
}

fn grounds_on(page: &Page) -> Vec<(f32, f32)> {
    page.grounds
        .iter()
        .map(|ground| (ground.top.0, (ground.top + ground.height).0))
        .collect()
}

#[test]
fn head_stands_again_at_each_page_top_and_foot_at_each_bottom() {
    let pages = pages_of(vec![
        shown(table_with(
            vec![row_of("Head")],
            rows_named("r", 14),
            vec![row_of("Foot")],
        )),
        plain("After"),
    ]);
    assert_eq!(pages.len(), 3);
    assert_eq!(
        text_on(&pages[0]),
        [
            ("Head", 20.0),
            ("r1", 40.0),
            ("r2", 60.0),
            ("r3", 80.0),
            ("r4", 100.0),
            ("r5", 120.0),
            ("r6", 140.0),
        ]
    );
    assert_eq!(repeats_on(&pages[0]), [("Foot", 160.0)]);
    assert_eq!(text_on(&pages[1])[0], ("r7", 40.0));
    assert_eq!(repeats_on(&pages[1]), [("Head", 20.0), ("Foot", 160.0)]);
    assert_eq!(
        text_on(&pages[2]),
        [
            ("r13", 40.0),
            ("r14", 60.0),
            ("Foot", 80.0),
            ("After", 100.0)
        ]
    );
    assert_eq!(repeats_on(&pages[2]), [("Head", 20.0)]);
}

#[test]
fn table_that_ends_on_its_first_page_repeats_nothing() {
    let table = || {
        table_with(
            vec![row_of("Head")],
            rows_named("r", 6),
            vec![row_of("Foot")],
        )
    };
    let pages = table_pages(table());
    assert_eq!(pages.len(), 1);
    assert_eq!(repeats_on(&pages[0]), []);
    let pages = pages_after_lines(LINES_ON_PAGE, table());
    assert_eq!(pages.len(), 2);
    assert_eq!(text_on(&pages[1])[0], ("Head", 20.0));
    assert_eq!(repeats_on(&pages[1]), []);
}

#[test]
fn table_without_head_and_foot_repeats_nothing() {
    let pages = table_pages(table_with(Vec::new(), rows_named("r", 20), Vec::new()));
    assert_eq!(pages.len(), 3);
    assert!(pages.iter().all(|page| page.repeated_lines.is_empty()));
}

#[test]
fn head_and_foot_as_high_as_page_quarter_show_once() {
    let with_height = |height: f32, name: &str| {
        let style = BlockStyle {
            height: px(height),
            ..BlockStyle::default()
        };
        row(vec![cell(vec![lines_with(
            style,
            vec![Inline::Text(span(name))],
        )])])
    };
    let pages_with_heights = |head: f32, foot: f32| {
        table_pages(table_with(
            vec![with_height(head, "Head")],
            rows_named("r", 14),
            vec![with_height(foot, "Foot")],
        ))
    };
    let names_repeated = |pages: &[Page]| -> Vec<Vec<String>> {
        pages
            .iter()
            .map(|page| {
                let words = repeats_on(page).into_iter();
                words.map(|(word, _)| word.to_string()).collect()
            })
            .collect()
    };
    assert_eq!(
        names_repeated(&pages_with_heights(PAGE_QUARTER, 20.0)),
        [vec!["Foot"], vec!["Foot"], vec![]]
    );
    assert_eq!(
        names_repeated(&pages_with_heights(20.0, PAGE_QUARTER)),
        [vec![], vec!["Head"], vec!["Head"]]
    );
    assert_eq!(
        names_repeated(&pages_with_heights(PAGE_QUARTER - 1.0, PAGE_QUARTER - 1.0)),
        [
            vec!["Foot"],
            vec!["Head", "Foot"],
            vec!["Head", "Foot"],
            vec!["Head"]
        ]
    );
}

#[test]
fn table_with_only_head_shows_ordinary_rows() {
    let table = Table {
        head: Some(group(rows_named("h", 12))),
        ..Table::default()
    };
    let pages = table_pages(table);
    assert_eq!(pages.len(), 2);
    assert_eq!(text_on(&pages[1])[0], ("h9", 20.0));
    assert!(pages.iter().all(|page| page.repeated_lines.is_empty()));
}

#[test]
fn head_goes_to_next_page_with_first_row_that_has_no_room_under_it() {
    let table = |first_row: TableRow| {
        let mut rows = vec![first_row];
        rows.extend(rows_named("r", 2));
        table_with(vec![row_of("Head")], rows, Vec::new())
    };
    let pages = pages_after_lines(LINES_ON_PAGE - 1, table(row_of("first")));
    assert_eq!(text_on(&pages[0]).len(), LINES_ON_PAGE - 1);
    assert_eq!(
        text_on(&pages[1]),
        [("Head", 20.0), ("first", 40.0), ("r1", 60.0), ("r2", 80.0)]
    );
    assert!(pages.iter().all(|page| page.repeated_lines.is_empty()));

    let row_with_picture = row(vec![cell(vec![picture(60, 50)])]);
    let pages = pages_after_lines(LINES_ON_PAGE - 3, table(row_with_picture));
    assert_eq!(text_on(&pages[0]).len(), LINES_ON_PAGE - 3);
    assert_eq!(text_on(&pages[1])[0], ("Head", 20.0));
    assert_eq!(
        pages[1].pictures().next().unwrap().top,
        PAGE_TOP + Pixels(20.0)
    );

    let long_row = row(vec![cell(lines_named("a", 3))]);
    let pages = pages_after_lines(LINES_ON_PAGE - 2, table(long_row));
    assert_eq!(
        text_on(&pages[0])[LINES_ON_PAGE - 2..],
        [("Head", 140.0), ("a1", 160.0)]
    );
    assert_eq!(repeats_on(&pages[1]), [("Head", 20.0)]);
    assert_eq!(text_on(&pages[1])[..2], [("a2", 40.0), ("a3", 60.0)]);
}

#[test]
fn two_row_head_stays_whole_and_ignores_page_break_inside_it() {
    let half_as_high = |name: &str| {
        let size = Size::TextSizes(TextSizes(0.5));
        let style = BlockStyle {
            font: Font {
                size,
                ..Font::default()
            },
            ..BlockStyle::default()
        };
        lines_with(
            style,
            vec![Inline::Text(Span {
                font: style.font,
                ..span(name)
            })],
        )
    };
    let head = vec![
        row(vec![cell(vec![half_as_high("h1"), page_break()])]),
        row(vec![cell(vec![half_as_high("h2")])]),
    ];
    let pages = pages_after_lines(
        LINES_ON_PAGE - 1,
        table_with(head, rows_named("r", 9), Vec::new()),
    );
    assert_eq!(text_on(&pages[0]).len(), LINES_ON_PAGE - 1);
    assert_eq!(
        text_on(&pages[1])[..3],
        [("h1", 20.0), ("h2", 30.0), ("r1", 40.0)]
    );
    assert_eq!(repeats_on(&pages[2]), [("h1", 20.0), ("h2", 30.0)]);
    assert_eq!(text_on(&pages[2]), [("r8", 40.0), ("r9", 60.0)]);
}

#[test]
fn cut_row_goes_on_between_head_and_foot() {
    let pages = table_pages(table_with(
        vec![row_of("Head")],
        vec![
            row_of("r1"),
            row(vec![cell(lines_named("a", 9)), cell(vec![plain("beside")])]),
        ],
        vec![row_of("Foot")],
    ));
    assert_eq!(
        text_on(&pages[0]),
        [
            ("Head", 20.0),
            ("r1", 40.0),
            ("a1", 60.0),
            ("a2", 80.0),
            ("a3", 100.0),
            ("a4", 120.0),
            ("a5", 140.0),
            ("beside", 60.0),
        ]
    );
    assert_eq!(repeats_on(&pages[0]), [("Foot", 160.0)]);
    assert_eq!(
        text_on(&pages[1]),
        [
            ("a6", 40.0),
            ("a7", 60.0),
            ("a8", 80.0),
            ("a9", 100.0),
            ("Foot", 120.0)
        ]
    );
    assert_eq!(repeats_on(&pages[1]), [("Head", 20.0)]);
}

#[test]
fn foot_stands_right_under_last_row_on_page() {
    let two_lines = |name: &str| row(vec![cell(lines_named(name, 2))]);
    let picture_row = row(vec![cell(vec![picture(60, 70)])]);
    let pages = table_pages(table_with(
        Vec::new(),
        vec![two_lines("a"), two_lines("b"), picture_row],
        vec![row_of("Foot")],
    ));
    assert_eq!(text_on(&pages[0]).last(), Some(&("b2", 80.0)));
    assert_eq!(repeats_on(&pages[0]), [("Foot", 100.0)]);
    assert_eq!(pages[1].pictures().next().unwrap().top, PAGE_TOP);
    assert_eq!(text_on(&pages[1]), [("Foot", 90.0)]);
}

#[test]
fn page_that_only_page_break_starts_has_no_repeat() {
    let ends_with_break = row(vec![cell(vec![plain("last"), page_break()])]);
    let mut rows = rows_named("r", 2);
    rows.push(ends_with_break);
    let pages = pages_of(vec![
        shown(table_with(vec![row_of("Head")], rows, Vec::new())),
        plain("After"),
    ]);
    assert_eq!(pages.len(), 2);
    assert_eq!(text_on(&pages[1]), [("After", 20.0)]);
    assert_eq!(repeats_on(&pages[1]), []);
}

#[test]
fn list_marker_beside_head_stands_once() {
    let table = table_with(vec![row_of("Head")], rows_named("r", 9), Vec::new());
    let pages = pages_of(vec![list(
        |_| Marker::Text(span("7. ")),
        vec![vec![shown(table)]],
    )]);
    let has_marker = |lines: &[Line]| {
        words_in(lines)
            .iter()
            .any(|(word, _)| word.starts_with("7."))
    };
    assert!(has_marker(&pages[0].lines));
    assert_eq!(repeats_on(&pages[1]), [("Head", 20.0)]);
    assert!(!has_marker(&pages[1].lines));
}

#[test]
fn repeated_head_keeps_its_borders_space_and_ground() {
    let padded = |rows: Vec<TableRow>| -> Vec<TableRow> {
        rows.into_iter()
            .map(|row| TableRow {
                cells: row
                    .cells
                    .into_iter()
                    .map(|cell| TableCell {
                        padding: Sides::all(px(2.0)),
                        ..cell
                    })
                    .collect(),
                ..row
            })
            .collect()
    };
    let borders_and_ground = Decoration {
        has_ground: true,
        painted_pictures: None,
        ..solid(1.0)
    };
    let table = Table {
        border_model: separated_by(3.0),
        ..table_with(
            padded(with_cells(borders_and_ground, vec![row_of("Head")])),
            padded(rows_named("r", 6)),
            Vec::new(),
        )
    };
    let pages = pages_of(vec![decorated(solid(1.0), table)]);
    assert_eq!(text_on(&pages[0])[0], ("Head", 27.0));
    assert_eq!(grounds_on(&pages[0]), [(24.0, 50.0)]);
    assert_eq!(
        borders_on(&pages[0]),
        [
            "Top 125-159 by 20-21",
            "Left 125-126 by 20-180",
            "Right 158-159 by 20-180",
            "Top 129-155 by 24-25",
            "Bottom 129-155 by 49-50",
            "Left 129-130 by 24-50",
            "Right 154-155 by 24-50",
        ]
    );
    assert_eq!(repeats_on(&pages[1]), [("Head", 23.0)]);
    assert_eq!(text_on(&pages[1]), [("r5", 51.0), ("r6", 78.0)]);
    assert_eq!(grounds_on(&pages[1]), [(20.0, 46.0)]);
    assert_eq!(
        borders_on(&pages[1]),
        [
            "Bottom 125-159 by 103-104",
            "Left 125-126 by 20-104",
            "Right 158-159 by 20-104",
            "Top 129-155 by 20-21",
            "Bottom 129-155 by 45-46",
            "Left 129-130 by 20-46",
            "Right 154-155 by 20-46",
        ]
    );
}

#[test]
fn wider_collapsed_border_shows_between_repeat_and_row() {
    let table = Table {
        border_model: BorderModel::Collapsing,
        ..table_with(
            with_cells(solid(4.0), vec![row_of("Head")]),
            with_cells(solid(2.0), rows_named("r", 9)),
            with_cells(solid(4.0), vec![row_of("Foot")]),
        )
    };
    let pages = table_pages(table);
    assert_eq!(
        text_on(&pages[0]),
        [
            ("Head", 24.0),
            ("r1", 48.0),
            ("r2", 70.0),
            ("r3", 92.0),
            ("r4", 114.0)
        ]
    );
    assert_eq!(repeats_on(&pages[0]), [("Foot", 138.0)]);
    assert_eq!(
        borders_on(&pages[0]),
        [
            "Top 125-153 by 20-24",
            "Top 129-149 by 44-48",
            "Top 128-150 by 68-70",
            "Top 128-150 by 90-92",
            "Top 128-150 by 112-114",
            "Top 129-149 by 134-138",
            "Bottom 125-153 by 158-162",
            "Left 125-129 by 20-48",
            "Left 126-128 by 48-134",
            "Left 125-129 by 134-162",
            "Right 149-153 by 20-48",
            "Right 150-152 by 48-134",
            "Right 149-153 by 134-162",
        ]
    );
    assert_eq!(repeats_on(&pages[1]), [("Head", 24.0), ("Foot", 138.0)]);
    assert_eq!(borders_on(&pages[1]), borders_on(&pages[0]));
    assert_eq!(
        text_on(&pages[1]),
        [("r5", 48.0), ("r6", 70.0), ("r7", 92.0), ("r8", 114.0)]
    );
    assert_eq!(repeats_on(&pages[2]), [("Head", 24.0)]);
    assert_eq!(text_on(&pages[2]), [("r9", 48.0), ("Foot", 72.0)]);
}

#[test]
fn table_inside_cell_repeats_its_head_under_outer_one() {
    let inner = table_with(vec![row_of("Inner")], rows_named("i", 9), Vec::new());
    let table = table_with(
        vec![row_of("Outer")],
        vec![
            row_of("r1"),
            row(vec![cell(vec![shown(inner)])]),
            row_of("r3"),
        ],
        Vec::new(),
    );
    let pages = table_pages(table);
    assert_eq!(
        text_on(&pages[0])[..4],
        [("Outer", 20.0), ("r1", 40.0), ("Inner", 60.0), ("i1", 80.0)]
    );
    assert_eq!(repeats_on(&pages[0]), []);
    assert_eq!(repeats_on(&pages[1]), [("Inner", 40.0), ("Outer", 20.0)]);
    assert_eq!(
        text_on(&pages[1]),
        [
            ("i6", 60.0),
            ("i7", 80.0),
            ("i8", 100.0),
            ("i9", 120.0),
            ("r3", 140.0)
        ]
    );
}

#[test]
fn cell_over_rows_goes_on_under_repeated_head() {
    let spanning = over_rows(3, cell(lines_named("a", 9)));
    let table = table_with(
        vec![row(vec![
            cell(vec![plain("Left")]),
            cell(vec![plain("Right")]),
        ])],
        vec![
            row(vec![spanning, cell(vec![plain("b1")])]),
            row(vec![cell(vec![plain("b2")])]),
            row(vec![cell(vec![plain("b3")])]),
            row(vec![cell(vec![plain("last")])]),
        ],
        Vec::new(),
    );
    let pages = table_pages(table);
    let top_of = |page: &Page, word: &str| {
        text_on(page)
            .iter()
            .find(|(shown, _)| *shown == word)
            .map(|(_, top)| *top)
    };
    assert_eq!(top_of(&pages[0], "a1"), Some(40.0));
    assert_eq!(top_of(&pages[0], "a7"), Some(160.0));
    assert_eq!(repeats_on(&pages[1]), [("Left", 20.0), ("Right", 20.0)]);
    assert_eq!(top_of(&pages[1], "a8"), Some(40.0));
    assert_eq!(top_of(&pages[1], "last"), Some(80.0));
}

#[test]
fn picture_is_no_higher_than_room_between_head_and_foot() {
    let pages = table_pages(table_with(
        vec![row_of("Head")],
        vec![row_of("r1"), row(vec![cell(vec![picture(60, 400)])])],
        vec![row_of("Foot")],
    ));
    let picture = pages[1].pictures().next().unwrap();
    assert_eq!(picture.top, PAGE_TOP + Pixels(20.0));
    assert_eq!(picture.height.0.round(), 120.0);
    assert_eq!(repeats_on(&pages[0]), [("Foot", 60.0)]);
    assert_eq!(repeats_on(&pages[1]), [("Head", 20.0)]);
    assert_eq!(text_on(&pages[1]), [("Foot", 160.0)]);
}

#[test]
fn picture_in_head_too_tall_to_repeat_leaves_room_for_foot() {
    let pages = table_pages(table_with(
        vec![row(vec![cell(vec![picture(60, 400)])])],
        rows_named("r", 3),
        vec![row_of("Foot")],
    ));
    let picture = pages[0].pictures().next().unwrap();
    assert_eq!(picture.top, PAGE_TOP);
    assert_eq!(picture.height.0.round(), PAGE_QUARTER * 3.0);
    assert_eq!(text_on(&pages[0]), [("r1", 140.0)]);
    assert_eq!(repeats_on(&pages[0]), [("Foot", 160.0)]);
    assert_eq!(repeats_on(&pages[1]), []);
    assert_eq!(
        text_on(&pages[1]),
        [("r2", 20.0), ("r3", 40.0), ("Foot", 60.0)]
    );
}

#[test]
fn table_height_beyond_its_rows_goes_to_its_bodies() {
    let with_height = |table: Table| Block {
        style: BlockStyle {
            height: px(120.0),
            ..BlockStyle::default()
        },
        inside: Inside::Table(table),
    };
    let head_and_foot =
        |body: Vec<TableRow>| table_with(vec![row_of("Head")], body, vec![row_of("Foot")]);
    let pages = pages_of(vec![with_height(head_and_foot(rows_named("r", 2)))]);
    assert_eq!(
        text_on(&pages[0]),
        [("Head", 20.0), ("r1", 40.0), ("r2", 80.0), ("Foot", 120.0)]
    );
    let without_bodies = Table {
        bodies: Vec::new(),
        ..head_and_foot(Vec::new())
    };
    let pages = pages_of(vec![with_height(without_bodies)]);
    assert_eq!(text_on(&pages[0]), [("Head", 20.0), ("Foot", 80.0)]);
}

#[test]
fn every_page_shows_table_whole_between_its_repeats_in_any_window() {
    let two_columns = |left: Vec<Block>, right: Vec<Block>| row(vec![cell(left), cell(right)]);
    let body = || {
        vec![
            two_columns(vec![plain("Rope")], vec![paragraph(SENTENCE)]),
            two_columns(vec![plain(SENTENCE)], vec![picture(40, 50)]),
            row(vec![
                over_rows(2, cell(vec![plain(SENTENCE)])),
                cell(vec![plain("Sail")]),
            ]),
            row(vec![cell(vec![plain(SENTENCE), plain("Quay")])]),
            two_columns(vec![plain("Pier"), page_break(), plain("Lamp")], Vec::new()),
            two_columns(lines_named("a", 12), vec![plain("Gull")]),
        ]
    };
    let border_models = [
        BorderModel::Collapsing,
        separated_by(0.0),
        separated_by(3.0),
    ];
    for border_model in border_models {
        for window_height in (160..800).step_by(7) {
            let dimensions = Dimensions {
                window_height: Pixels(window_height as f32),
                ..DIMENSIONS
            };
            let decorate = |rows: Vec<TableRow>| with_cells(solid(1.0), rows);
            let table = Table {
                border_model,
                ..table_with(
                    decorate(vec![row_of("Head")]),
                    decorate(body()),
                    decorate(vec![row_of("Foot")]),
                )
            };
            let blocks = vec![
                paragraph(SENTENCE),
                decorated(solid(2.0), table),
                plain("After"),
            ];
            let pages = lay_out(&english(blocks), COLUMN, &dimensions, &FixedWidthMeasurer);
            assert_pages_are_sound(&pages, &dimensions);
        }
    }
}

fn assert_pages_are_sound(pages: &[Page], dimensions: &Dimensions) {
    const ROUNDING_ERROR: Pixels = Pixels(0.02);
    let window_height = dimensions.window_height.0;
    let row_height = COLUMN.text_size * dimensions.line_spacing;
    let page_height = row_height * rows_on_page(COLUMN.text_size, dimensions) as f32;
    let page_with = |word: &str| {
        pages
            .iter()
            .position(|page| text_on(page).iter().any(|(shown, _)| *shown == word))
            .unwrap_or_else(|| panic!("no {word} in window {window_height} high"))
    };
    let (first_page, last_page) = (page_with("Head"), page_with("Foot"));
    for (index, page) in pages.iter().enumerate() {
        let in_window = format!("page {index} in window {window_height} high");
        let count_of = |lines: &[Line], word: &str| {
            words_in(lines)
                .iter()
                .filter(|(shown, _)| *shown == word)
                .count()
        };
        let is_head_repeated = first_page < index && index <= last_page;
        let is_foot_repeated = first_page <= index && index < last_page;
        assert_eq!(
            count_of(&page.repeated_lines, "Head"),
            usize::from(is_head_repeated),
            "Head on {in_window}"
        );
        assert_eq!(
            count_of(&page.repeated_lines, "Foot"),
            usize::from(is_foot_repeated),
            "Foot on {in_window}"
        );
        let edges_of = |line: &Line| {
            let bottom = line.top + line.height;
            let pictures = line
                .pictures
                .iter()
                .map(|picture| (picture.left, picture.left + picture.width));
            let words = line
                .words
                .iter()
                .map(|word| (word.left, word.left + word.width));
            let sides = pictures
                .chain(words)
                .reduce(|one, other| (one.0.min(other.0), one.1.max(other.1)));
            sides.map(|sides| (line.top, bottom, sides))
        };
        let shown: Vec<_> = page.drawn_lines().filter_map(edges_of).collect();
        for (index_on_page, (top, bottom, sides)) in shown.iter().enumerate() {
            let page_top = (dimensions.window_height - page_height) / 2.0;
            let is_on_page = page_top <= *top + ROUNDING_ERROR
                && *bottom <= page_top + page_height + ROUNDING_ERROR;
            assert!(
                is_on_page,
                "line from {top:?} to {bottom:?} leaves {in_window}"
            );
            for (other_top, other_bottom, other_sides) in &shown[index_on_page + 1..] {
                let is_beside = sides.1 <= other_sides.0 || other_sides.1 <= sides.0;
                let is_apart = *bottom <= *other_top + ROUNDING_ERROR
                    || *other_bottom <= *top + ROUNDING_ERROR;
                assert!(is_beside || is_apart, "lines overlap on {in_window}");
            }
        }
    }
}

#[test]
fn head_character_leads_to_page_where_book_has_it() {
    let pages = table_pages(table_with(
        vec![row_of("Head")],
        rows_named("r", 20),
        vec![row_of("Foot")],
    ));
    let last_page = pages.len() - 1;
    let start_of = |word_text: &str, page: &Page| {
        page.lines
            .iter()
            .find(|line| line.words.iter().any(|word| word.text == word_text))
            .map(|line| line.start)
            .unwrap()
    };
    let head = start_of("Head", &pages[0]);
    let foot = start_of("Foot", &pages[last_page]);
    assert_eq!(page_holding(&pages, head), 0);
    assert_eq!(page_holding(&pages, foot), last_page);
    for (index, page) in pages.iter().enumerate() {
        assert_eq!(page.holds(head), index == 0);
        assert_eq!(page.holds(foot), index == last_page);
        assert_eq!(page.start(), page.lines[0].start);
    }
}

#[test]
fn tables_nested_in_heads_and_feet_are_each_laid_out_once() {
    const DEPTH_WHERE_DOUBLED_WORK_NEVER_ENDS: usize = 60;
    let row_with = |blocks: Vec<Block>| vec![row(vec![cell(blocks)])];
    let empty_row = || row_with(Vec::new());
    let in_head = |block: Block| table_with(row_with(vec![block]), empty_row(), empty_row());
    let in_foot = |block: Block| table_with(empty_row(), empty_row(), row_with(vec![block]));
    for table_around in [&in_head as &dyn Fn(Block) -> Table, &in_foot] {
        let nested = (0..DEPTH_WHERE_DOUBLED_WORK_NEVER_ENDS)
            .fold(plain("Innermost"), |block, _| shown(table_around(block)));
        let pages = pages_of(vec![nested]);
        assert_eq!(text_on(&pages[0]), [("Innermost", 20.0)]);
    }
}
