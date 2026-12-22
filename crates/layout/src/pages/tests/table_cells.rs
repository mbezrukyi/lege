use content::{Block, BlockStyle, Inline, Inside, Length, Picture, PictureStyle};

use super::{
    COLUMN, COLUMN_LEFT, DIMENSIONS, SENTENCE, SPACE_BETWEEN_TABLE_COLUMNS, TALL_WINDOW, bulleted,
    cell_holding, drawn, drawn_in_tall_window, drawn_with_word_positions, em, english, holding,
    lines_with, over_columns, over_rows, page_break, pages_in_tall_window, paragraph, picture,
    picture_of, plain, px, quote, sign, span, table, table_of, table_with_cells, text,
    tops_from_first_row,
};
use crate::pages::{Column, Dimensions, Lane, Line, Page, Word, lay_out};
use crate::{FixedWidthMeasurer, Pixels};

const ROOM_FOR_TWO_CELLS: f32 = 150.0 - 3.0 * 10.0;
const ROUNDING_ERROR: Pixels = Pixels(0.01);
const WHOLE_WIDTH: Length = Length::Percent(1.0);

fn row(cells: Vec<Vec<Block>>) -> Block {
    table_of(vec![cells])
}

fn row_under_title_over_two_columns(title: Block, cells: Vec<Vec<Block>>) -> Block {
    table_with_cells(vec![
        vec![over_columns(2, cell_holding(vec![title]))],
        cells.into_iter().map(cell_holding).collect(),
    ])
}

fn picture_with(width: u32, height: u32, style: PictureStyle) -> Block {
    Block {
        style: BlockStyle::default(),
        inside: Inside::Picture(Picture {
            style,
            ..picture_of(width, height)
        }),
    }
}

fn pages_in_low_window(blocks: Vec<Block>) -> Vec<Page> {
    lay_out(&english(blocks), COLUMN, &DIMENSIONS, &FixedWidthMeasurer)
}

fn line_and_word<'a>(pages: &'a [Page], word_text: &str) -> (&'a Line, &'a Word) {
    pages
        .iter()
        .flat_map(|page| &page.lines)
        .find_map(|line| {
            let word = line.words.iter().find(|word| word.text == word_text)?;
            Some((line, word))
        })
        .unwrap_or_else(|| panic!("no word {word_text}"))
}

fn left_of(pages: &[Page], word_text: &str) -> Pixels {
    line_and_word(pages, word_text).1.left
}

fn first_picture_width(pages: &[Page]) -> Pixels {
    pages[0].pictures().next().unwrap().width
}

fn first_table_column_width(pages: &[Page], first_word_of_second_cell: &str) -> Pixels {
    left_of(pages, first_word_of_second_cell) - SPACE_BETWEEN_TABLE_COLUMNS * 2.0 - COLUMN_LEFT
}

fn assert_near(one: Pixels, other: Pixels) {
    assert!(
        (one - other).0.abs() <= ROUNDING_ERROR.0,
        "{one:?} is not {other:?}"
    );
}

#[test]
fn each_block_and_line_break_in_cell_starts_line_of_its_own() {
    let blocks = vec![
        paragraph("Arrow"),
        paragraph("Gull"),
        bulleted(vec![vec![plain("Rope")], vec![plain("Sail")]]),
        lines_with(
            BlockStyle::default(),
            vec![text("Quay"), Inline::LineBreak, text("Pier")],
        ),
    ];
    insta::assert_snapshot!(drawn_with_word_positions(vec![row(vec![
        blocks,
        vec![plain("Day")]
    ])]));
}

#[test]
fn margins_in_cell_stay_inside_it() {
    assert_eq!(
        tops_from_first_row(vec![
            paragraph("a"),
            row(vec![vec![paragraph("b")], vec![plain("c")]]),
            paragraph("d"),
        ]),
        [10.0, 50.0, 50.0, 90.0]
    );
}

#[test]
fn picture_in_cell_has_rows_of_its_own_with_caption_under_it() {
    insta::assert_snapshot!(drawn_in_tall_window(vec![row(vec![
        vec![picture(60, 50), plain("Board")],
        vec![plain("Beside")],
    ])]));
}

#[test]
fn only_picture_with_width_in_percent_shrinks_with_its_table_column() {
    let beside_sentence = |style: PictureStyle| {
        let pages = pages_in_tall_window(vec![row(vec![
            vec![picture_with(60, 30, style)],
            vec![plain(SENTENCE)],
        ])]);
        let width = first_picture_width(&pages);
        assert_near(width, first_table_column_width(&pages, "The"));
        width
    };
    assert_eq!(beside_sentence(PictureStyle::default()), Pixels(60.0));
    let shrinking_styles = [
        PictureStyle {
            width: WHOLE_WIDTH,
            ..PictureStyle::default()
        },
        PictureStyle {
            max_width: Some(WHOLE_WIDTH),
            ..PictureStyle::default()
        },
    ];
    for style in shrinking_styles {
        assert_near(
            beside_sentence(style),
            Pixels(60.0 * (ROOM_FOR_TWO_CELLS - 35.0) / (360.0 - 35.0)),
        );
    }
}

#[test]
fn width_in_percent_counts_from_finished_table_column() {
    let pages = pages_in_tall_window(vec![row(vec![
        vec![picture_with(
            100,
            50,
            PictureStyle {
                width: Length::Percent(0.5),
                ..PictureStyle::default()
            },
        )],
        vec![plain("Day")],
    ])]);
    assert_eq!(first_table_column_width(&pages, "Day"), Pixels(100.0));
    assert_eq!(first_picture_width(&pages), Pixels(50.0));
}

#[test]
fn width_in_percent_of_block_with_fixed_width_is_fixed_width() {
    let fixed = holding(
        BlockStyle {
            width: px(40.0),
            ..BlockStyle::default()
        },
        vec![picture_with(
            100,
            50,
            PictureStyle {
                width: WHOLE_WIDTH,
                ..PictureStyle::default()
            },
        )],
    );
    let pages = pages_in_tall_window(vec![row(vec![vec![fixed], vec![plain(SENTENCE)]])]);
    assert_eq!(first_table_column_width(&pages, "The"), Pixels(40.0));
    assert_eq!(first_picture_width(&pages), Pixels(40.0));
}

#[test]
fn picture_wider_than_column_counts_with_column_width() {
    let pages = pages_in_tall_window(vec![row(vec![vec![picture(600, 300)]])]);
    assert_eq!(
        first_picture_width(&pages),
        COLUMN.width - SPACE_BETWEEN_TABLE_COLUMNS * 2.0
    );
}

#[test]
fn inline_picture_counts_with_its_line_to_natural_width_and_alone_to_narrowest() {
    let fog = || {
        vec![lines_with(
            BlockStyle::default(),
            vec![text("Fog "), sign(30, 10)],
        )]
    };
    let roomy = pages_in_tall_window(vec![row(vec![fog(), vec![plain("Day")]])]);
    assert_eq!(first_table_column_width(&roomy, "Day"), Pixels(50.0));
    let crowded = pages_in_tall_window(vec![row(vec![fog(), vec![plain(SENTENCE)]])]);
    assert_near(
        first_table_column_width(&crowded, "The"),
        Pixels(30.0 + 20.0 * (ROOM_FOR_TWO_CELLS - 65.0) / (350.0 - 65.0)),
    );
    assert_eq!(first_picture_width(&crowded), Pixels(30.0));
    let sign_top = crowded[0].pictures().next().unwrap().top;
    let (fog_line, _) = line_and_word(&crowded, "Fog");
    assert!(sign_top >= fog_line.top + fog_line.height);
}

#[test]
fn narrowest_width_of_words_is_longest_part_between_hyphens_and_no_syllable() {
    let width_beside_sentence = |word: &str| {
        let cells = vec![vec![plain(word)], vec![plain(SENTENCE)]];
        first_table_column_width(&pages_in_tall_window(vec![row(cells)]), "The")
    };
    assert_eq!(width_beside_sentence("extraordinarily"), Pixels(75.0));
    assert_near(
        width_beside_sentence("extra-ordinarily"),
        Pixels(50.0 + 30.0 * (ROOM_FOR_TWO_CELLS - 85.0) / (380.0 - 85.0)),
    );
}

#[test]
fn words_stay_on_one_line_when_their_table_column_has_its_natural_width() {
    let blocks = || {
        vec![
            quote(vec![plain("Nobody minded")]),
            bulleted(vec![vec![plain("Nobody minded them")]]),
            lines_with(
                BlockStyle {
                    text_indent: em(1.3),
                    ..BlockStyle::default()
                },
                vec![text("Nobody minded them")],
            ),
        ]
    };
    let dimensions = Dimensions {
        window_width: Pixels(2000.0),
        ..TALL_WINDOW
    };
    for tenths in 80..400 {
        let column = Column {
            width: Pixels(1900.0),
            text_size: Pixels(tenths as f32 / 10.0),
        };
        let pages = lay_out(
            &english(vec![row(vec![blocks(), blocks()])]),
            column,
            &dimensions,
            &FixedWidthMeasurer,
        );
        assert_eq!(pages[0].lines.len(), 6, "{column:?}");
    }
}

#[test]
fn what_cell_needs_more_than_its_table_columns_and_space_between_them_makes_them_wider() {
    let lefts_under = |title: &str| {
        let cells = ["aa", "bbbb", "c"].map(|word| vec![plain(word)]);
        let table = row_under_title_over_two_columns(plain(title), cells.to_vec());
        let pages = pages_in_tall_window(vec![table]);
        ["aa", "bbbb", "c"].map(|word| (left_of(&pages, word) - COLUMN_LEFT).0)
    };
    assert_eq!(lefts_under("eight in"), [10.0, 30.0, 60.0]);
    assert_eq!(lefts_under("fourteen marks"), [10.0, 40.0, 90.0]);
}

#[test]
fn cell_over_fewer_table_columns_makes_them_wider_first() {
    let word = |text: &str| cell_holding(vec![plain(text)]);
    let pages = pages_in_tall_window(vec![table_with_cells(vec![
        vec![over_columns(3, word("harbour wall notes"))],
        vec![over_columns(2, word("fourteen marks"))],
        ["aa", "bb", "cc", "dd"].map(word).to_vec(),
    ])]);
    let lefts = ["bb", "cc", "dd"].map(|word| (left_of(&pages, word) - COLUMN_LEFT).0);
    assert_eq!(lefts, [50.0, 90.0, 110.0]);
}

#[test]
fn table_columns_leave_room_for_longest_word_in_cell_over_them() {
    let table = row_under_title_over_two_columns(
        plain("extraordinarily so"),
        vec![
            vec![plain("aa")],
            vec![plain("bbbb")],
            vec![plain(SENTENCE)],
        ],
    );
    let pages = pages_in_tall_window(vec![table]);
    let title_end = left_of(&pages, "The") - SPACE_BETWEEN_TABLE_COLUMNS;
    let long_word = line_and_word(&pages, "extraordinarily").1;
    assert!(title_end >= long_word.left + long_word.width);
    assert!(left_of(&pages, "bbbb") > left_of(&pages, "aa") + Pixels(20.0));
}

#[test]
fn width_in_percent_counts_from_all_table_columns_that_cell_spans() {
    let wide_picture = picture_with(
        100,
        50,
        PictureStyle {
            width: WHOLE_WIDTH,
            ..PictureStyle::default()
        },
    );
    let cells = ["Rope", "Sail", "Day"].map(|word| vec![plain(word)]);
    let table = row_under_title_over_two_columns(wide_picture, cells.to_vec());
    let pages = pages_in_tall_window(vec![table]);
    assert_near(
        first_picture_width(&pages),
        left_of(&pages, "Day") - SPACE_BETWEEN_TABLE_COLUMNS * 2.0 - COLUMN_LEFT,
    );
}

#[test]
fn table_in_cell_counts_with_all_its_table_columns() {
    let pages = pages_in_tall_window(vec![row(vec![
        vec![table(&[&["Rope", "Sail"]])],
        vec![plain("Day")],
    ])]);
    assert_eq!(left_of(&pages, "Rope"), COLUMN_LEFT + Pixels(20.0));
    assert_eq!(left_of(&pages, "Sail"), COLUMN_LEFT + Pixels(50.0));
    assert_eq!(first_table_column_width(&pages, "Day"), Pixels(70.0));
}

#[test]
fn width_of_table_in_cell_changes_no_width_of_picture_in_it() {
    let picture_width_in_table_of = |width: Length| {
        let picture = picture_with(
            60,
            30,
            PictureStyle {
                width: WHOLE_WIDTH,
                ..PictureStyle::default()
            },
        );
        let inner_table = Block {
            style: BlockStyle {
                width,
                ..BlockStyle::default()
            },
            ..row(vec![vec![picture]])
        };
        let cells = vec![vec![inner_table], vec![plain(SENTENCE)]];
        first_picture_width(&pages_in_tall_window(vec![row(cells)]))
    };
    let width = picture_width_in_table_of(Length::Auto);
    assert!(width > Pixels::ZERO && width < Pixels(60.0), "{width:?}");
    assert_eq!(picture_width_in_table_of(px(200.0)), width);
}

#[test]
fn table_column_makes_room_for_added_text() {
    let numbered = lines_with(
        BlockStyle::default(),
        vec![Inline::AddedText(span("12.")), text("Rope")],
    );
    let pages = pages_in_tall_window(vec![row(vec![vec![numbered], vec![plain("Day")]])]);
    let (line, rope) = line_and_word(&pages, "Rope");
    assert_eq!(line.words[0].text, "12.");
    assert_near(
        first_table_column_width(&pages, "Day"),
        rope.left + rope.width - SPACE_BETWEEN_TABLE_COLUMNS - COLUMN_LEFT,
    );
}

#[test]
fn empty_cell_keeps_its_table_column_and_row_of_empty_cells_takes_no_room() {
    let blocks = vec![table_of(vec![
        vec![Vec::new(), Vec::new()],
        vec![Vec::new(), vec![plain("b")]],
        vec![vec![plain("a")], vec![plain("c")]],
    ])];
    insta::assert_snapshot!(drawn_with_word_positions(blocks));
}

#[test]
fn each_cell_in_cut_row_goes_on_by_itself_on_next_page() {
    let mut blocks: Vec<Block> = (1..=6).map(|line| plain(&line.to_string())).collect();
    blocks.push(row(vec![
        ["a1", "a2", "a3", "a4"].map(plain).to_vec(),
        ["b1", "b2", "b3"].map(plain).to_vec(),
    ]));
    blocks.push(plain("After."));
    insta::assert_snapshot!(drawn(&pages_in_low_window(blocks)));
}

#[test]
fn page_break_in_cell_moves_only_that_cell() {
    let pages = pages_in_low_window(vec![
        row(vec![
            vec![plain("a1"), page_break(), plain("a2")],
            vec![plain("b1"), plain("b2")],
        ]),
        plain("After."),
    ]);
    insta::assert_snapshot!(drawn(&pages));
}

#[test]
fn marker_stands_beside_first_line_of_table_in_list_item() {
    insta::assert_snapshot!(drawn_with_word_positions(vec![bulleted(vec![vec![
        table(&[&["Rope", "Sail"]])
    ]])]));
}

#[test]
fn lanes_of_cells_meet_halfway_and_reach_edges_around_table() {
    let pages = pages_in_tall_window(vec![table(&[&["Rope", "Sail"]])]);
    let column_right = COLUMN_LEFT + COLUMN.width;
    let halfway = COLUMN_LEFT + Pixels(20.0) + SPACE_BETWEEN_TABLE_COLUMNS * 1.5;
    assert_eq!(
        line_and_word(&pages, "Rope").0.lane,
        Lane {
            left: COLUMN_LEFT,
            right: halfway,
        }
    );
    assert_eq!(
        line_and_word(&pages, "Sail").0.lane,
        Lane {
            left: halfway,
            right: column_right,
        }
    );
}

#[test]
fn spanning_cell_lane_covers_its_table_columns() {
    let word = |text: &str| cell_holding(vec![plain(text)]);
    let pages = pages_in_tall_window(vec![table_with_cells(vec![
        vec![over_columns(2, word("Rope")), over_rows(2, word("Sail"))],
        vec![word("Gull"), word("Tern")],
    ])]);
    let column_right = COLUMN_LEFT + COLUMN.width;
    let after_gull = COLUMN_LEFT + Pixels(20.0) + SPACE_BETWEEN_TABLE_COLUMNS * 1.5;
    let after_tern = after_gull + Pixels(20.0) + SPACE_BETWEEN_TABLE_COLUMNS;
    for (word_text, left, right) in [
        ("Rope", COLUMN_LEFT, after_tern),
        ("Sail", after_tern, column_right),
        ("Gull", COLUMN_LEFT, after_gull),
        ("Tern", after_gull, after_tern),
    ] {
        let lane = line_and_word(&pages, word_text).0.lane;
        assert_eq!(lane, Lane { left, right }, "{word_text}");
    }
}

#[test]
fn point_beside_words_finds_word_in_cell_under_it() {
    let three_lines = "The gulls walked along the harbour wall.";
    let pages = pages_in_tall_window(vec![table(&[&["Rope", three_lines]])]);
    let page = &pages[0];
    let (rope_line, rope) = line_and_word(&pages, "Rope");
    let (harbour_line, harbour) = line_and_word(&pages, "harbour");
    assert_eq!(harbour_line.top, rope_line.top);
    assert_eq!(page.word_at(rope.left, rope_line.top), Some(rope));
    assert_eq!(page.word_at(harbour.left, rope_line.top), Some(harbour));
    let (last_line, last_word) = line_and_word(&pages, "wall.");
    assert!(last_line.top > rope_line.top);
    let last_line_middle = last_line.top + last_line.height / 2.0;
    let nearest = |left: Pixels| {
        page.word_point_nearest_to(left, last_line_middle)
            .map(|point| point.word)
    };
    assert_eq!(nearest(rope.left).as_ref(), Some(rope));
    assert_eq!(nearest(last_word.left).as_ref(), Some(last_word));
}
