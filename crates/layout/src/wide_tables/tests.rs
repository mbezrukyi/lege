mod text_direction;

use std::num::NonZeroUsize;
use std::ops::Range;

use content::{
    Block, BlockStyle, Border, BorderModel, BorderStyle, Chapter, ChapterIndex, CharacterCount,
    ColumnSpan, Decoration, Font, Inline, Inside, LanguageTag, Length, LineHeight, LinkIndex,
    LinkTarget, ListItem, Marker, RowGroup, Sides, Size, Span, Table, TableCell, TableRow,
    TextSide,
};

use super::{Cut, Positions, Scroll};
use crate::highlights::{Height, highlights_of};
use crate::links::{LabelSide, end_of, link_at};
use crate::pages::{Column, Dimensions, Lane, Line, Page, Side, Word, lay_out};
use crate::{FixedWidthMeasurer, LineHeights, LineSpacing, LongWords, Pixels};

const COLUMN: Column = Column {
    width: Pixels(150.0),
    text_size: Pixels(10.0),
};
const DIMENSIONS: Dimensions = Dimensions {
    window_width: Pixels(400.0),
    window_height: Pixels(1000.0),
    line_spacing: LineSpacing::WhereBookSetsNone(2.0),
    picked_alignment: None,
    long_words: LongWords::Split,
    vertical_margin: LineHeights(1.0),
};
const COLUMN_LANE: Lane = Lane {
    left: Pixels(125.0),
    right: Pixels(275.0),
};
const SPACE_BETWEEN_TABLE_COLUMNS: Pixels = Pixels(5.0);
const SOLID_BORDER: Border = Border {
    width: Size::Pixels(Pixels(1.0)),
    style: BorderStyle::Solid,
};
const LETTERS_IN_WORD: usize = 12;
const FOUR_WORDS: &str = "a b c d";
const LINK: LinkIndex = LinkIndex(0);
const LINK_TARGET: LinkTarget = LinkTarget::InBook {
    chapter: ChapterIndex(1),
    anchor: None,
};

fn span(text: &str, link: Option<LinkIndex>) -> Span {
    Span {
        line_height: LineHeight::Normal,
        text: text.to_string(),
        font: Font::default(),
        link,
        decorated_run: None,
    }
}

fn block(inside: Inside) -> Block {
    Block {
        style: BlockStyle::default(),
        inside,
    }
}

fn paragraph(text: &str, link: Option<LinkIndex>) -> Block {
    block(Inside::Lines(vec![Inline::Text(span(text, link))]))
}

fn cell_with(block: Block) -> TableCell {
    TableCell {
        blocks: vec![block],
        ..TableCell::default()
    }
}

fn over_columns(count: usize, cell: TableCell) -> TableCell {
    TableCell {
        column_span: ColumnSpan(NonZeroUsize::new(count).unwrap()),
        ..cell
    }
}

fn table_of(rows: Vec<Vec<Block>>) -> Block {
    table_with_cells(
        rows.into_iter()
            .map(|cells| cells.into_iter().map(cell_with).collect())
            .collect(),
    )
}

fn table_with_cells(rows: Vec<Vec<TableCell>>) -> Block {
    let rows = rows
        .into_iter()
        .map(|cells| TableRow {
            cells,
            ..TableRow::default()
        })
        .collect();
    block(Inside::Table(Table {
        border_model: BorderModel::Separated {
            space_between_columns: Size::Pixels(SPACE_BETWEEN_TABLE_COLUMNS),
            space_between_rows: Size::ZERO,
        },
        bodies: vec![RowGroup {
            rows,
            ..RowGroup::default()
        }],
        ..Table::default()
    }))
}

fn long_word(letter: &str) -> String {
    letter.repeat(LETTERS_IN_WORD)
}

fn cells_with_long_words(letters: &str) -> Vec<Block> {
    letters
        .split(' ')
        .map(|letter| paragraph(&long_word(letter), None))
        .collect()
}

fn table_with_long_words(rows: &[&str]) -> Block {
    table_of(
        rows.iter()
            .map(|letters| cells_with_long_words(letters))
            .collect(),
    )
}

fn table_under_title_over_three_columns(title: &str) -> Block {
    let title = over_columns(3, cell_with(paragraph(title, None)));
    let cells = cells_with_long_words(FOUR_WORDS);
    table_with_cells(vec![
        vec![title],
        cells.into_iter().map(cell_with).collect(),
    ])
}

fn chapter_of(language: Option<&str>, blocks: Vec<Block>) -> Chapter {
    Chapter {
        language: language.map(|tag| LanguageTag(tag.to_string())),
        blocks,
        anchors: Vec::new(),
        links: vec![LINK_TARGET],
        decorated_runs: Vec::new(),
        painted_pictures: Vec::new(),
        usual_code_typeface: None,
    }
}

fn page_in(column: Column, language: Option<&str>, blocks: Vec<Block>) -> Page {
    let chapter = chapter_of(language, blocks);
    lay_out(&chapter, column, &DIMENSIONS, &FixedWidthMeasurer).remove(0)
}

fn page_of(blocks: Vec<Block>) -> Page {
    page_in(COLUMN, None, blocks)
}

fn scrolled_by(page: &Page, scrolls: &[Scroll]) -> Page {
    let mut positions = Positions::default();
    for scroll in scrolls {
        positions.scroll(page, scroll);
    }
    positions.scrolled(page).unwrap()
}

fn right_by(distance: f32) -> Scroll {
    Scroll::RightBy(Pixels(distance))
}

fn to_right(times: usize) -> Scroll {
    Scroll::ToTableColumnAtRight { times }
}

fn to_left(times: usize) -> Scroll {
    Scroll::ToTableColumnAtLeft { times }
}

fn shown_words(page: &Page) -> Vec<String> {
    shown_words_in(&page.lines)
}

fn shown_words_in(lines: &[Line]) -> Vec<String> {
    let shown_on = |line: &Line| -> Vec<String> {
        line.words
            .iter()
            .filter_map(|word| {
                let (left, right) = line.cut().shown_part_of(word.edges())?;
                let first_letter: String = word.text.chars().take(1).collect();
                Some(format!("{first_letter} {:.0}-{:.0}", left.0, right.0))
            })
            .collect()
    };
    lines.iter().flat_map(shown_on).collect()
}

fn line_and_word<'a>(page: &'a Page, first_letter: &str) -> (&'a Line, &'a Word) {
    page.lines
        .iter()
        .find_map(|line| {
            let word = line
                .words
                .iter()
                .find(|word| word.text.starts_with(first_letter))?;
            Some((line, word))
        })
        .unwrap_or_else(|| panic!("no word with {first_letter}"))
}

fn characters_of(page: &Page, first_letter: &str) -> Range<CharacterCount> {
    line_and_word(page, first_letter)
        .1
        .characters_in_chapter
        .clone()
        .unwrap()
}

fn label_side(page: &Page) -> LabelSide {
    end_of(page, &page.links[0].characters, &FixedWidthMeasurer)
        .unwrap()
        .label_side
}

#[test]
fn too_wide_table_is_cut_at_column_edge_with_arrow_beside_its_first_line() {
    let page = page_of(vec![table_with_long_words(&[FOUR_WORDS, "e f g h"])]);
    let shown = scrolled_by(&page, &[]);
    assert_eq!(
        shown_words(&shown),
        [
            "a 130-190",
            "b 195-255",
            "c 260-275",
            "e 130-190",
            "f 195-255",
            "g 260-275",
            "\u{203a} 279-286",
        ]
    );
    assert_eq!(
        line_and_word(&shown, "\u{203a}").0.baseline,
        line_and_word(&shown, "a").0.baseline
    );
}

fn floated_block(width: f32, blocks: Vec<Block>) -> Block {
    Block {
        style: BlockStyle {
            width: Length::Pixels(Pixels(width)),
            floated_at: Some(TextSide::Left),
            ..BlockStyle::default()
        },
        inside: Inside::Blocks(blocks),
    }
}

#[test]
fn too_wide_table_in_floated_block_beside_another_is_cut_at_its_own_block_edges() {
    let block_with_table = floated_block(70.0, vec![table_with_long_words(&[FOUR_WORDS])]);
    let alone = page_of(vec![block_with_table.clone()]);
    let block_before = floated_block(30.0, vec![paragraph("x", None)]);
    let beside_another = page_of(vec![block_before, block_with_table]);
    assert_eq!(
        shown_words(&scrolled_by(&alone, &[])),
        ["a 130-190", "\u{203a} 199-206"]
    );
    assert_eq!(
        shown_words(&scrolled_by(&beside_another, &[])),
        ["x 125-130", "a 160-220", "\u{203a} 229-236"]
    );
    assert_eq!(
        shown_words(&scrolled_by(&beside_another, &[to_right(1)])),
        [
            "x 125-130",
            "a 155-160",
            "b 165-225",
            "\u{2039} 144-151",
            "\u{203a} 229-236",
        ]
    );
}

#[test]
fn repeated_head_moves_with_its_table_and_has_arrows_beside_it() {
    let low_window = Dimensions {
        window_height: Pixels(200.0),
        ..DIMENSIONS
    };
    let mut head = cells_with_long_words("a b c");
    head.push(paragraph(&long_word("d"), Some(LINK)));
    let row_of = |blocks: Vec<Block>| TableRow {
        cells: blocks.into_iter().map(cell_with).collect(),
        ..TableRow::default()
    };
    let group_of = |rows: Vec<TableRow>| RowGroup {
        rows,
        ..RowGroup::default()
    };
    let rows = (0..8).map(|_| row_of(cells_with_long_words("e f g h")));
    let table = block(Inside::Table(Table {
        head: Some(group_of(vec![row_of(head)])),
        bodies: vec![group_of(rows.collect())],
        ..Table::default()
    }));
    let chapter = chapter_of(None, vec![table]);
    let pages = lay_out(&chapter, COLUMN, &low_window, &FixedWidthMeasurer);
    let next_page = &pages[1];

    let at_start = scrolled_by(next_page, &[]);
    assert_eq!(
        shown_words_in(&at_start.repeated_lines),
        ["a 125-185", "b 185-245", "c 245-275"]
    );
    assert_eq!(at_start.links, []);
    let at_end = scrolled_by(next_page, &[to_right(3)]);
    assert_eq!(
        shown_words_in(&at_end.repeated_lines),
        ["b 125-155", "c 155-215", "d 215-275"]
    );
    assert_eq!(at_end.links.len(), 1);
    assert_eq!(label_side(&at_end), LabelSide::Right(Pixels(275.0)));
    for page in [&at_start, &at_end] {
        let arrow = page.lines.last().unwrap();
        assert_eq!(arrow.baseline, page.repeated_lines[0].baseline);
    }
}

#[test]
fn table_that_fits_does_not_scroll() {
    let page = page_of(vec![table_with_long_words(&["a b"])]);
    let mut positions = Positions::default();
    positions.scroll(&page, &to_right(1));
    assert_eq!(positions.scrolled(&page), None);
}

#[test]
fn next_table_column_comes_whole_until_table_stops_at_its_end() {
    let page = page_of(vec![table_with_long_words(&[FOUR_WORDS])]);
    let after = |times: usize| shown_words(&scrolled_by(&page, &[to_right(times)]));
    assert_eq!(
        after(1),
        [
            "a 125-145",
            "b 150-210",
            "c 215-275",
            "\u{2039} 114-121",
            "\u{203a} 279-286",
        ]
    );
    let at_end = ["b 125-140", "c 145-205", "d 210-270", "\u{2039} 114-121"];
    assert_eq!(after(2), at_end);
    assert_eq!(after(3), at_end);
}

#[test]
fn edge_cuts_cell_over_several_table_columns_while_next_one_comes_whole() {
    let title = "tttttttttt uuuuuuuuuu vvvvvvvvvv";
    let page = page_of(vec![table_under_title_over_three_columns(title)]);
    assert_eq!(
        shown_words(&scrolled_by(&page, &[])),
        [
            "t 130-180",
            "u 185-235",
            "v 240-275",
            "a 130-190",
            "b 195-255",
            "c 260-275",
            "\u{203a} 279-286",
        ]
    );
    assert_eq!(
        shown_words(&scrolled_by(&page, &[to_right(1)])),
        [
            "t 125-135",
            "u 140-190",
            "v 195-245",
            "a 125-145",
            "b 150-210",
            "c 215-275",
            "\u{2039} 114-121",
            "\u{203a} 279-286",
        ]
    );
}

#[test]
fn table_scrolls_to_title_over_empty_table_column_whole() {
    let words = |text: &str| cell_with(paragraph(text, None));
    let empty = TableCell {
        padding: Sides::all(Length::Pixels(Pixels(10.0))),
        ..TableCell::default()
    };
    let page = page_of(vec![table_with_cells(vec![
        vec![
            words("a"),
            words("b"),
            over_columns(2, words(&long_word("t"))),
        ],
        vec![
            words(&long_word("c")),
            words(&long_word("d")),
            words("e"),
            empty,
        ],
    ])]);
    let title = Scroll::ToShow(characters_of(&page, "t"));
    assert_eq!(
        shown_words(&scrolled_by(&page, &[title])),
        [
            "b 145-150",
            "t 210-270",
            "c 125-140",
            "d 145-205",
            "e 210-215",
            "\u{2039} 114-121",
        ]
    );
}

#[test]
fn table_scrolls_to_word_itself_in_spanning_cell_wider_than_column() {
    let page = page_of(vec![table_under_title_over_three_columns(
        "tttttttttt uuuuuuuuuu vvvvvvvvvv",
    )]);
    let shown_after_search_for = |first_letter: &str| {
        let characters = characters_of(&page, first_letter);
        let shown = scrolled_by(&page, &[Scroll::ToShow(characters)]);
        let word = line_and_word(&shown, first_letter).1;
        (word.left.0, (word.left + word.width).0)
    };
    assert_eq!(shown_after_search_for("u"), (185.0, 235.0));
    assert_eq!(shown_after_search_for("v"), (225.0, 275.0));
}

#[test]
fn previous_table_column_comes_whole_until_table_stops_at_its_start() {
    let page = page_of(vec![table_with_long_words(&[FOUR_WORDS])]);
    let after =
        |times: usize| shown_words(&scrolled_by(&page, &[right_by(1000.0), to_left(times)]));
    assert_eq!(
        after(1),
        [
            "b 125-185",
            "c 190-250",
            "d 255-275",
            "\u{2039} 114-121",
            "\u{203a} 279-286",
        ]
    );
    let at_start = shown_words(&scrolled_by(&page, &[]));
    assert_eq!(after(2), at_start);
    assert_eq!(after(3), at_start);
}

#[test]
fn table_column_cut_by_few_pixels_moves_just_that_far() {
    let page = page_of(vec![table_with_long_words(&[FOUR_WORDS])]);
    let next = scrolled_by(&page, &[right_by(42.0), to_right(1)]);
    assert_eq!(line_and_word(&next, "c").1.left, Pixels(215.0));
    let previous = scrolled_by(&page, &[right_by(73.0), to_left(1)]);
    assert_eq!(line_and_word(&previous, "b").1.left, Pixels(125.0));
}

#[test]
fn table_moves_as_far_as_wheel_turns_and_stops_at_its_ends() {
    let page = page_of(vec![table_with_long_words(&[FOUR_WORDS])]);
    let left_after = |scrolls: &[Scroll]| line_and_word(&scrolled_by(&page, scrolls), "a").1.left;
    assert_eq!(left_after(&[right_by(33.0)]), Pixels(97.0));
    assert_eq!(
        left_after(&[right_by(33.0), right_by(-20.0)]),
        Pixels(117.0)
    );
    assert_eq!(
        left_after(&[right_by(500.0), right_by(-20.0)]),
        Pixels(35.0)
    );
    assert_eq!(
        left_after(&[right_by(33.0), right_by(-500.0)]),
        Pixels(130.0)
    );
}

#[test]
fn table_column_wider_than_column_is_passed_in_steps_no_longer_than_column() {
    let very_long_word = "a".repeat(80);
    let page = page_of(vec![table_of(vec![vec![
        paragraph(&very_long_word, None),
        paragraph(&long_word("b"), None),
    ]])]);
    let offset_after =
        |scrolls: &[Scroll]| 130.0 - line_and_word(&scrolled_by(&page, scrolls), "a").1.left.0;
    let forward: Vec<f32> = (0..5)
        .map(|times| offset_after(&[to_right(times)]))
        .collect();
    assert_eq!(forward, [0.0, 150.0, 255.0, 325.0, 325.0]);
    let back: Vec<f32> = (0..5)
        .map(|times| offset_after(&[right_by(1000.0), to_left(times)]))
        .collect();
    assert_eq!(back, [325.0, 255.0, 105.0, 0.0, 0.0]);
}

#[test]
fn word_wider_than_column_breaks_at_syllable_in_table_too() {
    let narrow_column = Column {
        width: Pixels(100.0),
        ..COLUMN
    };
    let row = vec![
        paragraph("Antidisestablishmentarianism", None),
        paragraph("Gull", None),
    ];
    let page = page_in(narrow_column, Some("en"), vec![table_of(vec![row])]);
    let (_, first_part) = line_and_word(&page, "Anti");
    assert!(first_part.text.ends_with('-'));
    assert!(first_part.width <= narrow_column.width);
    let (_, gull) = line_and_word(&page, "Gull");
    assert!(gull.left <= Pixels(150.0) + narrow_column.width + COLUMN.text_size);
}

#[test]
fn table_scrolls_to_characters_only_as_far_as_their_table_column_needs() {
    let page = page_of(vec![table_with_long_words(&[FOUR_WORDS])]);
    let to = |letter: &str| Scroll::ToShow(characters_of(&page, letter));
    let left_after = |scrolls: &[Scroll]| line_and_word(&scrolled_by(&page, scrolls), "a").1.left;
    assert_eq!(left_after(&[to("b")]), Pixels(130.0));
    assert_eq!(left_after(&[to("c")]), Pixels(85.0));
    assert_eq!(left_after(&[to("d")]), Pixels(15.0));
    assert_eq!(left_after(&[to("d"), to("c")]), Pixels(15.0));
    assert_eq!(left_after(&[to("d"), to("b")]), Pixels(60.0));
    let on_no_line = Scroll::ToShow(CharacterCount(900)..CharacterCount(901));
    assert_eq!(left_after(&[to("d"), on_no_line]), Pixels(15.0));
}

#[test]
fn table_scrolls_to_word_itself_in_table_column_wider_than_column() {
    let very_long_word = "a".repeat(80);
    let words = format!(
        "{very_long_word} {} {}",
        long_word("b").repeat(3),
        long_word("c")
    );
    let page = page_of(vec![table_of(vec![vec![paragraph(&words, None)]])]);
    let to_c = Scroll::ToShow(characters_of(&page, "c"));
    let shown = scrolled_by(&page, &[to_c]);
    let (_, word) = line_and_word(&shown, "c");
    assert_eq!(word.left + word.width, COLUMN_LANE.right);
}

#[test]
fn tables_on_one_page_move_together_each_until_its_own_end() {
    let page = page_of(vec![
        table_with_long_words(&[FOUR_WORDS]),
        paragraph("Between", None),
        table_with_long_words(&["e f g"]),
    ]);
    let left_of = |times: usize, letter: &str| {
        let shown = scrolled_by(&page, &[to_right(times)]);
        line_and_word(&shown, letter).1.left
    };
    assert_eq!(
        (left_of(1, "a"), left_of(1, "e")),
        (Pixels(85.0), Pixels(80.0))
    );
    assert_eq!(
        (left_of(2, "a"), left_of(2, "e")),
        (Pixels(15.0), Pixels(80.0))
    );
    assert_eq!(left_of(2, "B"), COLUMN_LANE.left);
}

#[test]
fn position_holds_after_text_size_change_and_table_stops_at_its_end() {
    let blocks = || vec![table_with_long_words(&[FOUR_WORDS])];
    let page = page_of(blocks());
    let mut positions = Positions::default();
    positions.scroll(&page, &right_by(50.0));
    let twice_as_large = page_in(
        Column {
            text_size: COLUMN.text_size * 2.0,
            ..COLUMN
        },
        None,
        blocks(),
    );
    let shown = positions.scrolled(&twice_as_large).unwrap();
    assert_eq!(line_and_word(&shown, "a").1.left, Pixels(30.0));
    let in_wider_column = page_in(
        Column {
            width: Pixels(250.0),
            ..COLUMN
        },
        None,
        blocks(),
    );
    let shown = positions.scrolled(&in_wider_column).unwrap();
    let (_, last_word) = line_and_word(&shown, "d");
    assert_eq!(last_word.left + last_word.width, Pixels(320.0));
}

#[test]
fn position_holds_only_while_its_table_is_on_page() {
    let page = page_of(vec![
        paragraph("Before", None),
        table_with_long_words(&[FOUR_WORDS]),
    ]);
    let mut positions = Positions::default();
    positions.scroll(&page, &to_right(1));
    let table_start = characters_of(&page, "a").start;
    let table_end = characters_of(&page, "d").end;
    let at_start = Positions::default().scrolled(&page);
    let scrolled = positions.scrolled(&page);
    assert_ne!(scrolled, at_start);
    let page_holding = |runs: &[Range<CharacterCount>]| Page {
        characters: runs.to_vec(),
        ..Page::default()
    };
    let chapter_start = CharacterCount(0);
    let chapter_end = CharacterCount(usize::MAX);
    let third_cell_start = characters_of(&page, "c").start;
    positions.keep_those_on(&page_holding(&[third_cell_start..chapter_end]));
    positions.keep_those_on(&page_holding(&[
        chapter_start..table_start,
        third_cell_start..table_end,
    ]));
    assert_eq!(positions.scrolled(&page), scrolled);
    let mut after_page_before = positions.clone();
    after_page_before.keep_those_on(&page_holding(&[chapter_start..table_start]));
    assert_eq!(after_page_before.scrolled(&page), at_start);
    positions.keep_those_on(&page_holding(&[
        chapter_start..table_start,
        table_end..chapter_end,
    ]));
    assert_eq!(positions.scrolled(&page), at_start);
}

#[test]
fn list_marker_stays_beside_scrolled_table_and_arrow_stands_past_it() {
    let list = Block {
        style: BlockStyle {
            padding: Sides {
                left: Length::Pixels(Pixels(40.0)),
                ..Sides::all(Length::ZERO)
            },
            ..BlockStyle::default()
        },
        inside: Inside::Blocks(vec![block(Inside::ListItem(ListItem {
            outside_marker: Some(Marker::Text(span("\u{2022} ", None))),
            blocks: vec![table_with_long_words(&["a b c"])],
        }))]),
    };
    let page = page_of(vec![list]);
    let marker_at_start = "\u{2022} 155-160";
    assert_eq!(
        shown_words(&scrolled_by(&page, &[])),
        [
            "a 170-230",
            marker_at_start,
            "b 235-275",
            "\u{203a} 279-286"
        ]
    );
    let shown = scrolled_by(&page, &[to_right(1)]);
    assert_eq!(
        shown_words(&shown),
        [
            "a 165-210",
            marker_at_start,
            "b 215-275",
            "\u{2039} 144-151",
            "\u{203a} 279-286",
        ]
    );
    assert_eq!(
        line_and_word(&shown, "\u{2022}").0.baseline,
        line_and_word(&shown, "a").0.baseline
    );
}

#[test]
fn table_in_cell_moves_with_table_around_it() {
    let page = page_of(vec![table_of(vec![vec![
        table_with_long_words(&["a b c"]),
        paragraph(&long_word("d"), None),
    ]])]);
    assert_eq!(
        shown_words(&scrolled_by(&page, &[right_by(1000.0)])),
        ["b 125-135", "c 140-200", "d 210-270", "\u{2039} 114-121"]
    );
}

#[test]
fn horizontal_rule_in_cell_moves_with_its_table_column() {
    let rule = Block {
        style: BlockStyle {
            decoration: Decoration {
                border: Sides::all(SOLID_BORDER),
                ..Decoration::default()
            },
            ..BlockStyle::default()
        },
        inside: Inside::Blocks(Vec::new()),
    };
    let under_rule = |letter: &str| {
        block(Inside::Blocks(vec![
            rule.clone(),
            paragraph(&long_word(letter), None),
        ]))
    };
    let page = page_of(vec![table_of(vec![
        FOUR_WORDS.split(' ').map(under_rule).collect(),
    ])]);
    let edges_after = |scroll: Scroll| -> Vec<(f32, f32)> {
        scrolled_by(&page, &[scroll])
            .borders
            .iter()
            .filter(|border| border.side == Side::Top)
            .map(|border| (border.left.0, (border.left + border.width).0))
            .collect()
    };
    assert_eq!(
        edges_after(right_by(0.0)),
        [(130.0, 190.0), (195.0, 255.0), (260.0, 320.0)]
    );
    assert_eq!(
        edges_after(right_by(1000.0)),
        [(80.0, 140.0), (145.0, 205.0), (210.0, 270.0)]
    );
}

#[test]
fn link_is_on_page_only_while_some_part_shows() {
    let mut cells = cells_with_long_words("a b c");
    cells.push(paragraph(&long_word("d"), Some(LINK)));
    let page = page_of(vec![table_of(vec![cells])]);
    let hidden = scrolled_by(&page, &[]);
    assert!(hidden.links.is_empty());
    let half_shown = scrolled_by(&page, &[right_by(90.0)]);
    assert_eq!(half_shown.links.len(), 1);
    let (line, _) = line_and_word(&half_shown, "d");
    let target_at =
        |left: f32| link_at(&half_shown, Pixels(left), line.top).map(|link| &link.target);
    assert_eq!(target_at(270.0), Some(&LINK_TARGET));
    assert_eq!(target_at(280.0), None);
}

#[test]
fn link_with_hidden_end_has_its_label_past_edge_and_past_arrow_on_its_line() {
    let row_with_link = |letters: &str| {
        let mut cells = cells_with_long_words(letters);
        cells[2] = paragraph(&long_word("c"), Some(LINK));
        cells
    };
    let on_first_line = page_of(vec![table_of(vec![row_with_link(FOUR_WORDS)])]);
    let shown = scrolled_by(&on_first_line, &[]);
    let (_, arrow) = line_and_word(&shown, "\u{203a}");
    assert_eq!(
        label_side(&shown),
        LabelSide::Right(arrow.left + arrow.width)
    );
    let on_second_line = page_of(vec![table_of(vec![
        cells_with_long_words("e f g h"),
        row_with_link(FOUR_WORDS),
    ])]);
    let shown = scrolled_by(&on_second_line, &[]);
    assert_eq!(label_side(&shown), LabelSide::Right(COLUMN_LANE.right));
    let shown = scrolled_by(&on_second_line, &[right_by(1000.0)]);
    let (_, link_word) = line_and_word(&shown, "c");
    assert_eq!(
        label_side(&shown),
        LabelSide::Right(link_word.left + link_word.width)
    );
}

#[test]
fn link_whose_last_line_is_hidden_at_left_has_its_label_outside_left_edge() {
    let two_lines = format!("{} b", long_word("a"));
    let mut cells = vec![paragraph(&two_lines, Some(LINK))];
    cells.extend(cells_with_long_words("c d e"));
    let page = page_of(vec![table_of(vec![cells])]);
    let shown = scrolled_by(&page, &[right_by(30.0)]);
    assert_eq!(label_side(&shown), LabelSide::Left(COLUMN_LANE.left));
}

#[test]
fn highlight_covers_only_what_shows() {
    let page = page_of(vec![table_with_long_words(&[FOUR_WORDS])]);
    let shown = scrolled_by(&page, &[to_right(1)]);
    let whole_table = CharacterCount(0)..CharacterCount(4 * LETTERS_IN_WORD);
    for height in [Height::Letters, Height::Line] {
        let edges: Vec<(f32, f32)> =
            highlights_of(&shown, &whole_table, height, &FixedWidthMeasurer)
                .iter()
                .map(|highlight| (highlight.left.0, highlight.right().0))
                .collect();
        assert_eq!(edges, [(125.0, 145.0), (150.0, 210.0), (215.0, 275.0)]);
    }
}

#[test]
fn mouse_finds_only_words_that_show() {
    let page = page_of(vec![table_with_long_words(&[FOUR_WORDS])]);
    let shown = scrolled_by(&page, &[to_right(1)]);
    let (line, first_word) = line_and_word(&shown, "a");
    let word_at = |left: f32| shown.word_at(Pixels(left), line.top);
    assert_eq!(word_at(130.0), Some(first_word));
    assert_eq!(word_at(120.0), None);
    assert_eq!(word_at(280.0), None);
    let nearest_to = |left: f32| {
        let point = shown.word_point_nearest_to(Pixels(left), line.top).unwrap();
        (point.word.text.chars().next().unwrap(), point.left.0)
    };
    assert_eq!(nearest_to(0.0), ('a', 125.0));
    assert_eq!(nearest_to(400.0), ('c', 275.0));
}

#[test]
fn shown_cell_lanes_reach_column_edges() {
    let page = page_of(vec![table_with_long_words(&[FOUR_WORDS])]);
    let shown = scrolled_by(&page, &[to_right(1)]);
    let lane_of = |letter: &str| line_and_word(&shown, letter).0.lane;
    let lane = |left: f32, right: f32| Lane {
        left: Pixels(left),
        right: Pixels(right),
    };
    assert_eq!(lane_of("a"), lane(125.0, 147.5));
    assert_eq!(lane_of("b"), lane(147.5, 212.5));
    assert_eq!(lane_of("c"), lane(212.5, 275.0));
    let hidden_lane = lane_of("d");
    assert!(!hidden_lane.holds(COLUMN_LANE.left));
    assert!(!hidden_lane.holds(COLUMN_LANE.right));
}

#[test]
fn cell_whose_words_are_hidden_keeps_its_lane_while_its_table_column_shows() {
    let mut second_row = vec![paragraph("Z", None)];
    second_row.extend(cells_with_long_words("f g h"));
    let first_row = cells_with_long_words(FOUR_WORDS);
    let page = page_of(vec![table_of(vec![first_row, second_row])]);
    let shown = scrolled_by(&page, &[right_by(30.0)]);
    let (line, word) = line_and_word(&shown, "Z");
    assert!(!line.shows(word.edges()));
    assert_eq!(line.lane, line_and_word(&shown, "a").0.lane);
}

fn with_lines_and_grounds(
    mut table_block: Block,
    border_model: BorderModel,
    line_width: f32,
) -> Block {
    let decoration = Decoration {
        border: Sides::all(Border {
            width: Size::Pixels(Pixels(line_width)),
            ..SOLID_BORDER
        }),
        has_ground: true,
        painted_pictures: None,
    };
    if let Inside::Table(table) = &mut table_block.inside {
        table.border_model = border_model;
        for row in table.bodies.iter_mut().flat_map(|group| &mut group.rows) {
            for cell in &mut row.cells {
                cell.decoration = decoration;
            }
        }
    }
    table_block
}

fn upright_lines(page: &Page) -> Vec<(f32, f32)> {
    page.borders
        .iter()
        .filter(|border| matches!(border.side, Side::Left | Side::Right))
        .map(|border| {
            assert_eq!(border.cut(), Cut::NOWHERE);
            (border.left.0, (border.left + border.width).0)
        })
        .collect()
}

#[test]
fn line_between_hidden_and_shown_table_column_stands_at_edge() {
    let page = page_of(vec![with_lines_and_grounds(
        table_with_long_words(&[FOUR_WORDS]),
        BorderModel::Collapsing,
        2.0,
    )]);
    let lines_after = |scrolls: &[Scroll]| upright_lines(&scrolled_by(&page, scrolls));
    assert_eq!(
        lines_after(&[]),
        [(125.0, 127.0), (187.0, 189.0), (249.0, 251.0)]
    );
    assert_eq!(
        lines_after(&[to_right(1)]),
        [(149.0, 151.0), (211.0, 213.0), (273.0, 275.0)]
    );
    assert_eq!(
        lines_after(&[right_by(1000.0), to_left(1)]),
        [(125.0, 127.0), (187.0, 189.0), (249.0, 251.0)]
    );
}

#[test]
fn lines_and_grounds_move_with_their_table_columns_and_are_cut_at_edge() {
    let framed = Block {
        style: BlockStyle {
            decoration: Decoration {
                border: Sides::all(SOLID_BORDER),
                ..Decoration::default()
            },
            ..BlockStyle::default()
        },
        ..with_lines_and_grounds(
            table_with_long_words(&[FOUR_WORDS]),
            BorderModel::Separated {
                space_between_columns: Size::Pixels(Pixels(4.0)),
                space_between_rows: Size::ZERO,
            },
            1.0,
        )
    };
    let page = page_of(vec![framed]);
    let shown_grounds = |page: &Page| -> Vec<(f32, f32)> {
        page.grounds
            .iter()
            .map(|ground| {
                let edges = (ground.left, ground.left + ground.width);
                let (left, right) = ground.cut().shown_part_of(edges).unwrap();
                (left.0, right.0)
            })
            .collect()
    };
    let at_start = scrolled_by(&page, &[]);
    assert_eq!(
        upright_lines(&at_start),
        [
            (125.0, 126.0),
            (130.0, 131.0),
            (191.0, 192.0),
            (196.0, 197.0),
            (257.0, 258.0),
            (262.0, 263.0),
        ]
    );
    assert_eq!(
        shown_grounds(&at_start),
        [(130.0, 192.0), (196.0, 258.0), (262.0, 275.0)]
    );
    let at_end = scrolled_by(&page, &[right_by(1000.0)]);
    assert_eq!(
        upright_lines(&at_end),
        [
            (274.0, 275.0),
            (137.0, 138.0),
            (142.0, 143.0),
            (203.0, 204.0),
            (208.0, 209.0),
            (269.0, 270.0),
        ]
    );
    assert_eq!(
        shown_grounds(&at_end),
        [(125.0, 138.0), (142.0, 204.0), (208.0, 270.0)]
    );
}

#[test]
fn table_beside_one_that_scrolls_keeps_its_borders_and_grounds_in_place() {
    let page = page_of(vec![
        with_lines_and_grounds(
            table_with_long_words(&["e f"]),
            BorderModel::Collapsing,
            2.0,
        ),
        table_with_long_words(&[FOUR_WORDS]),
    ]);
    let scrolled = scrolled_by(&page, &[right_by(1000.0)]);
    assert_eq!(scrolled.borders, page.borders);
    assert_eq!(scrolled.grounds, page.grounds);
}

#[test]
fn cut_of_table_moves_with_page_and_shrinks_in_small_drawing() {
    let page = scrolled_by(&page_of(vec![table_with_long_words(&[FOUR_WORDS])]), &[]);
    let (line, _) = line_and_word(&page, "a");
    assert_ne!(line.cut(), Cut::NOWHERE);
    let small = page.small_drawing(0.5).moved_by(Pixels(30.0), Pixels(8.0));
    assert_eq!(
        line_and_word(&small, "a").0.cut(),
        Cut {
            left: line.cut().left * 0.5 + Pixels(30.0),
            right: line.cut().right * 0.5 + Pixels(30.0),
        }
    );
    assert_eq!(shown_words(&small).len(), shown_words(&page).len());
}
