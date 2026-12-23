use content::TextSide::Left;
use content::{Block, BlockStyle, Break, BreakInside, Clear, Inline, LeastLines, TableCell};

use super::floated_pictures::{floated_block, floating, paragraphs_above};
use super::{
    COLUMN, DIMENSIONS, above_and_below, cell_holding, english, holding, lines_with, over_rows,
    page_break, picture, plain, px, sign, table, table_with_cells, text,
};
use crate::FixedWidthMeasurer;
use crate::pages::{Line, lay_out};

fn words_of(line: &Line) -> String {
    let words: Vec<&str> = line.words.iter().map(|word| word.text.as_str()).collect();
    words.join(" ")
}

fn pages_with(blocks: Vec<Block>) -> Vec<Vec<String>> {
    lay_out(&english(blocks), COLUMN, &DIMENSIONS, &FixedWidthMeasurer)
        .iter()
        .map(|page| {
            page.lines
                .iter()
                .map(words_of)
                .filter(|words| words != "Row")
                .collect()
        })
        .collect()
}

fn pages_after(rows_above: usize, blocks: Vec<Block>) -> Vec<Vec<String>> {
    pages_with([paragraphs_above(rows_above), blocks].concat())
}

fn numbered(name: char, count: usize) -> Block {
    let mut inlines: Vec<Inline> = Vec::new();
    for line in 1..=count {
        if line > 1 {
            inlines.push(Inline::LineBreak);
        }
        inlines.push(text(&format!("{name}{line}")));
    }
    lines_with(BlockStyle::default(), inlines)
}

fn wrapped(count: usize) -> Block {
    let words: Vec<String> = (1..=count)
        .map(|line| format!("w{line}{}", "x".repeat(24)))
        .collect();
    plain(&words.join(" "))
}

fn wrapped_line(line: usize) -> String {
    format!("w{line}{}", "x".repeat(24))
}

fn with(block: Block, change: impl FnOnce(&mut BlockStyle)) -> Block {
    let mut block = block;
    change(&mut block.style);
    block
}

fn least(block: Block, before_page_end: usize, after_page_end: usize) -> Block {
    with(block, |style| {
        style.least_lines = LeastLines {
            before_page_end,
            after_page_end,
        };
    })
}

fn kept_with_next(block: Block) -> Block {
    with(block, |style| style.break_after = Break::Avoid)
}

fn kept_whole(block: Block) -> Block {
    with(block, |style| style.break_inside = BreakInside::Avoid)
}

fn counts(pages: &[Vec<String>]) -> Vec<usize> {
    pages.iter().map(Vec::len).collect()
}

#[test]
fn page_ends_with_two_lines_or_more_on_each_side() {
    for block in [numbered('a', 5), wrapped(5)] {
        assert_eq!(counts(&pages_after(7, vec![block.clone()])), [0, 5]);
        assert_eq!(counts(&pages_after(6, vec![block.clone()])), [2, 3]);
        assert_eq!(counts(&pages_after(5, vec![block.clone()])), [3, 2]);
        assert_eq!(counts(&pages_after(4, vec![block.clone()])), [3, 2]);
        assert_eq!(counts(&pages_after(3, vec![block])), [5]);
    }
}

#[test]
fn page_ends_where_line_counts_from_book_let_it() {
    let counts_with = |rows_above, before, after| {
        counts(&pages_after(
            rows_above,
            vec![least(numbered('a', 5), before, after)],
        ))
    };
    assert_eq!(counts_with(7, 1, 1), [1, 4]);
    assert_eq!(counts_with(4, 1, 1), [4, 1]);
    assert_eq!(counts_with(6, 3, 1), [0, 5]);
    assert_eq!(counts_with(4, 1, 3), [2, 3]);
    assert_eq!(counts_with(4, 99, 99), [0, 5]);
}

#[test]
fn block_with_fewer_lines_stays_whole() {
    assert_eq!(
        pages_after(6, vec![numbered('a', 3)]),
        [vec![], vec!["a1", "a2", "a3"]]
    );
    assert_eq!(
        pages_after(6, vec![wrapped(3)]),
        [
            vec![],
            vec![wrapped_line(1), wrapped_line(2), wrapped_line(3)]
        ]
    );
}

#[test]
fn block_longer_than_page_is_cut_on_each_page() {
    assert_eq!(counts(&pages_with(vec![wrapped(17)])), [8, 7, 2]);
    assert_eq!(
        counts(&pages_with(vec![least(wrapped(17), 99, 99)])),
        [8, 8, 1]
    );
}

#[test]
fn title_goes_to_next_page_with_text_that_book_keeps_it_with() {
    let text = || numbered('a', 4);
    assert_eq!(
        counts(&pages_after(6, vec![plain("Title"), text()])),
        [1, 4]
    );
    assert_eq!(
        counts(&pages_after(
            6,
            vec![kept_with_next(plain("Title")), text()]
        )),
        [0, 5]
    );
    assert_eq!(
        counts(&pages_after(
            5,
            vec![kept_with_next(plain("Title")), text()]
        )),
        [3, 2]
    );
    let kept_with_title = with(text(), |style| style.break_before = Break::Avoid);
    assert_eq!(
        counts(&pages_after(6, vec![plain("Title"), kept_with_title])),
        [0, 5]
    );
}

#[test]
fn title_goes_to_next_page_with_table_or_picture_that_does_not_fit() {
    let title = || kept_with_next(plain("Title"));
    let rows = table(&[&["r1"], &["r2"], &["r3"]]);
    assert_eq!(
        pages_after(6, vec![title(), rows.clone()]),
        [vec!["Title", "r1"], vec!["r2", "r3"]]
    );
    assert_eq!(counts(&pages_after(7, vec![title(), rows])), [0, 4]);
    assert_eq!(
        counts(&pages_after(5, vec![title(), picture(60, 60)])),
        [0, 2]
    );
}

#[test]
fn several_titles_kept_with_next_go_together() {
    let title = || kept_with_next(plain("Title"));
    let around = holding(BlockStyle::default(), vec![title(), title()]);
    assert_eq!(
        counts(&pages_after(
            5,
            vec![kept_with_next(around), numbered('a', 2)]
        )),
        [0, 4]
    );
}

#[test]
fn block_that_book_keeps_whole_goes_to_next_page() {
    let blocks = || vec![numbered('a', 3), numbered('b', 3)];
    let around = |style: BlockStyle| holding(style, blocks());
    assert_eq!(
        counts(&pages_after(4, vec![around(BlockStyle::default())])),
        [3, 3]
    );
    assert_eq!(
        counts(&pages_after(
            4,
            vec![kept_whole(around(BlockStyle::default()))]
        )),
        [0, 6]
    );
    assert_eq!(
        counts(&pages_after(4, vec![kept_whole(numbered('a', 6))])),
        [0, 6]
    );
    let rows = kept_whole(table(&[&["r1"], &["r2"], &["r3"]]));
    assert_eq!(counts(&pages_after(6, vec![rows.clone()])), [0, 3]);
    let around_table = holding(BlockStyle::default(), vec![plain("Caption"), rows]);
    assert_eq!(
        counts(&pages_after(5, vec![kept_whole(around_table)])),
        [0, 4]
    );
}

#[test]
fn page_break_wins_over_avoid() {
    let after_page_break = with(numbered('a', 2), |style| style.break_before = Break::Page);
    assert_eq!(
        counts(&pages_with(vec![
            kept_with_next(plain("Title")),
            after_page_break.clone()
        ])),
        [1, 2]
    );
    let around = holding(
        BlockStyle::default(),
        vec![plain("Title"), page_break(), numbered('a', 2)],
    );
    assert_eq!(counts(&pages_with(vec![kept_whole(around)])), [1, 2]);
}

#[test]
fn avoid_goes_before_line_counts_when_no_page_end_keeps_every_rule() {
    let title = |lines| kept_with_next(least(numbered('t', lines), 99, 99));
    assert_eq!(
        counts(&pages_with(vec![title(7), numbered('a', 4)])),
        [7, 4]
    );
    assert_eq!(
        counts(&pages_with(vec![title(6), numbered('a', 4)])),
        [8, 2]
    );
    assert_eq!(counts(&pages_with(vec![kept_whole(wrapped(9))])), [7, 2]);
    assert_eq!(counts(&pages_with(vec![least(wrapped(9), 9, 9)])), [8, 1]);
}

#[test]
fn page_end_through_table_row_keeps_line_counts_in_each_cell() {
    let row = |cells: Vec<TableCell>| table_with_cells(vec![cells]);
    let cell = |name, count| cell_holding(vec![numbered(name, count)]);
    let long_cells = || row(vec![cell('a', 5), cell('b', 6)]);
    assert_eq!(
        pages_after(4, vec![long_cells()]),
        [
            vec!["a1", "a2", "a3", "b1", "b2", "b3", "b4"],
            vec!["a4", "a5", "b5", "b6"],
        ]
    );
    assert_eq!(counts(&pages_after(7, vec![long_cells()])), [0, 11]);
    assert_eq!(
        counts(&pages_after(6, vec![row(vec![cell('a', 3), cell('b', 6)])])),
        [0, 9]
    );
    let cuttable = cell_holding(vec![least(numbered('a', 5), 1, 1)]);
    assert_eq!(counts(&pages_after(4, vec![row(vec![cuttable])])), [4, 1]);
}

#[test]
fn row_and_cell_that_book_keeps_whole_go_to_next_page() {
    let kept_cell = TableCell {
        break_inside: BreakInside::Avoid,
        ..cell_holding(vec![numbered('a', 6)])
    };
    let rows = table_with_cells(vec![vec![kept_cell]]);
    assert_eq!(counts(&pages_after(4, vec![rows])), [0, 6]);
    let mut rows = table_with_cells(vec![
        vec![cell_holding(vec![plain("r1")])],
        vec![cell_holding(vec![numbered('a', 6)])],
    ]);
    if let content::Inside::Table(table) = &mut rows.inside {
        table.bodies[0].rows[1].break_inside = BreakInside::Avoid;
    }
    assert_eq!(counts(&pages_after(3, vec![rows])), [1, 6]);
}

#[test]
fn page_end_through_floated_text_keeps_its_line_counts() {
    let note = |count| {
        let style = BlockStyle {
            width: px(60.0),
            ..floating(Left)
        };
        holding(style, vec![numbered('n', count)])
    };
    assert_eq!(
        pages_after(5, vec![note(4), numbered('a', 3)]),
        [vec!["n1", "n2", "a1", "a2", "a3"], vec!["n3", "n4"]]
    );
    assert_eq!(
        pages_after(5, vec![note(3), numbered('a', 3)])[0],
        ["n1", "n2", "n3", "a1", "a2", "a3"]
    );
    assert_eq!(
        pages_after(6, vec![note(3), plain("a1")]),
        [vec!["a1"], vec!["n1", "n2", "n3"]]
    );
}

#[test]
fn page_that_ends_early_keeps_floated_text_and_borders_once() {
    let note = holding(
        BlockStyle {
            width: px(60.0),
            ..floating(Left)
        },
        vec![numbered('n', 2)],
    );
    assert_eq!(
        pages_after(5, vec![note, plain("a1"), numbered('b', 3)]),
        [vec!["n1", "n2", "a1"], vec!["b1", "b2", "b3"]]
    );
}

#[test]
fn space_above_text_goes_when_page_ends_early_above_it() {
    let spaced = with(numbered('a', 3), |style| {
        style.margin = above_and_below(px(20.0));
    });
    let blocks = [paragraphs_above(5), vec![spaced]].concat();
    let pages = lay_out(&english(blocks), COLUMN, &DIMENSIONS, &FixedWidthMeasurer);
    assert_eq!(pages[0].lines.len(), 5);
    assert_eq!(pages[1].lines[0].top, pages[0].lines[0].top);
}

fn label_over_two_rows() -> TableCell {
    over_rows(2, cell_holding(vec![numbered('l', 2)]))
}

fn table_with_empty_cell() -> Block {
    table_with_cells(vec![vec![cell_holding(Vec::new())]])
}

#[test]
fn row_goes_to_next_page_with_its_cell_over_several_rows() {
    let rows = vec![
        vec![label_over_two_rows(), cell_holding(vec![plain("a1")])],
        vec![cell_holding(vec![plain("b1")])],
    ];
    let table = table_with_cells(rows);
    assert_eq!(counts(&pages_after(7, vec![table.clone()])), [0, 4]);
    assert_eq!(counts(&pages_after(7, vec![kept_whole(table)])), [0, 4]);
}

#[test]
fn title_goes_to_next_page_with_table_that_starts_with_cell_over_several_rows() {
    let table = table_with_cells(vec![vec![label_over_two_rows()], vec![]]);
    let title = kept_with_next(plain("Title"));
    assert_eq!(counts(&pages_after(6, vec![title, table])), [0, 3]);
}

#[test]
fn block_below_table_that_leaves_nothing_on_page_is_cut_where_rows_run_out() {
    let long = || kept_whole(numbered('a', 9));
    let empty = table_with_empty_cell;
    assert_eq!(counts(&pages_with(vec![empty(), long()])), [7, 2]);
    let cover = with(plain("Cover"), |style| style.break_after = Break::Page);
    let cover = table_with_cells(vec![vec![cell_holding(vec![cover])]]);
    assert_eq!(counts(&pages_with(vec![cover, long()])), [1, 7, 2]);
    let tall_sign = vec![text("a1"), Inline::LineBreak, sign(60, 150)];
    let with_tall_sign = lines_with(BlockStyle::default(), tall_sign);
    assert_eq!(pages_with(vec![empty(), with_tall_sign]).len(), 2);
}

#[test]
fn title_goes_to_next_page_with_text_that_clears_float_waiting_for_it() {
    let float = floated_block(Left, 60, 60);
    let after = with(plain("After"), |style| style.clear = Clear::Both);
    let pages = pages_after(6, vec![float, kept_with_next(plain("Title")), after]);
    assert_eq!(pages, [vec![], vec!["", "Title", "After"]]);
}
