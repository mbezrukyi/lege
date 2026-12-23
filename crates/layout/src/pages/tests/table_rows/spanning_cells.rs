use content::{
    Block, BlockStyle, Border, BorderModel, BorderStyle, CellVerticalAlign, Decoration, Inside,
    Length, Picture, PictureFile, PictureHref, PictureSize, RowGroup, RowSpan, Sides, Size, Table,
    TableCell, TableRow,
};

use super::super::{
    COLUMN, DIMENSIONS, empty_block, english, horizontal_rule, over_columns, over_rows, page_break,
    picture, picture_of, plain, px,
};
use super::{
    FIRST_LINE_TOP, assert_each_character_leads_to_page_that_shows_it, cell, large, line_of,
    numbered_lines, page_and_top, pages_after_lines, pages_and_tops, pages_of,
    picture_page_and_top, silent_cell,
};
use crate::cell_areas::{CellArea, CellAreas};
use crate::pages::{Dimensions, Drawing, Page, Side, lay_out};
use crate::{FixedWidthMeasurer, Pixels};

fn group(rows: Vec<Vec<TableCell>>) -> RowGroup {
    RowGroup {
        rows: rows
            .into_iter()
            .map(|cells| TableRow {
                cells,
                ..TableRow::default()
            })
            .collect(),
        ..RowGroup::default()
    }
}

fn shown(table: Table) -> Block {
    Block {
        style: BlockStyle::default(),
        inside: Inside::Table(table),
    }
}

fn table_with(bodies: Vec<RowGroup>) -> Block {
    shown(Table {
        bodies,
        ..Table::default()
    })
}

fn rows(rows: Vec<Vec<TableCell>>) -> Block {
    table_with(vec![group(rows)])
}

fn top(blocks: Vec<Block>) -> TableCell {
    cell(CellVerticalAlign::Top, blocks)
}

fn word(text: &str) -> TableCell {
    top(vec![plain(text)])
}

fn left_of(pages: &[Page], word_text: &str) -> f32 {
    let line = line_of(pages, word_text).1;
    line.words[0].left.0
}

#[test]
fn titles_stand_over_cells_in_their_table_columns() {
    let pages = pages_of(vec![rows(vec![
        vec![
            over_rows(2, word("Goal")),
            over_columns(2, word("Change")),
            word("Last"),
        ],
        vec![word("up"), word("down"), word("same")],
        vec![word("Heat"), word("aaaaa"), word("bbbbbb"), word("cccc")],
    ])]);
    let lefts = |texts: [&str; 4]| texts.map(|text| left_of(&pages, text));
    assert_eq!(
        lefts(["Goal", "up", "down", "same"]),
        [125.0, 145.0, 170.0, 200.0]
    );
    assert_eq!(
        lefts(["Heat", "aaaaa", "bbbbbb", "cccc"]),
        [125.0, 145.0, 170.0, 200.0]
    );
    assert_eq!(left_of(&pages, "Change"), 145.0);
    assert_eq!(left_of(&pages, "Last"), 200.0);
    assert_eq!(
        pages_and_tops(&pages, ["Goal", "Change", "up", "Heat"]),
        [(0, 0.0), (0, 0.0), (0, 20.0), (0, 40.0)]
    );
}

#[test]
fn what_cell_needs_more_than_its_rows_goes_to_them_in_proportion_to_their_heights() {
    let pages = pages_of(vec![rows(vec![
        vec![over_rows(2, top(numbered_lines('a', 6))), word("b1")],
        vec![top(numbered_lines('c', 2))],
        vec![word("d1"), word("d2")],
    ])]);
    assert_eq!(
        pages_and_tops(&pages, ["a1", "a6", "b1", "c1", "c2", "d1"]),
        [
            (0, 0.0),
            (0, 100.0),
            (0, 0.0),
            (0, 40.0),
            (0, 60.0),
            (0, 120.0)
        ]
    );
}

#[test]
fn cell_over_fewer_rows_makes_them_taller_first() {
    let pages = pages_of(vec![
        rows(vec![
            vec![
                over_rows(3, top(numbered_lines('a', 6))),
                over_rows(2, top(numbered_lines('b', 5))),
                word("c1"),
            ],
            vec![word("c2")],
            vec![word("d1"), word("d2")],
        ]),
        plain("After"),
    ]);
    assert_eq!(
        pages_and_tops(&pages, ["c1", "c2", "d1", "After"]),
        [(0, 0.0), (0, 50.0), (0, 100.0), (0, 120.0)]
    );
}

#[test]
fn rows_that_hold_cell_over_them_keep_their_heights() {
    let pages = pages_of(vec![rows(vec![
        vec![over_rows(2, top(numbered_lines('a', 2))), word("b1")],
        vec![top(numbered_lines('c', 2))],
        vec![word("d1"), word("d2")],
    ])]);
    assert_eq!(
        pages_and_tops(&pages, ["a2", "b1", "c1", "d1"]),
        [(0, 20.0), (0, 0.0), (0, 20.0), (0, 60.0)]
    );
}

#[test]
fn space_between_rows_is_room_for_cell_over_them() {
    let table = Table {
        border_model: BorderModel::Separated {
            space_between_columns: Size::ZERO,
            space_between_rows: Size::Pixels(Pixels(10.0)),
        },
        bodies: vec![group(vec![
            vec![over_rows(2, top(numbered_lines('a', 3))), word("b1")],
            vec![word("c1")],
            vec![word("d1"), word("d2")],
        ])],
        ..Table::default()
    };
    let pages = pages_of(vec![shown(table)]);
    assert_eq!(
        pages_and_tops(&pages, ["a1", "a3", "b1", "c1", "d1"]),
        [(0, 10.0), (0, 50.0), (0, 10.0), (0, 45.0), (0, 80.0)]
    );
}

#[test]
fn cell_over_empty_rows_makes_last_one_tall() {
    let pages = pages_of(vec![rows(vec![
        vec![over_rows(3, word("a1")), over_rows(2, word("b1"))],
        vec![],
        vec![word("c1")],
        vec![word("d1")],
    ])]);
    assert_eq!(
        pages_and_tops(&pages, ["a1", "b1", "c1", "d1"]),
        [(0, 0.0), (0, 0.0), (0, 20.0), (0, 40.0)]
    );
}

#[test]
fn cell_stands_where_book_asks_in_all_rows_it_spans() {
    let pages = pages_of(vec![rows(vec![
        vec![
            over_rows(3, cell(CellVerticalAlign::Top, vec![plain("top")])),
            over_rows(3, cell(CellVerticalAlign::Middle, vec![plain("mid")])),
            over_rows(3, cell(CellVerticalAlign::Bottom, vec![plain("low")])),
            over_rows(3, cell(CellVerticalAlign::Baseline, vec![plain("base")])),
            over_rows(3, silent_cell(vec![plain("any")])),
            cell(CellVerticalAlign::Baseline, vec![large("Big")]),
        ],
        vec![word("b1")],
        vec![word("c1")],
    ])]);
    assert_eq!(
        pages_and_tops(
            &pages,
            ["top", "mid", "low", "base", "any", "Big", "b1", "c1"]
        ),
        [
            (0, 0.0),
            (0, 30.0),
            (0, 60.0),
            (0, 13.0),
            (0, 30.0),
            (0, 0.0),
            (0, 40.0),
            (0, 60.0)
        ]
    );
    assert_eq!(
        line_of(&pages, "base").1.baseline,
        line_of(&pages, "Big").1.baseline
    );
}

#[test]
fn everything_in_cell_moves_down_with_it() {
    let solid = Border {
        width: Size::Pixels(Pixels(1.0)),
        style: BorderStyle::Solid,
    };
    let framed = Block {
        style: BlockStyle {
            decoration: Decoration {
                border: Sides::all(solid),
                has_ground: true,
                painted_pictures: None,
            },
            ..BlockStyle::default()
        },
        ..rows(vec![vec![word("Sail")]])
    };
    let pages = pages_of(vec![rows(vec![
        vec![
            over_rows(2, silent_cell(vec![horizontal_rule(), framed])),
            top(numbered_lines('b', 4)),
        ],
        vec![top(numbered_lines('c', 2))],
    ])]);
    let cell_top = FIRST_LINE_TOP + Pixels((120.0 - 34.0) / 2.0);
    let frame_top = cell_top + Pixels(12.0);
    let page = &pages[0];
    let top_borders: Vec<Pixels> = page
        .borders
        .iter()
        .filter(|border| border.side == Side::Top)
        .map(|border| border.top)
        .collect();
    assert_eq!(top_borders, [cell_top + Pixels(5.0), frame_top]);
    assert_eq!(page.grounds[0].top, frame_top);
    assert_eq!(line_of(&pages, "Sail").1.top, frame_top + Pixels(1.0));
}

#[test]
fn space_above_table_at_page_top_gives_way_to_picture_in_its_first_row() {
    let table = rows(vec![
        vec![over_rows(2, top(vec![picture(60, 140)])), word("b1")],
        vec![word("c1")],
    ]);
    let pages = pages_of(vec![empty_block(px(50.0)), table]);
    assert_eq!(picture_page_and_top(&pages), (0, 20.0));
    assert_eq!(pages_and_tops(&pages, ["b1", "c1"]), [(0, 20.0), (0, 90.0)]);
}

#[test]
fn page_ends_between_two_lines_in_cell_and_its_words_start_at_top() {
    for vertical_align in [
        CellVerticalAlign::Top,
        CellVerticalAlign::Middle,
        CellVerticalAlign::Bottom,
    ] {
        let pages = pages_after_lines(
            5,
            vec![
                rows(vec![
                    vec![
                        over_rows(4, cell(vertical_align, numbered_lines('a', 6))),
                        word("b1"),
                    ],
                    vec![word("c1")],
                    vec![word("d1")],
                    vec![word("e1")],
                ]),
                plain("After"),
            ],
        );
        assert_eq!(
            pages_and_tops(&pages, ["a1", "a3", "a4", "a6"]),
            [(0, 100.0), (0, 140.0), (1, 0.0), (1, 40.0)]
        );
        assert_eq!(
            pages_and_tops(&pages, ["b1", "c1", "d1", "e1", "After"]),
            [(0, 100.0), (0, 130.0), (1, 0.0), (1, 30.0), (1, 60.0)]
        );
    }
}

#[test]
fn last_row_reaches_as_far_as_cell_over_it_on_next_page() {
    let pages = pages_after_lines(
        6,
        vec![
            rows(vec![
                vec![
                    over_rows(4, top(vec![plain("a1"), large("Big"), large("Bigger")])),
                    word("b1"),
                ],
                vec![word("c1")],
                vec![word("d1")],
                vec![silent_cell(vec![plain("e1")])],
            ]),
            plain("After"),
        ],
    );
    assert_eq!(
        pages_and_tops(&pages, ["a1", "Big", "Bigger"]),
        [(0, 120.0), (1, 0.0), (1, 40.0)]
    );
    assert_eq!(
        pages_and_tops(&pages, ["b1", "c1", "d1", "e1", "After"]),
        [(0, 120.0), (1, 0.0), (1, 25.0), (1, 55.0), (1, 80.0)]
    );
}

#[test]
fn words_in_last_row_start_at_its_top_when_cell_over_it_goes_on() {
    let pages = pages_after_lines(
        3,
        vec![
            rows(vec![
                vec![
                    over_rows(2, top(numbered_lines('a', 6))),
                    silent_cell(vec![plain("b1")]),
                ],
                vec![silent_cell(vec![plain("c1")])],
            ]),
            plain("After"),
        ],
    );
    assert_eq!(
        pages_and_tops(&pages, ["a5", "a6", "b1", "c1", "After"]),
        [(0, 140.0), (1, 0.0), (0, 80.0), (0, 120.0), (1, 20.0)]
    );
}

#[test]
fn row_whose_words_fit_ends_with_page_though_it_is_taller() {
    let pages = pages_after_lines(
        4,
        vec![
            empty_block(px(10.0)),
            rows(vec![
                vec![
                    over_rows(3, top(numbered_lines('a', 6))),
                    silent_cell(vec![plain("b1")]),
                ],
                vec![cell(CellVerticalAlign::Bottom, vec![plain("c1")])],
                vec![cell(CellVerticalAlign::Bottom, vec![plain("d1")])],
            ]),
        ],
    );
    assert_eq!(
        pages_and_tops(&pages, ["a3", "a4", "b1", "c1", "d1"]),
        [(0, 130.0), (1, 0.0), (0, 100.0), (0, 140.0), (1, 40.0)]
    );
}

#[test]
fn last_row_ends_with_page_that_takes_space_in_cell_over_it() {
    let padded = TableCell {
        padding: Sides {
            bottom: px(30.0),
            ..Sides::all(Length::ZERO)
        },
        ..word("a1")
    };
    let pages = pages_after_lines(
        6,
        vec![rows(vec![
            vec![over_rows(2, padded)],
            vec![cell(CellVerticalAlign::Bottom, vec![plain("b1")])],
        ])],
    );
    assert_eq!(
        pages_and_tops(&pages, ["a1", "b1"]),
        [(0, 120.0), (0, 140.0)]
    );
}

#[test]
fn row_whose_words_go_on_keeps_what_cell_over_it_needs_more_below_them() {
    let pages = pages_after_lines(
        5,
        vec![
            rows(vec![
                vec![
                    over_rows(2, top(numbered_lines('a', 12))),
                    top(numbered_lines('b', 5)),
                ],
                vec![word("c1")],
            ]),
            plain("After"),
        ],
    );
    assert_eq!(
        pages_and_tops(&pages, ["a3", "a4", "a11", "a12"]),
        [(0, 140.0), (1, 0.0), (1, 140.0), (2, 0.0)]
    );
    assert_eq!(
        pages_and_tops(&pages, ["b3", "b4", "b5", "c1", "After"]),
        [(0, 140.0), (1, 0.0), (1, 20.0), (1, 140.0), (2, 20.0)]
    );
}

#[test]
fn cut_row_height_counts_what_its_page_leaves_empty() {
    let pages = pages_after_lines(
        5,
        vec![
            empty_block(px(10.0)),
            rows(vec![
                vec![
                    over_rows(2, top(numbered_lines('a', 14))),
                    top(numbered_lines('b', 5)),
                ],
                vec![top(numbered_lines('c', 5))],
            ]),
            plain("After"),
        ],
    );
    assert_eq!(
        pages_and_tops(&pages, ["b2", "b3", "b5", "c1", "c4", "After"]),
        [
            (0, 130.0),
            (1, 0.0),
            (1, 40.0),
            (1, 90.0),
            (2, 0.0),
            (2, 80.0)
        ]
    );
}

#[test]
fn cut_row_ends_with_its_words_when_page_end_takes_space_between_them() {
    let blocks = vec![plain("a1"), empty_block(px(40.0)), plain("a2")];
    let table = rows(vec![vec![top(blocks)]]);
    let pages = pages_after_lines(6, vec![table, plain("After")]);
    assert_eq!(
        pages_and_tops(&pages, ["a1", "a2", "After"]),
        [(0, 120.0), (1, 0.0), (1, 20.0)]
    );
}

#[test]
fn page_break_in_row_uses_up_height_that_cell_over_it_needs() {
    let pages = pages_of(vec![
        rows(vec![
            vec![over_rows(2, top(numbered_lines('a', 6))), word("b1")],
            vec![top(vec![plain("c1"), page_break(), plain("c2")])],
        ]),
        plain("After"),
    ]);
    assert_eq!(
        pages_and_tops(&pages, ["a6", "c1", "c2", "After"]),
        [(0, 100.0), (0, 40.0), (1, 0.0), (1, 20.0)]
    );
}

#[test]
fn baseline_pushes_no_line_off_its_page() {
    let pages = pages_after_lines(
        4,
        vec![
            empty_block(px(10.0)),
            rows(vec![
                vec![
                    over_rows(2, cell(CellVerticalAlign::Baseline, numbered_lines('a', 3))),
                    cell(CellVerticalAlign::Baseline, vec![large("Big")]),
                ],
                vec![word("c1")],
            ]),
        ],
    );
    assert_eq!(
        pages_and_tops(&pages, ["Big", "a1", "a3"]),
        [(0, 90.0), (0, 100.0), (0, 140.0)]
    );
}

#[test]
fn cell_that_ends_on_page_where_it_starts_stands_where_book_asks_though_rows_go_on() {
    let table = |vertical_align: CellVerticalAlign| {
        rows(vec![
            vec![
                over_rows(2, cell(vertical_align, vec![plain("a1")])),
                word("b1"),
            ],
            vec![word("c1")],
            vec![word("d1"), word("d2")],
            vec![word("e1"), word("e2")],
        ])
    };
    let pages_with = |vertical_align| pages_after_lines(5, vec![table(vertical_align)]);
    assert_eq!(
        pages_and_tops(&pages_with(CellVerticalAlign::Bottom), ["a1", "d1", "e1"]),
        [(0, 120.0), (0, 140.0), (1, 0.0)]
    );
    assert_eq!(
        page_and_top(&pages_with(CellVerticalAlign::Middle), "a1"),
        (0, 110.0)
    );
}

#[test]
fn cell_cut_between_its_rows_starts_at_top_though_its_words_end_before_cut() {
    let pages = pages_after_lines(
        1,
        vec![rows(vec![
            vec![
                over_rows(3, silent_cell(vec![plain("a1")])),
                top(numbered_lines('b', 5)),
            ],
            vec![top(numbered_lines('c', 2))],
            vec![top(numbered_lines('d', 4))],
        ])],
    );
    assert_eq!(
        pages_and_tops(&pages, ["a1", "b1", "c1", "d1", "d4"]),
        [(0, 20.0), (0, 20.0), (0, 120.0), (1, 0.0), (1, 60.0)]
    );
}

#[test]
fn cell_on_shared_baseline_stays_above_next_row_when_its_row_is_cut_short() {
    let on_baseline = |blocks: Vec<Block>| cell(CellVerticalAlign::Baseline, blocks);
    let pages = pages_after_lines(
        4,
        vec![rows(vec![
            vec![
                over_rows(3, on_baseline(vec![picture(60, 50), plain("a1")])),
                over_rows(2, on_baseline(numbered_lines('b', 2))),
                on_baseline(numbered_lines('c', 2)),
            ],
            vec![],
            vec![word("d1"), word("d2")],
        ])],
    );
    assert_eq!(
        pages_and_tops(&pages, ["b1", "b2", "c1", "d1"]),
        [(0, 80.0), (0, 100.0), (0, 80.0), (0, 120.0)]
    );
}

#[test]
fn picture_that_does_not_fit_takes_row_where_its_line_stands_to_next_page() {
    let alone = picture(60, 60);
    let in_table = rows(vec![vec![top(vec![picture(60, 60)])]]);
    for block_with_picture in [alone, in_table] {
        let pages_with_words_above = |count: usize| {
            let mut blocks = numbered_lines('a', count);
            blocks.push(block_with_picture.clone());
            let table = rows(vec![
                vec![over_rows(3, top(blocks)), word("b1")],
                vec![word("c1")],
                vec![word("d1")],
            ]);
            pages_after_lines(5, vec![table])
        };
        let in_first_row = pages_with_words_above(1);
        assert_eq!(in_first_row[0].lines.len(), 5);
        assert_eq!(picture_page_and_top(&in_first_row), (1, 20.0));
        assert_eq!(page_and_top(&in_first_row, "b1"), (1, 0.0));

        let in_second_row = pages_with_words_above(2);
        assert_eq!(picture_page_and_top(&in_second_row), (1, 0.0));
        assert_eq!(
            pages_and_tops(&in_second_row, ["a1", "a2", "b1", "c1"]),
            [(0, 100.0), (0, 120.0), (0, 100.0), (1, 0.0)]
        );
        assert_eq!(page_and_top(&in_second_row, "d1").0, 1);
    }
}

#[test]
fn rows_above_picture_that_does_not_fit_stay_on_their_page() {
    let mut blocks = numbered_lines('a', 3);
    blocks.push(picture(60, 60));
    let table = rows(vec![
        vec![over_rows(3, top(blocks)), word("b1")],
        vec![word("c1")],
        vec![top(numbered_lines('d', 4))],
    ]);
    let pages = pages_after_lines(3, vec![table]);
    assert_eq!(picture_page_and_top(&pages), (1, 0.0));
    assert_eq!(
        pages_and_tops(&pages, ["a3", "b1", "c1", "d1"]),
        [(0, 100.0), (0, 60.0), (0, 80.0), (1, 0.0)]
    );
}

#[test]
fn rows_beside_picture_that_went_to_next_page_fill_that_page() {
    let mut blocks = numbered_lines('a', 2);
    blocks.push(picture(60, 60));
    let mut table_rows: Vec<Vec<TableCell>> =
        (1..=10).map(|row| vec![word(&format!("b{row}"))]).collect();
    table_rows[0].insert(0, over_rows(10, top(blocks)));
    let pages = pages_after_lines(5, vec![rows(table_rows)]);
    assert_eq!(picture_page_and_top(&pages), (1, 0.0));
    assert_eq!(
        pages_and_tops(&pages, ["b2", "b3", "b10"]),
        [(0, 120.0), (1, 0.0), (1, 140.0)]
    );
}

#[test]
fn picture_that_goes_on_alone_leaves_rows_below_its_line_where_they_stand() {
    let mut blocks = numbered_lines('a', 5);
    blocks.push(picture(60, 100));
    let table = rows(vec![
        vec![over_rows(2, top(blocks)), top(numbered_lines('b', 6))],
        vec![top(numbered_lines('c', 4))],
    ]);
    let pages = pages_after_lines(1, vec![table]);
    assert_eq!(picture_page_and_top(&pages), (1, 0.0));
    assert_eq!(
        pages_and_tops(&pages, ["a5", "b6", "c1", "c2"]),
        [(0, 100.0), (0, 120.0), (0, 140.0), (1, 0.0)]
    );
}

#[test]
fn row_goes_past_page_that_cell_above_it_fills() {
    let pages = pages_after_lines(
        5,
        vec![rows(vec![
            vec![
                over_rows(2, top(numbered_lines('a', 11))),
                over_rows(3, top(vec![plain("b1"), picture(60, 60)])),
            ],
            vec![],
            vec![word("c1")],
        ])],
    );
    assert_eq!(picture_page_and_top(&pages), (1, 0.0));
    assert_eq!(
        pages_and_tops(&pages, ["a3", "a4", "a11", "c1"]),
        [(0, 140.0), (1, 0.0), (1, 140.0), (2, 0.0)]
    );
}

#[test]
fn page_break_in_cell_leaves_cells_beside_it_where_they_stand() {
    let pages = pages_of(vec![
        rows(vec![
            vec![
                over_rows(2, top(vec![plain("a1"), page_break(), plain("a2")])),
                silent_cell(vec![plain("b1")]),
                top(numbered_lines('c', 2)),
            ],
            vec![word("d1")],
        ]),
        plain("After"),
    ]);
    assert_eq!(
        pages_and_tops(&pages, ["a1", "b1", "c2", "d1", "a2", "After"]),
        [
            (0, 0.0),
            (0, 10.0),
            (0, 20.0),
            (0, 40.0),
            (1, 0.0),
            (1, 20.0)
        ]
    );
}

#[test]
fn empty_rows_past_page_end_take_no_room_on_next_page() {
    let space = || vec![top(vec![empty_block(px(30.0))])];
    let table = rows(vec![space(), space(), vec![word("a1")]]);
    let pages = pages_after_lines(8, vec![table]);
    assert_eq!(page_and_top(&pages, "a1"), (1, 0.0));
}

#[test]
fn cell_over_rows_counts_for_baseline_in_row_where_it_starts() {
    let on_baseline = |block: Block| cell(CellVerticalAlign::Baseline, vec![block]);
    let padded = TableCell {
        padding: Sides {
            bottom: px(30.0),
            ..Sides::all(Length::ZERO)
        },
        ..word("b1")
    };
    let inner = rows(vec![
        vec![over_rows(2, word("a1")), padded],
        vec![word("c1")],
    ]);
    let pages = pages_of(vec![rows(vec![vec![
        on_baseline(inner),
        on_baseline(plain("beside")),
    ]])]);
    assert_eq!(
        line_of(&pages, "beside").1.baseline,
        FIRST_LINE_TOP + Pixels(50.0)
    );
}

#[test]
fn cell_over_more_rows_than_its_group_holds_ends_with_group() {
    let to_group_end = |cell: TableCell| TableCell {
        row_span: RowSpan::ToGroupEnd,
        ..cell
    };
    for tall in [
        over_rows(9, cell(CellVerticalAlign::Bottom, vec![plain("a1")])),
        to_group_end(cell(CellVerticalAlign::Bottom, vec![plain("a1")])),
    ] {
        let pages = pages_of(vec![table_with(vec![
            group(vec![vec![tall, word("b1")], vec![word("c1")]]),
            group(vec![vec![word("d1"), word("d2")]]),
        ])]);
        assert_eq!(
            pages_and_tops(&pages, ["a1", "c1", "d1", "d2"]),
            [(0, 20.0), (0, 20.0), (0, 40.0), (0, 40.0)]
        );
        assert_eq!(left_of(&pages, "d1"), left_of(&pages, "a1"));
        assert_eq!(left_of(&pages, "d2"), left_of(&pages, "c1"));
    }
}

#[test]
fn cells_that_overlap_are_both_drawn() {
    let pages = pages_of(vec![rows(vec![
        vec![
            word("a1"),
            over_rows(2, silent_cell(numbered_lines('b', 2))),
        ],
        vec![over_columns(2, word("over-it"))],
    ])]);
    assert_eq!(
        pages_and_tops(&pages, ["a1", "b1", "b2", "over-it"]),
        [(0, 0.0), (0, 0.0), (0, 20.0), (0, 20.0)]
    );
    assert!(left_of(&pages, "over-it") < left_of(&pages, "b2"));
}

#[test]
fn table_in_cell_places_its_own_spanning_cells() {
    let inner = rows(vec![
        vec![
            over_rows(2, cell(CellVerticalAlign::Bottom, vec![plain("in")])),
            word("i1"),
        ],
        vec![word("i2")],
    ]);
    let pages = pages_of(vec![rows(vec![
        vec![
            over_rows(2, silent_cell(vec![inner])),
            top(numbered_lines('b', 3)),
        ],
        vec![word("c1")],
    ])]);
    assert_eq!(
        pages_and_tops(&pages, ["i1", "i2", "in", "b1", "c1"]),
        [(0, 20.0), (0, 40.0), (0, 40.0), (0, 0.0), (0, 60.0)]
    );
    assert_eq!(FIRST_LINE_TOP, line_of(&pages, "b1").1.top);
}

const ROUNDING_ERROR: f32 = 0.05;
const FIRST_INNER_CELL: usize = 100;

struct Choices(u64);

struct Look {
    border_model: BorderModel,
    decoration: Decoration,
    padding: Sides<Length>,
}

#[derive(Debug, Clone, Copy)]
struct ShownLine {
    cell: usize,
    page: usize,
    top: f32,
    bottom: f32,
    has_ground: bool,
}

impl Choices {
    fn below(&mut self, end: usize) -> usize {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        (self.0 >> 33) as usize % end
    }

    fn is_one_in(&mut self, count: usize) -> bool {
        self.below(count) == 0
    }

    fn look(&mut self) -> Look {
        let space = Size::Pixels(Pixels(self.below(3) as f32 * 3.0));
        Look {
            border_model: match self.is_one_in(2) {
                true => BorderModel::Collapsing,
                false => BorderModel::Separated {
                    space_between_columns: space,
                    space_between_rows: space,
                },
            },
            decoration: Decoration {
                border: Sides::all(Border {
                    width: Size::Pixels(Pixels(self.below(4) as f32)),
                    style: BorderStyle::Solid,
                }),
                has_ground: self.is_one_in(3),
                painted_pictures: None,
            },
            padding: Sides::all(px(self.below(3) as f32 * 4.0)),
        }
    }

    fn table(&mut self, look: &Look, first_cell: usize) -> Table {
        let mut next_cell = first_cell;
        let mut rows = Vec::new();
        for _ in 0..1 + self.below(7) {
            let mut cells = Vec::new();
            for _ in 0..self.below(4) {
                cells.push(TableCell {
                    decoration: look.decoration,
                    padding: look.padding,
                    ..self.cell(next_cell)
                });
                next_cell += 1;
            }
            rows.push(cells);
        }
        Table {
            border_model: look.border_model,
            bodies: vec![group(rows)],
            ..Table::default()
        }
    }

    fn shown(&mut self, table: Table) -> Block {
        let height = match self.is_one_in(4) {
            true => px(self.below(400) as f32),
            false => Length::Auto,
        };
        Block {
            style: BlockStyle {
                height,
                ..BlockStyle::default()
            },
            inside: Inside::Table(table),
        }
    }

    fn cell(&mut self, name: usize) -> TableCell {
        let line_count = match self.below(8) {
            0 => 0,
            1 => 5 + self.below(12),
            _ => 1 + self.below(3),
        };
        let mut blocks: Vec<Block> = (0..line_count)
            .map(|line| plain(&format!("{name}_{line}")))
            .collect();
        match self.below(24) {
            0 | 1 => blocks.insert(self.below(line_count + 1), picture_in(name)),
            2 if line_count > 1 => blocks.insert(1, page_break()),
            3 | 4 if name < FIRST_INNER_CELL => {
                let look = self.look();
                let table = self.table(&look, name * FIRST_INNER_CELL);
                blocks.push(self.shown(table));
            }
            _ => {}
        }
        let vertical_align = [
            CellVerticalAlign::Top,
            CellVerticalAlign::Middle,
            CellVerticalAlign::Bottom,
            CellVerticalAlign::Baseline,
        ][self.below(4)];
        let cell = over_rows(self.span(), cell(vertical_align, blocks));
        over_columns(self.span(), cell)
    }

    fn span(&mut self) -> usize {
        match self.is_one_in(3) {
            true => 1 + self.below(4),
            false => 1,
        }
    }
}

impl ShownLine {
    fn is_above(&self, other: &ShownLine) -> bool {
        self.page < other.page
            || (self.page == other.page && self.bottom <= other.top + ROUNDING_ERROR)
    }

    fn outer_cell(&self) -> usize {
        match self.cell < FIRST_INNER_CELL {
            true => self.cell,
            false => self.cell / FIRST_INNER_CELL,
        }
    }
}

fn picture_in(cell: usize) -> Block {
    let href = PictureHref(format!("{cell}_picture"));
    let size = PictureSize {
        width: 20,
        height: 50,
    };
    Block {
        style: BlockStyle::default(),
        inside: Inside::Picture(Picture {
            file: Some(PictureFile { href, size }),
            ..picture_of(20, 50)
        }),
    }
}

fn line_count_in(blocks: &[Block]) -> usize {
    let line_count = |block: &Block| match &block.inside {
        Inside::Lines(_) | Inside::Picture(_) => 1,
        Inside::Table(table) => table.cells().map(|cell| line_count_in(&cell.blocks)).sum(),
        Inside::Blocks(_) | Inside::ListItem(_) => 0,
    };
    blocks.iter().map(line_count).sum()
}

fn cell_lines_on(pages: &[Page]) -> Vec<ShownLine> {
    let mut lines = Vec::new();
    for (index, page) in pages.iter().enumerate() {
        for line in &page.lines {
            let (name, left) = match (line.words.first(), line.pictures.first()) {
                (Some(word), _) => (&word.text, word.left),
                (None, Some(picture)) => match &picture.drawing {
                    Drawing::File(PictureHref(href)) => (href, picture.left),
                    Drawing::Frame => continue,
                },
                (None, None) => continue,
            };
            let Some((cell, _)) = name.split_once('_') else {
                continue;
            };
            let bottom = line.top + line.height;
            lines.push(ShownLine {
                cell: cell.parse().unwrap(),
                page: index,
                top: line.top.0,
                bottom: bottom.0,
                has_ground: page.has_ground_at(left, line.top + Pixels(ROUNDING_ERROR))
                    && page.has_ground_at(left, bottom - Pixels(ROUNDING_ERROR)),
            });
        }
    }
    lines
}

fn assert_cells_stand_one_below_other(areas: &[CellArea], lines: &[ShownLine], context: &str) {
    let lines_in = |cell: usize| {
        lines
            .iter()
            .filter(move |line| line.outer_cell() == cell + 1)
    };
    for (cell, area) in areas.iter().enumerate() {
        for (other_cell, other) in areas.iter().enumerate() {
            let is_other_below = area.rows.end <= other.rows.start
                && area.columns.start < other.columns.end
                && other.columns.start < area.columns.end;
            if is_other_below {
                for line in lines_in(cell) {
                    let covered = lines_in(other_cell).find(|other| !line.is_above(other));
                    assert!(covered.is_none(), "{context}: {line:?}, {covered:?}");
                }
            }
        }
    }
}

#[test]
fn lines_in_any_table_stand_on_their_pages_one_below_other() {
    for seed in 0..400 {
        let mut choices = Choices(seed);
        let look = choices.look();
        let table = choices.table(&look, 1);
        let areas = CellAreas::of(&table).areas;
        let table = choices.shown(table);
        let line_count = line_count_in(std::slice::from_ref(&table));
        for lines_on_page in [3, 5, 8, 13, 40] {
            let first_top = 20.0;
            let page_height = 20.0 * lines_on_page as f32;
            let dimensions = Dimensions {
                window_height: Pixels(page_height + 2.0 * first_top),
                ..DIMENSIONS
            };
            let blocks = vec![plain("Before"), table.clone(), plain("After")];
            let pages = lay_out(&english(blocks), COLUMN, &dimensions, &FixedWidthMeasurer);
            assert_each_character_leads_to_page_that_shows_it(&pages);

            let context = format!("table {seed}, {lines_on_page} lines on a page");
            let lines = cell_lines_on(&pages);
            assert_eq!(lines.len(), line_count, "{context}");
            let (after_page, after_top) = page_and_top(&pages, "After");
            let after = ShownLine {
                cell: 0,
                page: after_page,
                top: first_top + after_top,
                bottom: page_height,
                has_ground: false,
            };
            for line in &lines {
                let is_on_page = first_top - ROUNDING_ERROR <= line.top
                    && line.bottom <= first_top + page_height + ROUNDING_ERROR;
                assert!(is_on_page, "{context}: {line:?}");
                assert!(line.is_above(&after), "{context}: {line:?}, {after:?}");
                let is_ground_expected = look.decoration.has_ground && line.cell < FIRST_INNER_CELL;
                assert!(
                    line.has_ground || !is_ground_expected,
                    "{context}: {line:?}"
                );
            }
            let mut lines_by_cell = lines.clone();
            lines_by_cell.sort_by_key(|line| line.cell);
            for cell_lines in lines_by_cell.chunk_by(|line, next| line.cell == next.cell) {
                let is_in_order = cell_lines.is_sorted_by(|line, next| line.is_above(next));
                assert!(is_in_order, "{context}: {cell_lines:?}");
            }
            assert_cells_stand_one_below_other(&areas, &lines, &context);
        }
    }
}
