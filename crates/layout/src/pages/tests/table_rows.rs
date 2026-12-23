use content::{
    Block, BlockStyle, CellVerticalAlign, CharacterCount, Font, Inline, Inside, RowGroup, Size,
    Span, Table, TableCell, TableRow,
};

use super::{
    COLUMN, DIMENSIONS, SENTENCE, empty_block, english, horizontal_rule, lines_with, page_break,
    paragraph, picture, plain, px, sign, span, table, text,
};
use crate::pages::{Dimensions, Line, Page, lay_out, page_holding};
use crate::{FixedWidthMeasurer, Pixels, TextSizes};

const FIRST_LINE_TOP: Pixels = Pixels(20.0);
const LINES_ON_PAGE: usize = 8;
const CHAPTER_END: CharacterCount = CharacterCount(usize::MAX);

fn cell(vertical_align: CellVerticalAlign, blocks: Vec<Block>) -> TableCell {
    TableCell {
        blocks,
        vertical_align,
        ..TableCell::default()
    }
}

fn silent_cell(blocks: Vec<Block>) -> TableCell {
    TableCell {
        blocks,
        ..TableCell::default()
    }
}

fn row(cells: Vec<TableCell>) -> Block {
    Block {
        style: BlockStyle::default(),
        inside: Inside::Table(Table {
            bodies: vec![RowGroup {
                rows: vec![TableRow {
                    cells,
                    ..TableRow::default()
                }],
                ..RowGroup::default()
            }],
            ..Table::default()
        }),
    }
}

fn numbered_lines(name: char, count: usize) -> Vec<Block> {
    (1..=count)
        .map(|number| plain(&format!("{name}{number}")))
        .collect()
}

fn large(text: &str) -> Block {
    lines_with(
        BlockStyle::default(),
        vec![Inline::Text(Span {
            font: Font {
                size: Size::TextSizes(TextSizes(2.0)),
                ..Font::default()
            },
            ..span(text)
        })],
    )
}

fn blank_line() -> Block {
    lines_with(BlockStyle::default(), vec![Inline::LineBreak])
}

fn pages_of(blocks: Vec<Block>) -> Vec<Page> {
    lay_out(&english(blocks), COLUMN, &DIMENSIONS, &FixedWidthMeasurer)
}

fn pages_after_lines(count: usize, blocks: Vec<Block>) -> Vec<Page> {
    let mut all = numbered_lines('x', count);
    all.extend(blocks);
    pages_of(all)
}

fn line_of<'a>(pages: &'a [Page], word_text: &str) -> (usize, &'a Line) {
    pages
        .iter()
        .enumerate()
        .flat_map(|(index, page)| page.lines.iter().map(move |line| (index, line)))
        .find(|(_, line)| line.words.iter().any(|word| word.text == word_text))
        .unwrap_or_else(|| panic!("no word {word_text}"))
}

fn page_and_top(pages: &[Page], word_text: &str) -> (usize, f32) {
    let (page, line) = line_of(pages, word_text);
    (page, (line.top - FIRST_LINE_TOP).0)
}

fn pages_and_tops<const COUNT: usize>(
    pages: &[Page],
    word_texts: [&str; COUNT],
) -> [(usize, f32); COUNT] {
    word_texts.map(|word_text| page_and_top(pages, word_text))
}

fn picture_page_and_top(pages: &[Page]) -> (usize, f32) {
    pages
        .iter()
        .enumerate()
        .find_map(|(index, page)| {
            let picture = page.pictures().next()?;
            Some((index, (picture.top - FIRST_LINE_TOP).0))
        })
        .expect("no picture on any page")
}

fn assert_each_character_leads_to_page_that_shows_it(pages: &[Page]) {
    for (index, page) in pages.iter().enumerate() {
        assert_eq!(page_holding(pages, page.start()), index);
        for word in page.lines.iter().flat_map(|line| &line.words) {
            let Some(characters) = &word.characters_in_chapter else {
                continue;
            };
            for character in (characters.start.0..characters.end.0).map(CharacterCount) {
                assert_eq!(page_holding(pages, character), index, "{}", word.text);
                assert!(page.holds(character), "{}", word.text);
            }
        }
    }
}

#[test]
fn cell_stands_where_book_asks_and_in_middle_when_book_says_nothing() {
    let pages = pages_of(vec![row(vec![
        cell(CellVerticalAlign::Top, numbered_lines('a', 4)),
        cell(CellVerticalAlign::Top, vec![plain("top")]),
        cell(CellVerticalAlign::Middle, vec![plain("mid")]),
        cell(CellVerticalAlign::Bottom, vec![plain("low")]),
        silent_cell(vec![plain("any")]),
    ])]);
    assert_eq!(
        pages_and_tops(&pages, ["a1", "a4", "top", "mid", "low", "any"]),
        [
            (0, 0.0),
            (0, 60.0),
            (0, 0.0),
            (0, 30.0),
            (0, 60.0),
            (0, 30.0)
        ]
    );
}

#[test]
fn lines_in_middle_aligned_cell_stand_between_lines_beside_them() {
    let pages = pages_of(vec![row(vec![
        silent_cell(numbered_lines('a', 3)),
        silent_cell(numbered_lines('b', 2)),
    ])]);
    assert_eq!(
        pages_and_tops(&pages, ["a1", "a2", "a3", "b1", "b2"]),
        [(0, 0.0), (0, 20.0), (0, 40.0), (0, 10.0), (0, 30.0)]
    );
}

#[test]
fn cells_on_baseline_share_first_line_baseline_and_can_make_row_taller() {
    let pages = pages_of(vec![
        row(vec![
            cell(CellVerticalAlign::Baseline, vec![large("Big")]),
            cell(CellVerticalAlign::Baseline, numbered_lines('a', 3)),
            cell(CellVerticalAlign::Top, vec![plain("top")]),
            cell(CellVerticalAlign::Bottom, vec![plain("low")]),
            cell(CellVerticalAlign::Middle, vec![plain("mid")]),
        ]),
        plain("After"),
    ]);
    assert_eq!(
        line_of(&pages, "a1").1.baseline,
        line_of(&pages, "Big").1.baseline
    );
    assert_eq!(
        pages_and_tops(&pages, ["Big", "a1", "top", "low", "mid", "After"]),
        [
            (0, 0.0),
            (0, 13.0),
            (0, 0.0),
            (0, 53.0),
            (0, 26.5),
            (0, 73.0)
        ]
    );
}

#[test]
fn cell_takes_its_baseline_from_first_text_line_and_with_none_from_its_bottom() {
    let baseline_beside = |blocks: Vec<Block>| {
        let pages = pages_of(vec![row(vec![
            cell(CellVerticalAlign::Baseline, blocks),
            cell(CellVerticalAlign::Baseline, vec![plain("beside")]),
        ])]);
        (line_of(&pages, "beside").1.baseline - FIRST_LINE_TOP).0
    };
    let first_baseline_in_line = 13.0;
    let picture_as_block = || picture(60, 30);
    let picture_in_line = || lines_with(BlockStyle::default(), vec![sign(10, 30)]);
    assert_eq!(
        baseline_beside(vec![picture_as_block(), plain("Board")]),
        30.0 + first_baseline_in_line
    );
    assert_eq!(baseline_beside(vec![picture_as_block()]), 30.0);
    assert_eq!(
        baseline_beside(vec![picture_in_line(), plain("Sign")]),
        30.0
    );
    let row_inside = |vertical_align: CellVerticalAlign| {
        row(vec![
            cell(vertical_align, vec![large("Big")]),
            cell(vertical_align, vec![plain("small")]),
        ])
    };
    assert_eq!(
        baseline_beside(vec![row_inside(CellVerticalAlign::Baseline)]),
        26.0
    );
    assert_eq!(
        baseline_beside(vec![row_inside(CellVerticalAlign::Middle)]),
        40.0
    );
}

#[test]
fn everything_in_cell_moves_down_with_it() {
    let pages = pages_of(vec![row(vec![
        silent_cell(vec![
            plain("Rope"),
            horizontal_rule(),
            row(vec![
                silent_cell(numbered_lines('a', 2)),
                silent_cell(vec![plain("Sail")]),
            ]),
        ]),
        silent_cell(numbered_lines('b', 6)),
    ])]);
    let cell_top = (120.0 - 72.0) / 2.0;
    assert_eq!(
        pages_and_tops(&pages, ["Rope", "a1", "a2", "Sail"]),
        [
            (0, cell_top),
            (0, cell_top + 32.0),
            (0, cell_top + 52.0),
            (0, cell_top + 42.0)
        ]
    );
    assert_eq!(
        pages[0].borders[0].top,
        FIRST_LINE_TOP + Pixels(cell_top + 25.0)
    );
}

#[test]
fn tall_picture_that_does_not_fit_in_remaining_room_takes_its_whole_row_to_next_page() {
    let pages = pages_after_lines(
        6,
        vec![
            row(vec![
                silent_cell(vec![picture(60, 50)]),
                silent_cell(numbered_lines('a', 2)),
            ]),
            plain("After"),
        ],
    );
    assert_eq!(pages[0].lines.len(), 6);
    assert_eq!(picture_page_and_top(&pages), (1, 0.0));
    assert_eq!(
        pages_and_tops(&pages, ["a1", "a2", "After"]),
        [(1, 5.0), (1, 25.0), (1, 50.0)]
    );
}

#[test]
fn picture_under_words_or_in_table_inside_cell_takes_whole_row_with_it_too() {
    let under_words = vec![plain("Above"), picture(60, 30)];
    let in_table = vec![row(vec![
        silent_cell(vec![plain("Above")]),
        silent_cell(vec![picture(30, 50)]),
    ])];
    for cell_with_picture in [under_words, in_table] {
        let pages = pages_after_lines(
            6,
            vec![row(vec![
                silent_cell(cell_with_picture),
                silent_cell(numbered_lines('a', 2)),
            ])],
        );
        assert_eq!(pages[0].lines.len(), 6);
        assert_eq!(picture_page_and_top(&pages).0, 1);
        assert_eq!(page_and_top(&pages, "Above").0, 1);
        assert_eq!(page_and_top(&pages, "a1").0, 1);
    }
}

#[test]
fn picture_no_taller_than_its_line_moves_no_row() {
    let line_with_sign = |word: &str| {
        lines_with(
            BlockStyle::default(),
            vec![sign(10, 10), text(&format!(" {word}"))],
        )
    };
    let pages = pages_after_lines(
        6,
        vec![row(vec![
            silent_cell(["Fog", "Gale", "Rain"].map(line_with_sign).to_vec()),
            silent_cell(vec![plain("a1")]),
        ])],
    );
    assert_eq!(
        pages_and_tops(&pages, ["Fog", "Gale", "Rain", "a1"]),
        [(0, 120.0), (0, 140.0), (1, 0.0), (0, 120.0)]
    );
}

#[test]
fn picture_that_fits_in_remaining_room_stays_while_words_beside_it_go_on() {
    let pages = pages_after_lines(
        5,
        vec![row(vec![
            silent_cell(vec![picture(60, 50)]),
            silent_cell(numbered_lines('a', 5)),
        ])],
    );
    assert_eq!(picture_page_and_top(&pages), (0, 100.0));
    assert_eq!(
        pages_and_tops(&pages, ["a1", "a3", "a4", "a5"]),
        [(0, 100.0), (0, 140.0), (1, 0.0), (1, 20.0)]
    );
}

#[test]
fn row_longer_than_page_moves_for_its_picture_and_is_cut_on_next_page() {
    let pages = pages_after_lines(
        6,
        vec![row(vec![
            silent_cell(vec![picture(60, 50)]),
            silent_cell(numbered_lines('a', LINES_ON_PAGE + 2)),
        ])],
    );
    assert_eq!(pages[0].lines.len(), 6);
    assert_eq!(picture_page_and_top(&pages), (1, 0.0));
    assert_eq!(
        pages_and_tops(&pages, ["a1", "a8", "a9", "a10"]),
        [(1, 0.0), (1, 140.0), (2, 0.0), (2, 20.0)]
    );
}

#[test]
fn picture_that_fits_on_no_page_with_its_row_start_goes_on_alone() {
    let mut words_then_picture = numbered_lines('a', 7);
    words_then_picture.push(picture(60, 50));
    let row = || {
        row(vec![
            silent_cell(words_then_picture.clone()),
            silent_cell(numbered_lines('b', 10)),
        ])
    };
    let pages = pages_of(vec![row()]);
    assert_eq!(picture_page_and_top(&pages), (1, 0.0));
    assert_eq!(
        pages_and_tops(&pages, ["a1", "a7", "b1", "b8", "b9"]),
        [(0, 0.0), (0, 120.0), (0, 0.0), (0, 140.0), (1, 0.0)]
    );
    let pages = pages_after_lines(2, vec![row()]);
    assert_eq!(picture_page_and_top(&pages), (1, 20.0));
    assert_eq!(
        pages_and_tops(&pages, ["a1", "a6", "a7", "b1", "b7"]),
        [(0, 40.0), (0, 140.0), (1, 0.0), (0, 40.0), (1, 0.0)]
    );
}

#[test]
fn cut_row_cells_start_at_top_whatever_book_asks() {
    let pages = pages_after_lines(
        6,
        vec![row(vec![
            cell(CellVerticalAlign::Top, numbered_lines('a', 4)),
            cell(CellVerticalAlign::Middle, vec![plain("mid")]),
            cell(CellVerticalAlign::Bottom, numbered_lines('b', 3)),
            cell(CellVerticalAlign::Baseline, vec![large("Big")]),
            cell(CellVerticalAlign::Baseline, vec![plain("base")]),
        ])],
    );
    assert_eq!(
        pages_and_tops(&pages, ["a1", "mid", "b1", "Big", "base"]),
        [(0, 120.0); 5]
    );
    assert_eq!(
        pages_and_tops(&pages, ["a2", "a3", "a4", "b2", "b3"]),
        [(0, 140.0), (1, 0.0), (1, 20.0), (0, 140.0), (1, 0.0)]
    );
}

#[test]
fn row_with_no_line_in_remaining_room_is_whole_on_next_page() {
    let row = || {
        row(vec![
            silent_cell(numbered_lines('a', 3)),
            silent_cell(vec![plain("mid")]),
        ])
    };
    let after_full_page = pages_after_lines(LINES_ON_PAGE, vec![row()]);
    let half_line = empty_block(px(10.0));
    let after_page_with_room_for_half_line =
        pages_after_lines(LINES_ON_PAGE - 1, vec![half_line, row()]);
    for pages in [after_full_page, after_page_with_room_for_half_line] {
        assert_eq!(
            pages_and_tops(&pages, ["a1", "a3", "mid"]),
            [(1, 0.0), (1, 40.0), (1, 20.0)]
        );
    }
}

#[test]
fn row_as_high_as_remaining_room_stays_whole() {
    let pages = pages_after_lines(
        LINES_ON_PAGE - 3,
        vec![row(vec![
            silent_cell(vec![plain("a1"), plain("a2"), paragraph("a3")]),
            silent_cell(vec![plain("mid")]),
        ])],
    );
    assert_eq!(page_and_top(&pages, "a3"), (1, 0.0));
    let pages = pages_after_lines(
        LINES_ON_PAGE - 3,
        vec![row(vec![
            silent_cell(vec![plain("a1"), plain("a2"), plain("a3")]),
            silent_cell(vec![plain("mid")]),
        ])],
    );
    assert_eq!(pages.len(), 1);
    assert_eq!(page_and_top(&pages, "mid"), (0, 120.0));
}

#[test]
fn row_with_no_room_for_one_of_its_cells_goes_to_next_page_with_space_above_first_line() {
    let row = || {
        row(vec![
            silent_cell(numbered_lines('a', LINES_ON_PAGE + 1)),
            silent_cell(vec![paragraph("b")]),
        ])
    };
    assert_eq!(page_and_top(&pages_of(vec![row()]), "b"), (0, 10.0));
    let after_full_page = pages_after_lines(LINES_ON_PAGE, vec![row()]);
    assert_eq!(
        pages_and_tops(&after_full_page, ["a1", "b"]),
        [(1, 0.0), (1, 10.0)]
    );
    let after_page_with_room_for_one_line = pages_after_lines(LINES_ON_PAGE - 1, vec![row()]);
    assert_eq!(
        pages_and_tops(&after_page_with_room_for_one_line, ["a1", "a2", "b"]),
        [(1, 0.0), (1, 20.0), (1, 10.0)]
    );
}

#[test]
fn page_with_cut_row_holds_characters_from_each_cell_it_shows() {
    let pages = pages_after_lines(
        6,
        vec![
            row(vec![
                silent_cell(numbered_lines('a', 4)),
                silent_cell(numbered_lines('b', 4)),
            ]),
            plain("After"),
        ],
    );
    let first_of = |word_text: &str| line_of(&pages, word_text).1.start;
    assert_eq!(
        pages[0].characters,
        [
            CharacterCount(0)..first_of("a3"),
            first_of("b1")..first_of("b3")
        ]
    );
    assert_eq!(
        pages[1].characters,
        [first_of("a3")..first_of("b1"), first_of("b3")..CHAPTER_END]
    );
    assert_eq!(page_holding(&pages, first_of("b2")), 0);
    assert_eq!(page_holding(&pages, CHAPTER_END), 1);
    assert_each_character_leads_to_page_that_shows_it(&pages);
}

#[test]
fn blank_line_on_next_page_takes_no_character_from_cell_beside_it() {
    let pages = pages_after_lines(
        6,
        vec![row(vec![
            silent_cell(vec![plain("a1"), plain("a2"), blank_line()]),
            silent_cell(numbered_lines('b', 3)),
        ])],
    );
    let (page, first_line_in_second_cell) = line_of(&pages, "b1");
    assert_eq!(page, 0);
    assert_eq!(pages[1].lines[0].start, first_line_in_second_cell.start);
    assert_eq!(pages[1].start(), line_of(&pages, "b3").1.start);
    assert_each_character_leads_to_page_that_shows_it(&pages);
}

#[test]
fn every_character_in_mixed_rows_leads_to_page_that_shows_it_in_any_window() {
    let blocks = || {
        vec![
            paragraph(SENTENCE),
            row(vec![
                silent_cell(vec![paragraph(SENTENCE), blank_line(), plain("Rope")]),
                silent_cell(vec![table(&[&["Sail", SENTENCE], &["Quay", "Pier"]])]),
                silent_cell(vec![plain("Board"), picture(40, 50), plain(SENTENCE)]),
            ]),
            page_break(),
            row(vec![
                silent_cell(vec![plain("Lamp"), page_break(), plain(SENTENCE)]),
                silent_cell(vec![paragraph(SENTENCE)]),
            ]),
            paragraph(SENTENCE),
        ]
    };
    for window_height in (60..1000).step_by(10) {
        let dimensions = Dimensions {
            window_height: Pixels(window_height as f32),
            ..DIMENSIONS
        };
        let pages = lay_out(&english(blocks()), COLUMN, &dimensions, &FixedWidthMeasurer);
        assert_each_character_leads_to_page_that_shows_it(&pages);
    }
}

#[test]
fn page_that_no_place_leads_to_is_left_out() {
    let added_text = lines_with(
        BlockStyle::default(),
        vec![Inline::AddedText(span("Part One"))],
    );
    let pages = pages_of(vec![added_text.clone(), page_break(), plain("Gull")]);
    assert_eq!(pages.len(), 1);
    assert_eq!(page_and_top(&pages, "Gull"), (0, 0.0));
    let pages = pages_of(vec![plain("Gull"), page_break(), added_text]);
    assert_eq!(page_and_top(&pages, "Part"), (1, 0.0));
    assert_eq!(page_holding(&pages, pages[1].start()), 1);
}

mod spanning_cells;
