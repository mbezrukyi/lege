use content::TextSide::{self, Left, Right};
use content::{Block, BlockStyle, Clear, Inline, Inside, Length, Sides};

use super::{
    COLUMN, COLUMN_LEFT, DIMENSIONS, SENTENCE, above_and_below, aligned, bulleted, cell_holding,
    cut_after_any_line, em, empty_block, english, first_row_top, holding, horizontal_rule,
    lines_with, pages_in_tall_window, paragraph, picture, picture_of, plain, px, table,
    table_with_cells, text, title,
};
use crate::pages::{Lane, Line, Page, Side, lay_out};
use crate::{FixedWidthMeasurer, Pixels};

pub(super) fn floating(side: TextSide) -> BlockStyle {
    BlockStyle {
        floated_at: Some(side),
        ..BlockStyle::default()
    }
}

fn floated_with(style: BlockStyle, width: u32, height: u32) -> Inline {
    Inline::Floated(Box::new(Block {
        style,
        inside: Inside::Picture(picture_of(width, height)),
    }))
}

fn floated(side: TextSide, width: u32, height: u32) -> Inline {
    floated_with(floating(side), width, height)
}

pub(super) fn floated_block(side: TextSide, width: u32, height: u32) -> Block {
    Block {
        style: floating(side),
        ..picture(width, height)
    }
}

pub(super) fn lines(inlines: Vec<Inline>) -> Block {
    lines_with(BlockStyle::default(), inlines)
}

pub(super) fn clearing(clear: Clear, margin_top: Length, text_in_block: &str) -> Block {
    let style = BlockStyle {
        clear,
        margin: Sides {
            top: margin_top,
            ..Sides::all(Length::ZERO)
        },
        ..BlockStyle::default()
    };
    lines_with(style, vec![text(text_in_block)])
}

fn words_of(line: &Line) -> String {
    let words: Vec<&str> = line.words.iter().map(|word| word.text.as_str()).collect();
    words.join(" ")
}

fn in_tenths(pixels: f32) -> f32 {
    (pixels * 10.0).round() / 10.0
}

pub(super) fn shown_on(page: &Page) -> Vec<String> {
    let spot_text = |left: Pixels, top: Pixels| {
        format!(
            "{},{}",
            in_tenths((left - COLUMN_LEFT).0),
            in_tenths(top.0 - first_row_top())
        )
    };
    let mut shown = Vec::new();
    for line in &page.lines {
        for picture in &line.pictures {
            let spot = spot_text(picture.left, picture.top);
            shown.push(format!(
                "{spot} picture {}x{}",
                picture.width.0, picture.height.0
            ));
        }
        if let Some(word) = line.words.first() {
            shown.push(format!(
                "{} {}",
                spot_text(word.left, line.top),
                words_of(line)
            ));
        }
    }
    let top_borders = page
        .borders
        .iter()
        .filter(|border| border.side == Side::Top);
    for border in top_borders {
        shown.push(format!(
            "{} border {} wide",
            spot_text(border.left, border.top),
            border.width.0
        ));
    }
    shown
}

pub(super) fn shown(blocks: Vec<Block>) -> Vec<String> {
    let pages = pages_in_tall_window(blocks);
    assert_eq!(pages.len(), 1);
    shown_on(&pages[0])
}

pub(super) fn shown_on_pages(blocks: Vec<Block>) -> Vec<Vec<String>> {
    lay_out(&english(blocks), COLUMN, &DIMENSIONS, &FixedWidthMeasurer)
        .iter()
        .map(shown_on)
        .collect()
}

#[test]
fn text_runs_down_beside_picture_and_takes_whole_column_below_it() {
    assert_eq!(
        shown(vec![lines(vec![floated(Left, 30, 40), text(SENTENCE)])]),
        [
            "0,0 picture 30x40",
            "30,0 The gulls walked along",
            "30,20 the harbour wall as if",
            "0,40 they owned it.",
        ]
    );
    assert_eq!(
        shown(vec![lines(vec![floated(Right, 30, 40), text(SENTENCE)])]),
        [
            "120,0 picture 30x40",
            "0,0 The gulls walked along",
            "0,20 the harbour wall as if",
            "0,40 they owned it.",
        ]
    );
}

#[test]
fn margin_and_padding_keep_text_away_from_picture() {
    let style = BlockStyle {
        margin: Sides {
            top: px(5.0),
            right: px(10.0),
            bottom: px(5.0),
            left: px(5.0),
        },
        padding: Sides::all(px(5.0)),
        ..floating(Left)
    };
    assert_eq!(
        shown(vec![lines(vec![
            floated_with(style, 30, 40),
            text(SENTENCE)
        ])]),
        [
            "10,10 picture 30x40",
            "55,0 The gulls walked",
            "55,20 along the harbour",
            "55,40 wall as if they",
            "0,60 owned it.",
        ]
    );
}

#[test]
fn line_goes_below_picture_only_when_no_word_fits_beside_it() {
    assert_eq!(
        shown(vec![lines(vec![
            floated(Left, 130, 30),
            text("Lighthouses stand.")
        ])]),
        ["0,0 picture 130x30", "0,30 Lighthouses stand."]
    );
    assert_eq!(
        shown(vec![lines(vec![
            floated(Left, 130, 30),
            text("The sea is calm.")
        ])]),
        [
            "0,0 picture 130x30",
            "130,0 The",
            "130,20 sea",
            "0,40 is calm."
        ]
    );
}

#[test]
fn picture_after_words_stands_at_their_line_top_when_it_fits_beside_them() {
    assert_eq!(
        shown(vec![lines(vec![
            text("See "),
            floated(Left, 40, 30),
            text("the harbour at night, by lamp and by star.")
        ])]),
        [
            "0,0 picture 40x30",
            "40,0 See the harbour at",
            "40,20 night, by lamp and by",
            "0,40 star.",
        ]
    );
}

#[test]
fn picture_with_no_room_beside_words_before_it_stands_right_below_their_line() {
    assert_eq!(
        shown(vec![lines(vec![
            text("The gulls walked along the "),
            floated(Left, 40, 30),
            text("harbour wall.")
        ])]),
        [
            "0,0 The gulls walked along the",
            "0,20 picture 40x30",
            "40,20 harbour wall.",
        ]
    );
}

#[test]
fn word_with_picture_inside_it_stays_whole() {
    let pages = pages_in_tall_window(vec![lines(vec![
        text("The harb"),
        floated(Left, 30, 40),
        text("our is quiet."),
    ])]);
    assert_eq!(
        shown_on(&pages[0]),
        ["0,0 picture 30x40", "30,0 The harb our is quiet."]
    );
    let line = pages[0]
        .lines
        .iter()
        .find(|line| !line.words.is_empty())
        .unwrap();
    assert_eq!(line.words[2].left, line.words[1].left + line.words[1].width);
}

#[test]
fn line_with_no_room_beside_earlier_picture_takes_its_own_picture_along() {
    assert_eq!(
        shown(vec![
            lines(vec![floated(Left, 110, 30)]),
            lines(vec![
                text("Lighthouses "),
                floated(Right, 20, 20),
                text("stand.")
            ]),
        ]),
        [
            "0,0 picture 110x30",
            "130,30 picture 20x20",
            "0,30 Lighthouses stand.",
        ]
    );
}

#[test]
fn pictures_stand_next_to_each_other_while_they_fit_and_never_higher_than_earlier_ones() {
    assert_eq!(
        shown(vec![lines(vec![
            floated(Left, 60, 30),
            floated(Left, 50, 40),
            floated(Left, 60, 20),
            floated(Right, 20, 20),
            text("Fog"),
        ])]),
        [
            "0,0 picture 60x30",
            "60,0 picture 50x40",
            "0,40 picture 60x20",
            "130,40 picture 20x20",
            "110,0 Fog",
        ]
    );
}

#[test]
fn picture_goes_below_pictures_at_side_it_clears() {
    let clearing_left = BlockStyle {
        clear: Clear::Left,
        ..floating(Left)
    };
    let clearing_right = BlockStyle {
        clear: Clear::Right,
        ..floating(Left)
    };
    for (style, second) in [
        (clearing_left, "0,40 picture 50x20"),
        (clearing_right, "30,0 picture 50x20"),
    ] {
        assert_eq!(
            shown(vec![lines(vec![
                floated(Left, 30, 40),
                floated_with(style, 50, 20)
            ])]),
            ["0,0 picture 30x40", second]
        );
    }
}

#[test]
fn block_that_clears_picture_starts_at_its_bottom_or_lower_when_margin_asks() {
    let after_picture = |block: Block| {
        shown(vec![lines(vec![floated(Left, 30, 50), text("Fog")]), block])
            .pop()
            .unwrap()
    };
    assert_eq!(after_picture(plain("Sea")), "30,20 Sea");
    for (clear, margin_top, expected) in [
        (Clear::Left, 0.0, "0,50 Sea"),
        (Clear::Both, 10.0, "0,50 Sea"),
        (Clear::Both, 40.0, "0,60 Sea"),
        (Clear::Right, 10.0, "30,30 Sea"),
    ] {
        assert_eq!(
            after_picture(clearing(clear, px(margin_top), "Sea")),
            expected,
            "{clear:?} with a margin of {margin_top}"
        );
    }
}

#[test]
fn clearing_block_margin_moves_neither_picture_nor_block_around_both() {
    let block_inside = clearing(Clear::Left, px(15.0), "Sea");
    assert_eq!(
        shown(vec![
            plain("Fog"),
            holding(
                BlockStyle::default(),
                vec![floated_block(Left, 30, 20), block_inside]
            ),
        ]),
        ["0,0 Fog", "0,20 picture 30x20", "0,40 Sea"]
    );
}

#[test]
fn picture_rises_into_text_above_when_its_margin_is_below_zero() {
    let style = BlockStyle {
        margin: Sides {
            top: px(-5.0),
            ..Sides::all(Length::ZERO)
        },
        ..floating(Left)
    };
    assert_eq!(
        shown(vec![
            plain("Fog"),
            lines(vec![
                floated_with(style, 30, 25),
                text("The sea is calm and the harbour is quiet.")
            ]),
        ]),
        [
            "0,0 Fog",
            "0,15 picture 30x25",
            "30,20 The sea is calm and the",
            "0,40 harbour is quiet.",
        ]
    );
}

#[test]
fn empty_block_that_clears_picture_moves_what_follows_below_it() {
    let clearing_block = holding(
        BlockStyle {
            clear: Clear::Both,
            ..BlockStyle::default()
        },
        Vec::new(),
    );
    assert_eq!(
        shown(vec![
            lines(vec![floated(Left, 30, 50), text("Fog")]),
            clearing_block,
            paragraph("Sea"),
        ]),
        ["0,0 picture 30x50", "30,0 Fog", "0,60 Sea"]
    );
}

#[test]
fn picture_moves_down_with_margins_above_blocks_that_start_with_it() {
    let style = BlockStyle {
        margin: above_and_below(px(10.0)),
        ..BlockStyle::default()
    };
    assert_eq!(
        shown(vec![
            plain("Fog"),
            holding(
                style,
                vec![lines_with(
                    BlockStyle {
                        margin: above_and_below(px(15.0)),
                        ..BlockStyle::default()
                    },
                    vec![floated(Left, 30, 20), text("Sea")]
                )]
            ),
        ]),
        ["0,0 Fog", "0,35 picture 30x20", "30,35 Sea"]
    );
}

#[test]
fn title_list_and_paragraph_stand_beside_picture() {
    assert_eq!(
        shown(vec![
            floated_block(Left, 60, 200),
            title("Lamps"),
            bulleted(vec![vec![plain("Red")], vec![plain("Green")]]),
            paragraph("Fog"),
        ]),
        [
            "0,13.4 picture 60x200",
            "60,13.4 Lamps",
            "50,66.8 \u{2022} Red",
            "50,86.8 \u{2022} Green",
            "60,116.8 Fog",
        ]
    );
}

#[test]
fn first_line_indent_and_alignment_hold_in_room_beside_picture() {
    let beside_picture = |style: BlockStyle| {
        shown(vec![
            floated_block(Left, 50, 60),
            lines_with(style, vec![text("The gulls walked along.")]),
        ])
        .split_off(1)
    };
    assert_eq!(
        beside_picture(BlockStyle {
            text_indent: em(2.0),
            ..BlockStyle::default()
        }),
        ["70,0 The gulls walked", "50,20 along."]
    );
    assert_eq!(
        beside_picture(BlockStyle {
            alignment: content::Alignment::Centred,
            ..BlockStyle::default()
        }),
        ["60,0 The gulls walked", "85,20 along."]
    );
}

#[test]
fn block_picture_and_table_go_below_picture_only_when_they_do_not_fit_beside_it() {
    assert_eq!(
        shown(vec![floated_block(Left, 60, 50), picture(90, 20)]),
        ["0,0 picture 60x50", "60,0 picture 90x20"]
    );
    assert_eq!(
        shown(vec![floated_block(Left, 60, 50), picture(100, 20)]),
        ["0,0 picture 60x50", "0,50 picture 100x20"]
    );
    assert_eq!(
        shown(vec![
            floated_block(Left, 60, 50),
            table(&[&["Red", "Rocks"]]),
            table(&[&["Green lamp", "Rocks"]]),
        ]),
        [
            "0,0 picture 60x50",
            "70,0 Red",
            "95,0 Rocks",
            "10,50 Green lamp",
            "70,50 Rocks",
        ]
    );
}

#[test]
fn horizontal_rule_takes_room_beside_picture() {
    assert_eq!(
        shown(vec![floated_block(Left, 60, 50), horizontal_rule()]),
        ["0,5 picture 60x50", "60,5 border 90 wide"]
    );
}

#[test]
fn table_row_is_as_high_as_picture_floated_in_its_cell() {
    let cell = cell_holding(vec![lines(vec![floated(Left, 30, 50), text("Fog")])]);
    assert_eq!(
        shown(vec![table_with_cells(vec![
            vec![cell],
            vec![cell_holding(vec![plain("Sea")])],
        ])]),
        ["10,0 picture 30x50", "40,0 Fog", "10,50 Sea"]
    );
}

#[test]
fn caption_stands_under_picture_in_block_that_floats_with_it() {
    let photo = holding(
        BlockStyle {
            width: px(60.0),
            margin: Sides {
                right: px(20.0),
                ..Sides::all(Length::ZERO)
            },
            ..floating(Left)
        },
        vec![picture(60, 40), plain("A gull on the quay")],
    );
    assert_eq!(
        shown(vec![photo, plain(SENTENCE)]),
        [
            "0,0 picture 60x40",
            "0,40 A gull on",
            "0,60 the quay",
            "80,0 The gulls",
            "80,20 walked along",
            "80,40 the harbour",
            "80,60 wall as if",
            "0,80 they owned it.",
        ]
    );
}

fn lanes_of(blocks: Vec<Block>) -> Vec<String> {
    let pages = pages_in_tall_window(blocks);
    pages[0]
        .lines
        .iter()
        .map(|line| {
            let shown = match line.pictures.first() {
                Some(_) => "picture".to_string(),
                None => words_of(line),
            };
            let Lane { left, right } = line.lane;
            format!(
                "{shown} from {} to {}",
                (left - COLUMN_LEFT).0,
                (right - COLUMN_LEFT).0
            )
        })
        .collect()
}

#[test]
fn line_lanes_beside_picture_end_at_picture() {
    assert_eq!(
        lanes_of(vec![lines(vec![
            floated(Left, 30, 20),
            floated(Left, 40, 20),
            floated(Right, 20, 20),
            text("Fog over the harbour at night."),
        ])]),
        [
            "picture from 0 to 30",
            "picture from 30 to 70",
            "picture from 130 to 150",
            "Fog over the from 70 to 130",
            "harbour at night. from 0 to 150",
        ]
    );
}

#[test]
fn table_and_block_picture_lanes_beside_picture_end_at_picture_and_column_edge() {
    let beside_picture = |side: TextSide| {
        lanes_of(vec![
            floated_block(side, 60, 80),
            picture(40, 20),
            table(&[&["Red", "Rocks"]]),
        ])
    };
    assert_eq!(
        beside_picture(Left),
        [
            "picture from 0 to 60",
            "picture from 60 to 150",
            "Red from 60 to 90",
            "Rocks from 90 to 150",
        ]
    );
    assert_eq!(
        beside_picture(Right),
        [
            "picture from 90 to 150",
            "picture from 0 to 90",
            "Red from 0 to 30",
            "Rocks from 30 to 90",
        ]
    );
}

pub(super) fn cuttable(blocks: Vec<Block>) -> Vec<Block> {
    blocks.into_iter().map(cut_after_any_line).collect()
}

pub(super) fn paragraphs_above(count: usize) -> Vec<Block> {
    (0..count).map(|_| plain("Row")).collect()
}

#[test]
fn text_goes_on_at_page_end_and_picture_that_does_not_fit_starts_next_page() {
    let mut blocks = paragraphs_above(6);
    blocks.push(floated_block(Left, 60, 60));
    blocks.push(plain(SENTENCE));
    blocks.push(plain(SENTENCE));
    let pages = lay_out(
        &english(cuttable(blocks)),
        COLUMN,
        &DIMENSIONS,
        &FixedWidthMeasurer,
    );
    assert_eq!(
        shown_on(&pages[0]).split_off(6),
        [
            "0,120 The gulls walked along the",
            "0,140 harbour wall as if they owned",
        ]
    );
    assert_eq!(
        shown_on(&pages[1]),
        [
            "0,0 picture 60x60",
            "60,0 it.",
            "60,20 The gulls walked",
            "60,40 along the harbour",
            "0,60 wall as if they owned it.",
        ]
    );
    let picture_character = pages[1].pictures().next().unwrap().character_in_chapter;
    let first_line_on_page = pages[1].lines.iter().find(|line| !line.words.is_empty());
    assert_eq!(pages[1].start(), first_line_on_page.unwrap().start);
    assert!(picture_character.unwrap() < pages[1].start());
}

#[test]
fn pictures_that_wait_for_next_page_keep_their_order() {
    let mut blocks = paragraphs_above(6);
    blocks.push(floated_block(Left, 60, 60));
    blocks.push(floated_block(Right, 20, 20));
    blocks.push(plain(SENTENCE));
    let pages = shown_on_pages(cuttable(blocks));
    assert!(!pages[0].iter().any(|shown| shown.contains("picture")));
    assert_eq!(
        pages[1],
        ["0,0 picture 60x60", "130,0 picture 20x20", "60,0 it."]
    );
}

#[test]
fn block_that_clears_waiting_picture_goes_below_it_on_next_page() {
    let mut blocks = paragraphs_above(6);
    blocks.push(floated_block(Left, 60, 60));
    blocks.push(clearing(Clear::Both, Length::ZERO, "Sea"));
    let pages = shown_on_pages(blocks);
    assert_eq!(pages[0].len(), 6);
    assert_eq!(pages[1], ["0,0 picture 60x60", "0,60 Sea"]);
}

#[test]
fn picture_that_fits_stays_at_page_end_and_its_text_goes_on_beside_nothing() {
    let mut blocks = paragraphs_above(6);
    blocks.push(floated_block(Left, 60, 40));
    blocks.push(plain(SENTENCE));
    let pages = shown_on_pages(cuttable(blocks));
    assert_eq!(
        pages[0][6..],
        [
            "0,120 picture 60x40",
            "60,120 The gulls walked",
            "60,140 along the harbour",
        ]
    );
    assert_eq!(pages[1], ["0,0 wall as if they owned it."]);
}

#[test]
fn floated_block_padding_has_to_fit_at_page_end_and_margin_below_last_block_in_it_does_not() {
    let photo = |padding_bottom: f32, caption_margin_bottom: f32| {
        let caption = lines_with(
            BlockStyle {
                margin: Sides {
                    bottom: px(caption_margin_bottom),
                    ..Sides::all(Length::ZERO)
                },
                ..BlockStyle::default()
            },
            vec![text("A gull")],
        );
        holding(
            BlockStyle {
                width: px(60.0),
                padding: Sides {
                    bottom: px(padding_bottom),
                    ..Sides::all(Length::ZERO)
                },
                ..floating(Left)
            },
            vec![picture(60, 20), caption],
        )
    };
    for (padding_bottom, caption_margin_bottom, page) in
        [(0.0, 5.0, 0), (0.0, -5.0, 0), (5.0, 0.0, 1), (5.0, -5.0, 0)]
    {
        let mut blocks = paragraphs_above(6);
        blocks.push(photo(padding_bottom, caption_margin_bottom));
        blocks.push(plain("Sea"));
        let pages = shown_on_pages(blocks);
        assert!(
            pages[page]
                .iter()
                .any(|shown| shown.ends_with("picture 60x20")),
            "with a padding of {padding_bottom} and a margin of {caption_margin_bottom}"
        );
    }
}

#[test]
fn picture_stays_at_page_end_when_its_line_has_to_go_below_it() {
    let mut blocks = paragraphs_above(6);
    blocks.push(lines(vec![
        floated(Left, 130, 30),
        text("Lighthouses stand."),
    ]));
    let pages = shown_on_pages(blocks);
    assert_eq!(pages[0][6..], ["0,120 picture 130x30"]);
    assert_eq!(pages[1], ["0,0 Lighthouses stand."]);
}

#[test]
fn floated_block_taller_than_page_goes_on_at_next_page_top() {
    let photo = holding(
        BlockStyle {
            width: px(60.0),
            ..floating(Left)
        },
        vec![
            picture(60, 100),
            plain("A gull on the quay and a gull on the wall"),
        ],
    );
    let pages = shown_on_pages(cuttable(vec![photo, plain(&[SENTENCE; 3].join(" "))]));
    assert_eq!(
        pages[0][..4],
        [
            "0,0 picture 60x100",
            "0,100 A gull on",
            "0,120 the quay and",
            "0,140 a gull on",
        ]
    );
    assert_eq!(
        pages[1],
        [
            "0,0 the wall",
            "60,0 walked along the",
            "0,20 harbour wall as if they owned",
            "0,40 it.",
        ]
    );
}

#[test]
fn picture_floated_in_empty_block_with_height_stands_beside_next_text() {
    assert_eq!(
        shown(vec![
            floated_block(Left, 30, 50),
            empty_block(px(20.0)),
            aligned("Fog", content::Alignment::Start),
        ]),
        ["0,0 picture 30x50", "30,20 Fog"]
    );
}
