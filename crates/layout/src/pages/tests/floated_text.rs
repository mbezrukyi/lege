use content::TextSide::{self, Left, Right};
use content::{
    Block, BlockStyle, Clear, Font, Inline, Inside, Length, LineHeight, Sides, Size, Span,
};

use super::floated_pictures::{
    clearing, cuttable, floating, lines, paragraphs_above, shown, shown_on, shown_on_pages,
};
use super::{
    COLUMN, DIMENSIONS, SENTENCE, em, english, holding, horizontal_rule, lines_with, plain, px,
    span, table, text,
};
use crate::pages::lay_out;
use crate::{FixedWidthMeasurer, TextSizes};

fn floated_words(style: BlockStyle, words: &str) -> Inline {
    let words = Inline::Text(Span {
        font: style.font,
        line_height: style.line_height,
        ..span(words)
    });
    Inline::Floated(Box::new(lines_with(style, vec![words])))
}

fn letter(size: f32, line_height: f32) -> Inline {
    let style = BlockStyle {
        font: Font {
            size: Size::TextSizes(TextSizes(size)),
            ..Font::default()
        },
        line_height: LineHeight::Factor(line_height),
        ..floating(Left)
    };
    floated_words(style, "T")
}

fn note(side: TextSide, words: &str) -> Block {
    let style = BlockStyle {
        width: px(60.0),
        ..floating(side)
    };
    holding(style, vec![plain(words)])
}

fn empty_box(width: Length, height: Length) -> Inline {
    Inline::Floated(Box::new(Block {
        style: BlockStyle {
            width,
            height,
            ..floating(Left)
        },
        inside: Inside::Blocks(Vec::new()),
    }))
}

#[test]
fn large_first_letter_keeps_size_line_height_and_margin_that_book_gives() {
    let style = BlockStyle {
        font: Font {
            size: Size::TextSizes(TextSizes(3.0)),
            ..Font::default()
        },
        line_height: LineHeight::Factor(1.0),
        margin: Sides {
            top: px(-4.0),
            right: px(5.0),
            ..Sides::all(Length::ZERO)
        },
        ..floating(Left)
    };
    assert_eq!(
        shown(vec![lines(vec![
            floated_words(style, "T"),
            text(&SENTENCE[1..]),
        ])]),
        [
            "0,-4 T",
            "20,0 he gulls walked along the",
            "20,20 harbour wall as if they",
            "0,40 owned it.",
        ]
    );
}

#[test]
fn floated_text_is_as_wide_as_book_says_and_else_as_its_words_need_in_its_room() {
    let with_width = |width: Length, words: &str| {
        let style = BlockStyle {
            width,
            ..floating(Right)
        };
        shown(vec![lines(vec![floated_words(style, words), text("Sea")])])
    };
    assert_eq!(
        with_width(Length::Percent(0.4), "one two three four"),
        ["90,0 one two", "90,20 three four", "0,0 Sea"]
    );
    assert_eq!(
        with_width(Length::Auto, "one two"),
        ["115,0 one two", "0,0 Sea"]
    );
    assert_eq!(
        with_width(Length::Auto, "The gulls walked along the wall"),
        ["0,0 The gulls walked along the", "0,20 wall", "0,40 Sea"]
    );
}

#[test]
fn number_stands_at_left_beside_its_note() {
    let number = BlockStyle {
        width: px(20.0),
        margin: Sides {
            left: px(-20.0),
            ..Sides::all(Length::ZERO)
        },
        ..floating(Left)
    };
    let note = BlockStyle {
        margin: Sides {
            left: px(20.0),
            ..Sides::all(Length::ZERO)
        },
        ..BlockStyle::default()
    };
    assert_eq!(
        shown(vec![lines_with(
            note,
            vec![
                floated_words(number, "1."),
                text(" The gulls walked along the wall.")
            ]
        )]),
        ["0,0 1.", "20,0 The gulls walked along the", "20,20 wall.",]
    );
}

#[test]
fn box_with_no_words_takes_room_that_book_gives_it() {
    let beside = |width: Length, height: Length| {
        shown(vec![lines(vec![
            empty_box(width, height),
            text("The gulls walked along the wall."),
        ])])
    };
    assert_eq!(
        beside(px(40.0), px(10.0)),
        ["40,0 The gulls walked along", "0,20 the wall."]
    );
    let beside_nothing = ["0,0 The gulls walked along the", "0,20 wall."];
    assert_eq!(beside(px(40.0), Length::Auto), beside_nothing);
    assert_eq!(beside(Length::Auto, px(10.0)), beside_nothing);
}

#[test]
fn box_with_no_width_or_no_height_narrows_no_line() {
    let inset = BlockStyle {
        margin: Sides {
            left: px(20.0),
            ..Sides::all(Length::ZERO)
        },
        ..BlockStyle::default()
    };
    assert_eq!(
        shown(vec![
            lines_with(inset, vec![empty_box(Length::Auto, px(40.0)), text("Fog")]),
            plain("Sea"),
        ]),
        ["20,0 Fog", "0,20 Sea"]
    );
    let below_other_box = Inline::Floated(Box::new(Block {
        style: BlockStyle {
            width: px(60.0),
            clear: Clear::Left,
            ..floating(Left)
        },
        inside: Inside::Blocks(Vec::new()),
    }));
    assert_eq!(
        shown(vec![lines(vec![
            empty_box(px(40.0), px(30.0)),
            below_other_box,
            text("The gulls walked along the wall."),
        ])]),
        ["40,0 The gulls walked along", "40,20 the wall."]
    );
}

#[test]
fn number_that_takes_no_room_stands_beside_box_wider_than_column() {
    let beside_box_at = |side: TextSide| {
        let outside = px(-20.0);
        let margin = match side {
            Left => Sides {
                left: outside,
                ..Sides::all(Length::ZERO)
            },
            Right => Sides {
                right: outside,
                ..Sides::all(Length::ZERO)
            },
        };
        let number = BlockStyle {
            width: px(20.0),
            margin,
            ..floating(side)
        };
        let wide_box = Inline::Floated(Box::new(Block {
            style: BlockStyle {
                width: px(160.0),
                height: px(20.0),
                ..floating(side)
            },
            inside: Inside::Blocks(Vec::new()),
        }));
        shown(vec![lines(vec![
            wide_box,
            floated_words(number, "1."),
            text("Fog"),
        ])])
    };
    assert_eq!(beside_box_at(Left), ["140,0 1.", "0,20 Fog"]);
    assert_eq!(beside_box_at(Right), ["0,0 1.", "0,20 Fog"]);
}

#[test]
fn floated_text_runs_over_height_that_is_too_small_for_it() {
    let style = BlockStyle {
        width: px(60.0),
        height: px(10.0),
        ..floating(Left)
    };
    assert_eq!(
        shown(vec![lines(vec![
            floated_words(style, "one two three four"),
            text("The gulls walked along the wall."),
        ])]),
        [
            "0,0 one two",
            "0,20 three four",
            "60,0 The gulls walked",
            "0,20 along the wall.",
        ]
    );
}

#[test]
fn floated_table_is_never_lower_than_its_rows() {
    let mut table = table(&[&["Red"], &["Green"]]);
    table.style = BlockStyle {
        height: px(10.0),
        ..floating(Left)
    };
    assert_eq!(
        shown(vec![lines(vec![
            Inline::Floated(Box::new(table)),
            text("The gulls walked along the wall."),
        ])]),
        [
            "10,0 Red",
            "10,20 Green",
            "45,0 The gulls walked",
            "45,20 along the wall.",
        ]
    );
}

#[test]
fn block_that_holds_only_floated_text_is_as_high_as_its_book_says() {
    let title = |height: Length| {
        let style = BlockStyle {
            height,
            ..BlockStyle::default()
        };
        let part = |words: &str| floated_words(floating(Left), words);
        lines_with(style, vec![part("Chapter"), text(" "), part("1")])
    };
    assert_eq!(
        shown(vec![title(px(50.0)), plain("Sea")]),
        ["0,0 Chapter", "35,0 1", "0,50 Sea"]
    );
    assert_eq!(
        shown(vec![title(Length::Auto), plain("Sea")]),
        ["0,0 Chapter", "35,0 1", "40,0 Sea"]
    );
}

#[test]
fn texts_floated_inside_one_word_go_with_it_to_next_line() {
    let part = |width: f32, words: &str| {
        let style = BlockStyle {
            width: px(width),
            ..floating(Right)
        };
        floated_words(style, words)
    };
    assert_eq!(
        shown(vec![lines(vec![
            text("harbour light"),
            part(45.0, "one"),
            part(40.0, "two"),
            text("house"),
        ])]),
        ["0,0 harbour", "105,20 one", "65,20 two", "0,20 light house",]
    );
}

#[test]
fn floated_text_with_height_below_zero_is_cleared_at_its_top() {
    let sunk = BlockStyle {
        margin: Sides {
            top: px(-20.0),
            bottom: px(-10.0),
            ..Sides::all(Length::ZERO)
        },
        clear: Clear::Both,
        ..floating(Right)
    };
    assert_eq!(
        shown(vec![
            note(Left, "one two three four"),
            lines(vec![floated_words(sunk, "five"), text("Fog")]),
            clearing(Clear::Right, Length::ZERO, "Sea"),
        ]),
        [
            "0,0 one two",
            "0,20 three four",
            "130,20 five",
            "60,0 Fog",
            "0,40 Sea",
        ]
    );
}

#[test]
fn side_note_is_cut_between_two_lines_at_page_end() {
    let mut blocks = paragraphs_above(6);
    blocks.push(note(Right, "one two three four five six"));
    blocks.push(plain(SENTENCE));
    let pages = lay_out(
        &english(cuttable(blocks)),
        COLUMN,
        &DIMENSIONS,
        &FixedWidthMeasurer,
    );
    assert_eq!(
        shown_on(&pages[0])[6..],
        [
            "90,120 one two",
            "90,140 three four",
            "0,120 The gulls walked",
            "0,140 along the harbour",
        ]
    );
    assert_eq!(
        shown_on(&pages[1]),
        ["90,0 five six", "0,0 wall as if they", "0,20 owned it."]
    );
    let first_line_beside_note = &pages[1].lines[1];
    assert_eq!(pages[1].start(), first_line_beside_note.start);
    assert!(pages[1].holds(pages[1].lines[0].start));
}

#[test]
fn side_note_with_no_room_for_its_first_line_starts_next_page() {
    let mut blocks = paragraphs_above(7);
    let large = BlockStyle {
        font: Font {
            size: Size::TextSizes(TextSizes(2.0)),
            ..Font::default()
        },
        ..floating(Right)
    };
    let note = floated_words(large, "Fog");
    blocks.push(lines(vec![
        text("The gulls"),
        note,
        text(" walked along the wall."),
    ]));
    let pages = shown_on_pages(cuttable(blocks));
    assert_eq!(pages[0][7..], ["0,140 The gulls walked along the"]);
    assert_eq!(pages[1], ["120,0 Fog", "0,0 wall."]);
}

#[test]
fn floated_text_that_runs_over_its_height_is_cut_at_page_end() {
    let style = BlockStyle {
        width: px(60.0),
        height: px(10.0),
        ..floating(Left)
    };
    let mut blocks = paragraphs_above(7);
    blocks.push(lines(vec![floated_words(style, "one two three four")]));
    let pages = shown_on_pages(cuttable(blocks));
    assert_eq!(pages[0][7..], ["0,140 one two"]);
    assert_eq!(pages[1], ["0,0 three four"]);
}

#[test]
fn line_inside_text_stays_at_page_end_without_floated_word_that_does_not_fit() {
    let large = BlockStyle {
        font: Font {
            size: Size::TextSizes(TextSizes(2.0)),
            ..Font::default()
        },
        ..floating(Right)
    };
    let mut blocks = paragraphs_above(6);
    blocks.push(lines(vec![
        text("The gulls walked along the "),
        floated_words(large, "Fog"),
        text("harbour wall."),
    ]));
    let pages = shown_on_pages(blocks);
    assert_eq!(
        pages[0][6..],
        ["0,120 The gulls walked along the", "0,140 harbour wall."]
    );
    assert_eq!(pages[1], ["120,0 Fog"]);
}

#[test]
fn text_goes_on_without_note_at_its_start_that_does_not_fit() {
    let large = BlockStyle {
        width: px(60.0),
        font: Font {
            size: Size::TextSizes(TextSizes(2.0)),
            ..Font::default()
        },
        ..floating(Right)
    };
    let mut blocks = paragraphs_above(7);
    blocks.push(lines(vec![
        floated_words(large, "Fog lamp"),
        text("The gulls walked along the wall."),
    ]));
    let pages = shown_on_pages(cuttable(blocks));
    assert_eq!(pages[0][7..], ["0,140 The gulls walked along the"]);
    assert_eq!(pages[1], ["90,0 Fog", "90,40 lamp", "0,0 wall."]);
}

#[test]
fn large_first_letter_with_no_room_at_page_end_goes_to_next_page_with_its_lines() {
    let pages_with = |letter: Inline| {
        let mut blocks = paragraphs_above(6);
        blocks.push(lines(vec![letter, text("he gulls walked along the wall.")]));
        lay_out(&english(blocks), COLUMN, &DIMENSIONS, &FixedWidthMeasurer)
    };
    let beside_letter = |top: f32| {
        [
            format!("0,{top} T"),
            format!("15,{top} he gulls walked along the"),
            format!("15,{} wall.", top + 20.0),
        ]
    };
    let pages = pages_with(letter(3.0, 1.3));
    assert_eq!(shown_on(&pages[0])[6..], beside_letter(120.0));
    let pages = pages_with(letter(3.0, 1.4));
    assert_eq!(pages[0].lines.len(), 6);
    assert_eq!(shown_on(&pages[1]), beside_letter(0.0));
    assert_eq!(pages[1].start(), pages[1].lines[0].start);
}

#[test]
fn box_with_no_words_that_does_not_fit_at_page_end_starts_next_page() {
    let mut blocks = paragraphs_above(7);
    blocks.push(lines(vec![
        empty_box(px(40.0), em(3.0)),
        text("The gulls walked along the wall."),
    ]));
    let pages = shown_on_pages(cuttable(blocks));
    assert_eq!(pages[0][7..], ["0,140 The gulls walked along the"]);
    assert_eq!(pages[1], ["40,0 wall."]);
}

#[test]
fn text_below_decorated_block_with_float_alone_is_shown_where_both_go_to_next_page() {
    let mut decorated = horizontal_rule();
    decorated.style.margin = Sides {
        top: px(40.0),
        ..Sides::all(px(0.0))
    };
    decorated.inside = Inside::Blocks(vec![note(Left, "Note")]);
    let below = vec![decorated, plain("After"), plain("Last")];
    let pages = shown_on_pages([paragraphs_above(6), below].concat());
    let words: Vec<&String> = pages[1]
        .iter()
        .filter(|shown| !shown.contains("border"))
        .collect();
    assert_eq!(pages.len(), 2);
    assert_eq!(words, ["1,0 Note", "61,2 After", "0,22 Last"]);
}

#[test]
fn text_beside_box_is_shown_when_note_below_box_waits_for_later_page() {
    let below_box = BlockStyle {
        clear: Clear::Left,
        ..floating(Left)
    };
    let mut blocks = paragraphs_above(8);
    blocks.push(lines(vec![
        empty_box(px(40.0), px(160.0)),
        floated_words(below_box, "Note"),
    ]));
    let rows: Vec<String> = (1..=10).map(|number| format!("Row {number}")).collect();
    blocks.extend(rows.iter().map(|row| plain(row)));
    let pages = shown_on_pages(blocks);
    assert_eq!(pages.len(), 3);
    let beside_box: Vec<String> = rows[..8]
        .iter()
        .enumerate()
        .map(|(index, row)| format!("40,{} {row}", index * 20))
        .collect();
    assert_eq!(pages[1], beside_box);
    assert_eq!(pages[2], ["0,0 Note", "20,0 Row 9", "0,20 Row 10"]);
}

#[test]
fn number_goes_to_next_page_with_its_note() {
    let number = BlockStyle {
        width: px(40.0),
        ..floating(Left)
    };
    let parts = vec![holding(number, vec![plain("12")]), plain(SENTENCE)];
    let in_block = vec![holding(BlockStyle::default(), parts.clone())];
    for note in [in_block, parts] {
        let pages = shown_on_pages([paragraphs_above(7), note].concat());
        assert_eq!(pages[0].len(), 7);
        assert_eq!(
            pages[1],
            [
                "0,0 12",
                "40,0 The gulls walked along",
                "0,20 the harbour wall as if they",
                "0,40 owned it.",
            ]
        );
    }
}

#[test]
fn note_at_text_end_stays_on_its_text_page() {
    let note = BlockStyle {
        width: px(60.0),
        ..floating(Right)
    };
    let mut blocks = paragraphs_above(6);
    blocks.push(lines(vec![
        text("The gulls walked along the"),
        floated_words(note, "Note"),
    ]));
    blocks.push(plain(SENTENCE));
    let pages = shown_on_pages(blocks);
    assert_eq!(
        pages[0][6..],
        ["0,120 The gulls walked along the", "90,140 Note"]
    );
    assert_eq!(pages[1][0], "0,0 The gulls walked along the");
}
