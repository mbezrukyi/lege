use content::{
    Alignment, Block, BlockStyle, CharacterCount, Description, Inside, Length, Marker, Picture,
    PictureFile, PictureHref, PictureSize, PictureStyle, Sides, TextDirectionSource, WhiteSpace,
};

use super::{
    bulleted, cell_holding, drawn_with_word_positions, em, holding, lines_with, list, over_columns,
    pages_in_tall_window, picture_of, plain, px, span, table, table_with_cells, text, word,
};
use crate::hebrew_letters::{from_capitals, to_capitals};
use crate::pages::{Lane, Word};
use crate::{FixedWidthMeasurer, Pixels, TextDirection, TextStyle};

const AUTO_AT_LEFT: Sides<Length> = Sides {
    top: Length::ZERO,
    right: Length::ZERO,
    bottom: Length::ZERO,
    left: Length::Auto,
};
const AUTO_AT_BOTH_SIDES: Sides<Length> = Sides {
    right: Length::Auto,
    ..AUTO_AT_LEFT
};

fn from_right() -> BlockStyle {
    BlockStyle {
        text_direction: TextDirection::RightToLeft,
        ..BlockStyle::default()
    }
}

fn hebrew(style: BlockStyle, words: &str) -> Block {
    lines_with(style, vec![text(&from_capitals(words))])
}

fn with_style(style: BlockStyle, block: Block) -> Block {
    Block { style, ..block }
}

fn list_from_right(markers: impl Fn(usize) -> Marker, items: Vec<Vec<Block>>) -> Block {
    let Inside::Blocks(items) = list(markers, items).inside else {
        panic!("list holds no items");
    };
    holding(
        BlockStyle {
            padding: Sides {
                right: px(40.0),
                ..Sides::all(Length::ZERO)
            },
            ..from_right()
        },
        items
            .into_iter()
            .map(|item| with_style(from_right(), item))
            .collect(),
    )
}

fn shown(blocks: Vec<Block>) -> Vec<String> {
    to_capitals(&drawn_with_word_positions(blocks))
        .lines()
        .map(|line| {
            line["top ".len()..]
                .trim_start()
                .split_once("  ")
                .unwrap()
                .1
                .to_string()
        })
        .collect()
}

#[test]
fn paragraph_from_right_to_left_starts_at_right_with_indent_there() {
    let style = BlockStyle {
        text_indent: em(2.0),
        ..from_right()
    };
    let sentence = "ABCDEF GHIJ KLMNO PQRS TUVW harbour wall ABCDE FGH IJKL.";
    assert_eq!(
        shown(vec![hebrew(style, sentence)]),
        [
            "PQRS@145 KLMNO@170 GHIJ@200 ABCDEF@225",
            "FGH@140 ABCDE@160 harbour@190 wall@230 TUVW@255",
            "IJKL.@250",
        ]
    );
}

#[test]
fn hebrew_words_in_block_from_left_to_right_start_at_left() {
    assert_eq!(
        shown(vec![hebrew(BlockStyle::default(), "ABC DEF, GHI.")]),
        ["GHI@125 DEF,@145 ABC@170 .@185"]
    );
}

#[test]
fn start_and_end_follow_direction_and_left_and_right_do_not() {
    let shown_with = |alignment: Alignment| {
        let style = BlockStyle {
            alignment,
            ..from_right()
        };
        shown(vec![hebrew(style, "ABCD")]).remove(0)
    };
    assert_eq!(shown_with(Alignment::Start), "ABCD@255");
    assert_eq!(shown_with(Alignment::End), "ABCD@125");
    assert_eq!(shown_with(Alignment::Left), "ABCD@125");
    assert_eq!(shown_with(Alignment::Right), "ABCD@255");
    assert_eq!(shown_with(Alignment::Centred), "ABCD@190");
}

#[test]
fn kept_line_starts_on_side_that_its_first_letter_gives() {
    let style = BlockStyle {
        text_direction_source: TextDirectionSource::FirstLetter,
        white_space: WhiteSpace::Kept,
        ..BlockStyle::default()
    };
    assert_eq!(
        shown(vec![hebrew(style, "abc\nABC\n12\nab")]),
        ["abc@125", "ABC@260", "12@265", "ab@125"]
    );
}

#[test]
fn spaces_at_line_end_stand_on_side_where_block_direction_ends() {
    let style = BlockStyle {
        white_space: WhiteSpace::Kept,
        ..BlockStyle::default()
    };
    let lines = shown(vec![hebrew(style, "ABCDEFGHIJ KLMNOPQRST   ABCDEFGHIJ")]);
    assert_eq!(lines[0], "KLMNOPQRST@125  @175 ABCDEFGHIJ@180    @230");
}

#[test]
fn item_from_right_to_left_has_its_marker_at_right() {
    let items = || {
        vec![
            vec![hebrew(from_right(), "ABC DEF")],
            vec![list_from_right(
                |_| Marker::Text(span("\u{2022} ")),
                vec![vec![hebrew(from_right(), "GHI")]],
            )],
        ]
    };
    assert_eq!(
        shown(vec![list_from_right(
            |number| Marker::Text(span(&format!("{number}. "))),
            items()
        )]),
        [
            "DEF@200 ABC@220 .@240 1@245",
            "GHI@180 \u{2022}@200 .@240 2@245",
        ]
    );
}

#[test]
fn picture_marker_from_right_to_left_starts_one_space_after_item() {
    let file = PictureFile {
        href: PictureHref("star.png".to_string()),
        size: PictureSize {
            width: 8,
            height: 8,
        },
    };
    let pages = pages_in_tall_window(vec![list_from_right(
        |_| Marker::Picture(file.clone()),
        vec![vec![hebrew(from_right(), "ABC")]],
    )]);
    let line = &pages[0].lines[0];
    assert_eq!(line.pictures[0].left, Pixels(240.0));
    assert_eq!(line.pictures[0].top, line.baseline - Pixels(8.0));
}

#[test]
fn list_from_left_to_right_keeps_marker_at_left_beside_hebrew_words() {
    assert_eq!(
        shown(vec![bulleted(vec![vec![hebrew(
            BlockStyle::default(),
            "ABC DEF"
        )]])]),
        ["\u{2022}@155 DEF@165 ABC@185"]
    );
}

#[test]
fn table_from_right_to_left_has_its_first_column_at_right() {
    let rows: &[&[&str]] = &[&["one", "three", "x"], &["a", "b", "c"]];
    assert_eq!(
        shown(vec![with_style(from_right(), table(rows))]),
        ["one@185", "three@150", "x@135", "a@185", "b@150", "c@135"]
    );
}

#[test]
fn table_stands_where_its_auto_margins_push_it() {
    let shown_with = |margin: Sides<Length>, text_direction: TextDirection| {
        let style = BlockStyle {
            margin,
            text_direction,
            ..BlockStyle::default()
        };
        shown(vec![with_style(style, table(&[&["one", "three", "x"]]))])
    };
    assert_eq!(
        shown_with(AUTO_AT_LEFT, TextDirection::RightToLeft),
        ["one@250", "three@215", "x@200"]
    );
    assert_eq!(
        shown_with(AUTO_AT_BOTH_SIDES, TextDirection::LeftToRight),
        ["one@167.5", "three@192.5", "x@227.5"]
    );
}

#[test]
fn cell_over_two_columns_from_right_to_left_covers_first_two_from_right() {
    let cells = |texts: &[&str]| {
        texts
            .iter()
            .map(|text| cell_holding(vec![plain(text)]))
            .collect::<Vec<_>>()
    };
    let mut first_row = cells(&["ab", "c"]);
    first_row[0] = over_columns(2, first_row[0].clone());
    let block = table_with_cells(vec![first_row, cells(&["d", "e", "f"])]);
    assert_eq!(
        shown(vec![with_style(from_right(), block)]),
        ["ab@150", "c@135", "d@165", "e@150", "f@135"]
    );
}

#[test]
fn last_cell_lane_from_right_to_left_reaches_column_left() {
    let rows: &[&[&str]] = &[&["one", "three", "x"], &["a", "b"]];
    let pages = pages_in_tall_window(vec![with_style(from_right(), table(rows))]);
    let lanes: Vec<Lane> = pages[0].lines.iter().map(|line| line.lane).collect();
    let lane = |left: f32, right: f32| Lane {
        left: Pixels(left),
        right: Pixels(right),
    };
    assert_eq!(
        lanes,
        [
            lane(180.0, 275.0),
            lane(145.0, 180.0),
            lane(125.0, 145.0),
            lane(180.0, 275.0),
            lane(125.0, 180.0),
        ]
    );
}

#[test]
fn picture_description_runs_in_its_own_direction() {
    let shown_with = |text_direction: TextDirection| {
        let description = from_capitals("ABCDEFGHIJ KLMNOPQRST UVWXY AB.");
        shown(vec![Block {
            style: BlockStyle::default(),
            inside: Inside::Picture(Picture {
                file: None,
                description: Description::Words(description),
                style: PictureStyle {
                    text_direction,
                    ..PictureStyle::default()
                },
                ..picture_of(10, 10)
            }),
        }])
    };
    assert_eq!(
        shown_with(TextDirection::RightToLeft),
        ["UVWXY@140 KLMNOPQRST@170 ABCDEFGHIJ@225", "AB.@260"]
    );
    assert_eq!(
        shown_with(TextDirection::LeftToRight),
        ["UVWXY@125 KLMNOPQRST@155 ABCDEFGHIJ@210", "AB@125 .@135"]
    );
}

#[test]
fn character_at_point_is_counted_from_right_in_word_from_right_to_left() {
    let word = word(100.0, "ABCD", 4);
    let word = Word {
        style: TextStyle {
            text_direction: TextDirection::RightToLeft,
            ..word.style
        },
        ..word
    };
    let at = |left: f32| word.character_at(Pixels(left), &FixedWidthMeasurer);
    assert_eq!(at(119.0), Some(CharacterCount(4)));
    assert_eq!(at(109.0), Some(CharacterCount(6)));
    assert_eq!(at(900.0), Some(CharacterCount(4)));
    assert_eq!(at(0.0), Some(CharacterCount(7)));
}
