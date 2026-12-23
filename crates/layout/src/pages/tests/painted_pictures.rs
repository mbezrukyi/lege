use content::{
    Block, BlockStyle, BorderModel, BoxArea, ColumnGroup, DecoratedRun, DecoratedRunIndex,
    Decoration, EmptyBlock, Inline, Inside, Length, LineHeight, Offset, PaintedPicture,
    PaintedPicturesIndex, PaintedPosition, PaintedSize, PictureFile, PictureHref, PictureSize,
    PictureStyle, Pixels, Repeat, Repeats, RowGroup, Sides, Size, Span, Table, TableCell, TableRow,
    TextDirection, VerticalAlign,
};

use super::decorated_blocks::GROUND;
use super::{
    COLUMN, COLUMN_LEFT, DIMENSIONS, cell_holding, empty_block, english, first_row_top, holding,
    lines_with, over_rows, plain, px, span, text,
};
use crate::FixedWidthMeasurer;
use crate::pages::{Fill, Page, lay_out};

const ONCE: Repeats = Repeats {
    horizontal: Repeat::Once,
    vertical: Repeat::Once,
};
const START: Offset = at(0.0);
const END: Offset = at(1.0);

const fn at(share_of_free_room: f32) -> Offset {
    Offset {
        share_of_free_room,
        distance: Length::ZERO,
    }
}

fn painted(name: &str, horizontal: Offset, vertical: Offset) -> PaintedPicture {
    PaintedPicture {
        file: PictureFile {
            href: PictureHref(name.to_string()),
            size: PictureSize {
                width: 20,
                height: 10,
            },
        },
        size: PaintedSize::Given {
            width: Length::Auto,
            height: Length::Auto,
        },
        position: PaintedPosition {
            horizontal,
            vertical,
        },
        repeat: ONCE,
        origin: BoxArea::Padding,
        clip: BoxArea::Border,
    }
}

fn painting(index: usize) -> Decoration {
    Decoration {
        painted_pictures: Some(PaintedPicturesIndex(index)),
        ..Decoration::default()
    }
}

fn styled(decoration: Decoration) -> BlockStyle {
    BlockStyle {
        decoration,
        ..BlockStyle::default()
    }
}

fn lay_out_with(
    pictures: Vec<PaintedPicture>,
    runs: Vec<DecoratedRun>,
    blocks: Vec<Block>,
) -> Vec<Page> {
    let chapter = content::Chapter {
        painted_pictures: pictures.into_iter().map(|picture| vec![picture]).collect(),
        decorated_runs: runs,
        ..english(blocks)
    };
    lay_out(&chapter, COLUMN, &DIMENSIONS, &FixedWidthMeasurer)
}

fn painted_on(page: &Page) -> Vec<String> {
    page.drawn_grounds()
        .flat_map(|(ground, _)| match ground.fill {
            Fill::Grey => vec!["grey".to_string()],
            Fill::Pictures(_) => ground
                .picture_copies()
                .map(|copies| {
                    let across = |left: Pixels| (left - COLUMN_LEFT).0;
                    let down = |top: Pixels| top.0 - first_row_top();
                    let shown = &copies.shown;
                    format!(
                        "{} {},{} in {}-{} by {}-{}",
                        copies.href.0,
                        across(copies.across.start),
                        down(copies.down.start),
                        across(shown.sides.start),
                        across(shown.sides.end),
                        down(shown.heights.start),
                        down(shown.heights.end),
                    )
                })
                .collect(),
        })
        .collect()
}

fn numbered_lines(count: usize) -> Vec<Block> {
    (0..count).map(|index| plain(&index.to_string())).collect()
}

fn one_table(table: Table) -> Block {
    Block {
        style: BlockStyle::default(),
        inside: Inside::Table(Table {
            border_model: BorderModel::Separated {
                space_between_columns: Size::Pixels(Pixels(10.0)),
                space_between_rows: Size::ZERO,
            },
            ..table
        }),
    }
}

fn row(decoration: Decoration, names: &[&str]) -> TableRow {
    TableRow {
        decoration,
        cells: names
            .iter()
            .map(|name| cell_holding(vec![plain(name)]))
            .collect(),
    }
}

fn run(outer: Option<DecoratedRunIndex>, decoration: Decoration) -> DecoratedRun {
    DecoratedRun {
        decoration,
        margin: Sides::all(Length::ZERO),
        padding: Sides::all(Length::ZERO),
        text_direction: TextDirection::LeftToRight,
        size: Size::TEXT_SIZE,
        is_italic: false,
        is_bold: false,
        is_monospace: false,
        outer,
    }
}

fn text_in(run: usize, text: &str) -> Inline {
    Inline::Text(Span {
        decorated_run: Some(DecoratedRunIndex(run)),
        ..span(text)
    })
}

#[test]
fn block_cut_by_page_end_paints_its_picture_once_on_whole_block() {
    let painted_block = |vertical: Offset| {
        let block = holding(styled(painting(0)), numbered_lines(10));
        lay_out_with(
            vec![painted("bell", START, vertical)],
            Vec::new(),
            vec![block],
        )
        .iter()
        .map(painted_on)
        .collect::<Vec<_>>()
    };
    assert_eq!(
        painted_block(END),
        [
            ["bell 0,190 in 0-150 by 0-160"],
            ["bell 0,30 in 0-150 by 0-40"]
        ]
    );
    assert_eq!(
        painted_block(START),
        [
            ["bell 0,0 in 0-150 by 0-160"],
            ["bell 0,-160 in 0-150 by 0-40"]
        ]
    );
}

#[test]
fn outer_block_paints_under_inner_one() {
    let inner = lines_with(styled(GROUND), vec![text("Tide")]);
    let deepest = holding(styled(painting(1)), vec![inner]);
    let outer_decoration = Decoration {
        has_ground: true,
        ..painting(0)
    };
    let outer = holding(styled(outer_decoration), vec![plain("Low"), deepest]);
    let pages = lay_out_with(
        vec![painted("sea", START, START), painted("boat", START, START)],
        Vec::new(),
        vec![outer],
    );
    assert_eq!(
        painted_on(&pages[0]),
        [
            "grey",
            "sea 0,0 in 0-150 by 0-40",
            "boat 0,20 in 0-150 by 20-40",
            "grey"
        ]
    );
}

#[test]
fn outer_block_paints_under_inner_one_after_page_end() {
    let inner = holding(styled(painting(1)), numbered_lines(6));
    let blocks = [numbered_lines(5), vec![inner]].concat();
    let pages = lay_out_with(
        vec![painted("sea", START, START), painted("boat", START, START)],
        Vec::new(),
        vec![holding(styled(painting(0)), blocks)],
    );
    let names = |page: &Page| -> Vec<String> {
        painted_on(page)
            .iter()
            .map(|copies| copies.split(' ').next().unwrap_or_default().to_string())
            .collect()
    };
    assert_eq!(names(&pages[0]), ["sea", "boat"]);
    assert_eq!(names(&pages[1]), ["sea", "boat"]);
}

#[test]
fn pictures_of_table_layers_are_placed_on_whole_layers_and_shown_in_cells() {
    let names = ["table", "columns", "column", "rows", "row", "cell"];
    let pictures = names.map(|name| painted(name, END, END)).to_vec();
    let mut first_row = row(painting(4), &["a", "b"]);
    first_row.cells[0].decoration = painting(5);
    let mut table = one_table(Table {
        column_groups: vec![ColumnGroup {
            decoration: painting(1),
            columns: vec![painting(2), Decoration::default()],
        }],
        bodies: vec![RowGroup {
            decoration: painting(3),
            rows: vec![first_row, row(Decoration::default(), &["c", "d"])],
        }],
        ..Table::default()
    });
    table.style.decoration = painting(0);
    let pages = lay_out_with(pictures, Vec::new(), vec![table]);
    assert_eq!(
        painted_on(&pages[0]),
        [
            "table 20,30 in 0-40 by 0-40",
            "columns 10,30 in 10-15 by 0-20",
            "column -5,30 in 10-15 by 0-20",
            "rows 10,30 in 10-15 by 0-20",
            "row 10,10 in 10-15 by 0-20",
            "cell -5,10 in 10-15 by 0-20",
            "columns 10,30 in 25-30 by 0-20",
            "rows 10,30 in 25-30 by 0-20",
            "row 10,10 in 25-30 by 0-20",
            "columns 10,30 in 10-15 by 20-40",
            "column -5,30 in 10-15 by 20-40",
            "rows 10,30 in 10-15 by 20-40",
            "columns 10,30 in 25-30 by 20-40",
            "rows 10,30 in 25-30 by 20-40",
        ]
    );
}

#[test]
fn table_paints_under_blocks_in_its_cells() {
    let block = lines_with(styled(GROUND), vec![text("Tide")]);
    let mut table = one_table(Table {
        bodies: vec![RowGroup {
            rows: vec![TableRow {
                cells: vec![cell_holding(vec![block])],
                ..TableRow::default()
            }],
            ..RowGroup::default()
        }],
        ..Table::default()
    });
    table.style.decoration = painting(0);
    let pages = lay_out_with(vec![painted("sea", START, START)], Vec::new(), vec![table]);
    assert_eq!(painted_on(&pages[0]), ["sea 0,0 in 0-40 by 0-20", "grey"]);
}

#[test]
fn repeated_head_paints_its_whole_picture_on_every_page() {
    let table = one_table(Table {
        head: Some(RowGroup {
            rows: vec![row(painting(0), &["Head"])],
            ..RowGroup::default()
        }),
        bodies: vec![RowGroup {
            rows: (0..10)
                .map(|index| row(Decoration::default(), &[&index.to_string()]))
                .collect(),
            ..RowGroup::default()
        }],
        ..Table::default()
    });
    let pages = lay_out_with(vec![painted("bell", START, END)], Vec::new(), vec![table]);
    assert_eq!(pages.len(), 2);
    for page in &pages {
        assert_eq!(painted_on(page), ["bell 10,10 in 10-30 by 0-20"]);
    }
}

#[test]
fn cell_over_rows_paints_on_its_whole_height_over_page_end() {
    let spanning = TableCell {
        decoration: painting(0),
        ..over_rows(10, cell_holding(vec![plain("a")]))
    };
    let rows = (0..10).map(|index| {
        let mut row = row(Decoration::default(), &["b"]);
        if index == 0 {
            row.cells.insert(0, spanning.clone());
        }
        row
    });
    let table = one_table(Table {
        bodies: vec![RowGroup {
            rows: rows.collect(),
            ..RowGroup::default()
        }],
        ..Table::default()
    });
    let pages = lay_out_with(vec![painted("bell", START, END)], Vec::new(), vec![table]);
    let shown: Vec<Vec<String>> = pages.iter().map(painted_on).collect();
    assert_eq!(
        shown,
        [
            ["bell 10,190 in 10-15 by 0-160"],
            ["bell 10,30 in 10-15 by 0-40"]
        ]
    );
}

#[test]
fn run_paints_on_its_parts_as_if_they_stood_side_by_side() {
    let words = "low tide the harbour empties at once";
    let shown = |text_direction: TextDirection| {
        let painted_run = DecoratedRun {
            text_direction,
            ..run(None, painting(0))
        };
        let block = lines_with(BlockStyle::default(), vec![text_in(0, words)]);
        let pages = lay_out_with(
            vec![painted("wave", START, START)],
            vec![painted_run],
            vec![block],
        );
        painted_on(&pages[0])
    };
    assert_eq!(
        shown(TextDirection::LeftToRight),
        ["wave 0,5 in 0-140 by 5-15", "wave -140,25 in 0-35 by 25-35"]
    );
    assert_eq!(
        shown(TextDirection::RightToLeft),
        ["wave -35,5 in 0-140 by 5-15", "wave 0,25 in 0-35 by 25-35"]
    );
}

#[test]
fn outer_run_paints_under_inner_one() {
    let runs = vec![
        run(None, painting(0)),
        run(Some(DecoratedRunIndex(0)), GROUND),
    ];
    let line = vec![text_in(0, "low "), text_in(1, "tide"), text_in(0, " now")];
    let block = lines_with(BlockStyle::default(), line);
    let pages = lay_out_with(vec![painted("wave", START, START)], runs, vec![block]);
    let painted = painted_on(&pages[0]);
    assert!(painted[0].starts_with("wave") && painted[1] == "grey");
    assert_eq!(painted.len(), 2);
}

fn empty_in_line(style: PictureStyle, spaces: Option<&str>) -> Vec<String> {
    let block = EmptyBlock {
        style: PictureStyle {
            decoration: painting(0),
            ..style
        },
        spaces: spaces.map(span),
        decorated_run: None,
    };
    let line = vec![text("At"), Inline::EmptyBlock(Box::new(block)), text("sea")];
    let picture = PaintedPicture {
        size: PaintedSize::Contain,
        ..painted("sign", START, START)
    };
    let pages = lay_out_with(
        vec![picture],
        Vec::new(),
        vec![lines_with(BlockStyle::default(), line)],
    );
    let line = &pages[0].lines[0];
    let words = line
        .words
        .iter()
        .map(|word| format!("{} {}", word.text, (word.left - COLUMN_LEFT).0));
    let height = format!("line {}", line.height.0);
    [painted_on(&pages[0]), words.collect(), vec![height]].concat()
}

#[test]
fn empty_block_in_line_takes_given_size_and_stands_on_baseline() {
    let style = PictureStyle {
        width: px(30.0),
        height: px(12.0),
        ..PictureStyle::default()
    };
    assert_eq!(
        empty_in_line(style, None),
        ["sign 10,1 in 10-40 by 1-13", "At 0", "sea 40", "line 20"]
    );
}

#[test]
fn empty_block_with_space_is_as_high_as_its_line() {
    let style = PictureStyle {
        width: px(8.0),
        line_height: LineHeight::Normal,
        ..PictureStyle::default()
    };
    assert_eq!(
        empty_in_line(style, Some("\u{a0}")),
        ["sign 10,0 in 10-18 by 0-20", "At 0", "sea 18", "line 20"]
    );
}

#[test]
fn empty_block_keeps_its_margins_and_vertical_place() {
    let style = PictureStyle {
        width: px(20.0),
        height: px(10.0),
        margin: Sides {
            left: px(5.0),
            right: px(3.0),
            ..Sides::all(Length::ZERO)
        },
        vertical_align: VerticalAlign::Top,
        ..PictureStyle::default()
    };
    assert_eq!(
        empty_in_line(style, None),
        ["sign 15,0 in 15-35 by 0-10", "At 0", "sea 38", "line 20"]
    );
}

#[test]
fn chapter_with_painted_picture_alone_has_page() {
    let block = Block {
        style: BlockStyle {
            decoration: painting(0),
            ..empty_block(px(40.0)).style
        },
        ..empty_block(px(40.0))
    };
    let pages = lay_out_with(vec![painted("bell", START, START)], Vec::new(), vec![block]);
    assert_eq!(pages.len(), 1);
    assert_eq!(painted_on(&pages[0]), ["bell 0,0 in 0-150 by 0-40"]);
}
