use std::num::NonZeroUsize;

use content::{
    Alignment, Block, BlockStyle, Border, BorderModel, BorderStyle, Break, Chapter, CharacterCount,
    ColumnSpan, Decoration, Description, Font, FontWeight, Inline, Inside, LanguageTag, LeastLines,
    Length, LineHeight, ListItem, Marker, Picture, PictureFile, PictureHref, PictureSize,
    PictureStyle, RowGroup, RowSpan, Sides, Size, Span, Table, TableCell, TableRow, WhiteSpace,
};

use super::{
    Column, Dimensions, Drawing, Flow, Geometry, Lane, Line, LineKind, Page, Word, lay_out,
    lay_out_notice, lines_on_page, page_holding, rows_on_page, text_area, window_column,
};
use crate::{
    CharacterWidths, FixedWidthMeasurer, LineHeights, LineSpacing, LongWords, Pixels, TextSizes,
    TextStyle, Tone, Typeface,
};

const MOST_BYTES_IN_WORD: usize = 72;
const COLUMN: Column = Column {
    width: Pixels(150.0),
    text_size: Pixels(10.0),
};
const DIMENSIONS: Dimensions = Dimensions {
    window_width: Pixels(400.0),
    window_height: Pixels(200.0),
    line_spacing: LineSpacing::WhereBookSetsNone(2.0),
    picked_alignment: None,
    long_words: LongWords::Split,
    vertical_margin: LineHeights(1.0),
};
const COLUMN_WIDTH: CharacterWidths = CharacterWidths(30);
const TALL_WINDOW: Dimensions = Dimensions {
    window_height: Pixels(1000.0),
    ..DIMENSIONS
};
const COLUMN_LEFT: Pixels = Pixels(125.0);
const SPACE_BETWEEN_TABLE_COLUMNS: Pixels = Pixels(10.0);
const SENTENCE: &str = "The gulls walked along the harbour wall as if they owned it.";
const SENTENCE_WITH_LONG_WORDS: &str =
    "Nobody remembered when the extraordinarily patient harbourmaster had disappeared.";

fn em(text_sizes: f32) -> Length {
    Length::TextSizes(TextSizes(text_sizes))
}

fn px(pixels: f32) -> Length {
    Length::Pixels(Pixels(pixels))
}

fn above_and_below(length: Length) -> Sides<Length> {
    Sides {
        top: length,
        bottom: length,
        ..Sides::all(Length::ZERO)
    }
}

fn span(text: &str) -> Span {
    Span {
        line_height: LineHeight::Normal,
        text: text.to_string(),
        font: Font::default(),
        link: None,
        decorated_run: None,
    }
}

fn text(text: &str) -> Inline {
    Inline::Text(span(text))
}

fn lines_with(style: BlockStyle, inlines: Vec<Inline>) -> Block {
    Block {
        style,
        inside: Inside::Lines(inlines),
    }
}

fn cut_after_any_line(mut block: Block) -> Block {
    block.style.least_lines = LeastLines {
        before_page_end: 1,
        after_page_end: 1,
    };
    match &mut block.inside {
        Inside::Blocks(blocks) => {
            *blocks = std::mem::take(blocks)
                .into_iter()
                .map(cut_after_any_line)
                .collect();
        }
        Inside::Lines(inlines) => {
            for inline in inlines {
                if let Inline::Floated(floated) = inline {
                    **floated = cut_after_any_line(floated.as_ref().clone());
                }
            }
        }
        Inside::ListItem(_) | Inside::Table(_) | Inside::Picture(_) => {}
    }
    block
}

fn plain(text_in_block: &str) -> Block {
    lines_with(BlockStyle::default(), vec![text(text_in_block)])
}

fn paragraph(text_in_block: &str) -> Block {
    lines_with(
        BlockStyle {
            margin: above_and_below(em(1.0)),
            ..BlockStyle::default()
        },
        vec![text(text_in_block)],
    )
}

fn aligned(text_in_block: &str, alignment: Alignment) -> Block {
    lines_with(
        BlockStyle {
            alignment,
            ..BlockStyle::default()
        },
        vec![text(text_in_block)],
    )
}

fn justified(text_in_block: &str) -> Block {
    aligned(text_in_block, Alignment::Justified)
}

fn title(text_in_block: &str) -> Block {
    let size = Size::TextSizes(TextSizes(2.0));
    lines_with(
        BlockStyle {
            margin: above_and_below(em(1.34)),
            font: Font {
                size,
                ..Font::default()
            },
            ..BlockStyle::default()
        },
        vec![Inline::Text(Span {
            font: Font {
                size,
                weight: FontWeight::BOLD,
                ..Font::default()
            },
            ..span(text_in_block)
        })],
    )
}

fn holding(style: BlockStyle, blocks: Vec<Block>) -> Block {
    Block {
        style,
        inside: Inside::Blocks(blocks),
    }
}

fn quote(blocks: Vec<Block>) -> Block {
    holding(
        BlockStyle {
            margin: Sides {
                top: em(1.0),
                right: px(40.0),
                bottom: em(1.0),
                left: px(40.0),
            },
            ..BlockStyle::default()
        },
        blocks,
    )
}

fn list(markers: impl Fn(usize) -> Marker, items: Vec<Vec<Block>>) -> Block {
    holding(
        BlockStyle {
            padding: Sides {
                left: px(40.0),
                ..Sides::all(Length::ZERO)
            },
            ..BlockStyle::default()
        },
        items
            .into_iter()
            .enumerate()
            .map(|(index, blocks)| Block {
                style: BlockStyle::default(),
                inside: Inside::ListItem(ListItem {
                    outside_marker: Some(markers(index + 1)),
                    blocks,
                }),
            })
            .collect(),
    )
}

fn bulleted(items: Vec<Vec<Block>>) -> Block {
    list(|_| Marker::Text(span("\u{2022} ")), items)
}

fn numbered(items: Vec<Vec<Block>>) -> Block {
    list(|number| Marker::Text(span(&format!("{number}. "))), items)
}

fn horizontal_rule() -> Block {
    holding(
        BlockStyle {
            margin: Sides {
                top: em(0.5),
                right: Length::Auto,
                bottom: em(0.5),
                left: Length::Auto,
            },
            decoration: Decoration {
                border: Sides::all(Border {
                    width: Size::Pixels(Pixels(1.0)),
                    style: BorderStyle::Solid,
                }),
                ..Decoration::default()
            },
            ..BlockStyle::default()
        },
        Vec::new(),
    )
}

fn page_break() -> Block {
    holding(
        BlockStyle {
            break_before: Break::Page,
            ..BlockStyle::default()
        },
        Vec::new(),
    )
}

fn empty_block(height: Length) -> Block {
    holding(
        BlockStyle {
            height,
            ..BlockStyle::default()
        },
        Vec::new(),
    )
}

fn code(text_in_block: &str) -> Block {
    lines_with(
        BlockStyle {
            margin: above_and_below(em(1.0)),
            white_space: WhiteSpace::Kept,
            ..BlockStyle::default()
        },
        vec![Inline::Text(Span {
            font: Font {
                typeface: Typeface::CODE,
                ..Font::default()
            },
            ..span(text_in_block)
        })],
    )
}

fn over_rows(count: usize, cell: TableCell) -> TableCell {
    TableCell {
        row_span: RowSpan::Rows(NonZeroUsize::new(count).unwrap()),
        ..cell
    }
}

fn over_columns(count: usize, cell: TableCell) -> TableCell {
    TableCell {
        column_span: ColumnSpan(NonZeroUsize::new(count).unwrap()),
        ..cell
    }
}

fn cell_holding(blocks: Vec<Block>) -> TableCell {
    TableCell {
        blocks,
        ..TableCell::default()
    }
}

fn table_of(rows: Vec<Vec<Vec<Block>>>) -> Block {
    table_with_cells(
        rows.into_iter()
            .map(|cells| cells.into_iter().map(cell_holding).collect())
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
    Block {
        style: BlockStyle::default(),
        inside: Inside::Table(Table {
            border_model: BorderModel::Separated {
                space_between_columns: Size::Pixels(SPACE_BETWEEN_TABLE_COLUMNS),
                space_between_rows: Size::ZERO,
            },
            bodies: vec![RowGroup {
                rows,
                ..RowGroup::default()
            }],
            ..Table::default()
        }),
    }
}

fn table(rows: &[&[&str]]) -> Block {
    table_of(
        rows.iter()
            .map(|cells| cells.iter().map(|text| vec![plain(text)]).collect())
            .collect(),
    )
}

fn picture_of(width: u32, height: u32) -> Picture {
    Picture {
        file: Some(PictureFile {
            href: PictureHref(format!("pictures/{width}x{height}.png")),
            size: PictureSize { width, height },
        }),
        description: Description::Words("A lighthouse".to_string()),
        style: PictureStyle::default(),
        link: None,
        decorated_run: None,
    }
}

fn picture(width: u32, height: u32) -> Block {
    Block {
        style: BlockStyle::default(),
        inside: Inside::Picture(picture_of(width, height)),
    }
}

fn centred_picture(width: u32, height: u32) -> Block {
    Block {
        style: BlockStyle {
            margin: Sides {
                left: Length::Auto,
                right: Length::Auto,
                ..Sides::all(Length::ZERO)
            },
            ..BlockStyle::default()
        },
        inside: Inside::Picture(picture_of(width, height)),
    }
}

fn missing_picture(description: Description) -> Block {
    Block {
        style: BlockStyle::default(),
        inside: Inside::Picture(Picture {
            file: None,
            description,
            style: PictureStyle::default(),
            link: None,
            decorated_run: None,
        }),
    }
}

fn sign(width: u32, height: u32) -> Inline {
    Inline::Picture(Box::new(Picture {
        description: Description::Absent,
        ..picture_of(width, height)
    }))
}

fn english(blocks: Vec<Block>) -> Chapter {
    Chapter {
        anchors: Vec::new(),
        language: Some(LanguageTag("en".to_string())),
        blocks,
        links: Vec::new(),
        decorated_runs: Vec::new(),
        painted_pictures: Vec::new(),
        usual_code_typeface: None,
    }
}

fn chapter() -> Chapter {
    let mut blocks = vec![title("The Harbour")];
    blocks.extend((0..5).map(|_| paragraph(SENTENCE)));
    english(blocks)
}

fn drawn(pages: &[Page]) -> String {
    let mut text = String::new();
    for (index, page) in pages.iter().enumerate() {
        text.push_str(&format!(
            "page {index}, from character {}\n",
            page.start().0
        ));
        for line in &page.lines {
            let words: Vec<&str> = line.words.iter().map(|word| word.text.as_str()).collect();
            let left = line.words.first().map_or(0.0, |word| word.left.0);
            let right = line
                .words
                .last()
                .map_or(0.0, |word| (word.left + word.width).0);
            text.push_str(&format!(
                "  top {:>5} high {:>4} from {:>5} to {:>5}  {}\n",
                line.top.0,
                line.height.0,
                left,
                right,
                words.join(" ")
            ));
        }
        for (border, _) in page.drawn_borders() {
            text.push_str(&format!(
                "  top {:>5} from {:>5} to {:>5}  {:?} border at {:?}, {} high\n",
                border.top.0,
                border.left.0,
                (border.left + border.width).0,
                border.style,
                border.side,
                border.height.0
            ));
        }
        for picture in page.pictures() {
            text.push_str(&format!(
                "  top {:>5} from {:>5} to {:>5}  picture {} high, {}\n",
                picture.top.0,
                picture.left.0,
                (picture.left + picture.width).0,
                picture.height.0,
                match &picture.drawing {
                    Drawing::File(href) => href.0.as_str(),
                    Drawing::Frame => "frame",
                }
            ));
        }
    }
    text
}

fn drawn_with_word_positions(blocks: Vec<Block>) -> String {
    let pages = lay_out(&english(blocks), COLUMN, &TALL_WINDOW, &FixedWidthMeasurer);
    let mut text = String::new();
    for line in pages.iter().flat_map(|page| &page.lines) {
        let words: Vec<String> = line
            .words
            .iter()
            .map(|word| format!("{}@{}", word.text, word.left.0))
            .collect();
        text.push_str(&format!("top {:>5}  {}\n", line.top.0, words.join(" ")));
    }
    text
}

fn pages_in_tall_window(blocks: Vec<Block>) -> Vec<Page> {
    lay_out(&english(blocks), COLUMN, &TALL_WINDOW, &FixedWidthMeasurer)
}

fn drawn_in_tall_window(blocks: Vec<Block>) -> String {
    drawn(&pages_in_tall_window(blocks))
}

fn line_tops(blocks: Vec<Block>) -> Vec<f32> {
    pages_in_tall_window(blocks)[0]
        .lines
        .iter()
        .map(|line| line.top.0)
        .collect()
}

fn first_row_top() -> f32 {
    line_tops(vec![plain("a")])[0]
}

fn tops_from_first_row(blocks: Vec<Block>) -> Vec<f32> {
    let first_row_top = first_row_top();
    line_tops(blocks)
        .into_iter()
        .map(|top| top - first_row_top)
        .collect()
}

#[test]
fn chapter_becomes_pages_with_whole_lines_in_centred_column() {
    insta::assert_snapshot!(drawn(&lay_out(
        &chapter(),
        COLUMN,
        &DIMENSIONS,
        &FixedWidthMeasurer
    )));
}

#[test]
fn no_line_is_cut_by_vertical_margin() {
    let margin = (COLUMN.text_size * DIMENSIONS.line_spacing * DIMENSIONS.vertical_margin).0;
    for page in lay_out(&chapter(), COLUMN, &DIMENSIONS, &FixedWidthMeasurer) {
        for line in &page.lines {
            assert!(line.top.0 >= margin, "a line starts at {}", line.top.0);
            let bottom = (line.top + line.height).0;
            assert!(
                bottom <= DIMENSIONS.window_height.0 - margin,
                "a line ends at {bottom}"
            );
        }
    }
}

#[test]
fn paragraph_is_justified_only_when_book_says_so() {
    insta::assert_snapshot!(drawn_in_tall_window(vec![
        justified(SENTENCE),
        plain(SENTENCE),
    ]));
}

#[test]
fn paragraph_is_hyphenated_in_chapter_language() {
    insta::assert_snapshot!(drawn_in_tall_window(vec![justified(
        SENTENCE_WITH_LONG_WORDS
    )]));
}

#[test]
fn chapter_with_no_language_is_justified_without_hyphens() {
    let chapter = Chapter {
        anchors: Vec::new(),
        language: None,
        blocks: vec![justified(SENTENCE_WITH_LONG_WORDS)],
        links: Vec::new(),
        decorated_runs: Vec::new(),
        painted_pictures: Vec::new(),
        usual_code_typeface: None,
    };
    insta::assert_snapshot!(drawn(&lay_out(
        &chapter,
        COLUMN,
        &TALL_WINDOW,
        &FixedWidthMeasurer
    )));
}

#[test]
fn neighbouring_block_margins_become_larger_one() {
    let small_then_large = vec![
        lines_with(
            BlockStyle {
                margin: above_and_below(px(5.0)),
                ..BlockStyle::default()
            },
            vec![text("a")],
        ),
        lines_with(
            BlockStyle {
                margin: above_and_below(px(30.0)),
                ..BlockStyle::default()
            },
            vec![text("b")],
        ),
    ];
    assert_eq!(tops_from_first_row(small_then_large), [5.0, 55.0]);
}

#[test]
fn first_and_last_block_inside_join_their_margins_with_block_around_them() {
    let inside_margins = || {
        vec![
            lines_with(
                BlockStyle {
                    margin: above_and_below(px(30.0)),
                    ..BlockStyle::default()
                },
                vec![text("a")],
            ),
            plain("b"),
        ]
    };
    let without_padding = holding(
        BlockStyle {
            margin: above_and_below(px(10.0)),
            ..BlockStyle::default()
        },
        inside_margins(),
    );
    assert_eq!(
        tops_from_first_row(vec![without_padding, plain("c")]),
        [30.0, 80.0, 110.0]
    );
    let with_padding = holding(
        BlockStyle {
            margin: above_and_below(px(10.0)),
            padding: above_and_below(px(1.0)),
            ..BlockStyle::default()
        },
        inside_margins(),
    );
    assert_eq!(
        tops_from_first_row(vec![with_padding, plain("c")]),
        [41.0, 91.0, 122.0]
    );
}

#[test]
fn negative_margin_pulls_next_block_up() {
    let pulled_up = lines_with(
        BlockStyle {
            margin: above_and_below(px(-5.0)),
            ..BlockStyle::default()
        },
        vec![text("b")],
    );
    let after_margin = lines_with(
        BlockStyle {
            margin: above_and_below(px(10.0)),
            ..BlockStyle::default()
        },
        vec![text("a")],
    );
    assert_eq!(
        tops_from_first_row(vec![after_margin, pulled_up]),
        [10.0, 35.0]
    );
}

#[test]
fn empty_block_lets_margins_through_and_takes_its_height() {
    assert_eq!(
        tops_from_first_row(vec![
            paragraph("a"),
            empty_block(Length::Auto),
            paragraph("b")
        ]),
        [10.0, 40.0]
    );
    assert_eq!(
        tops_from_first_row(vec![plain("a"), empty_block(em(1.0)), plain("b")]),
        [0.0, 30.0]
    );
}

#[test]
fn padding_and_margin_on_each_side_narrow_block() {
    insta::assert_snapshot!(drawn_with_word_positions(vec![
        plain("abc def"),
        lines_with(
            BlockStyle {
                margin: Sides {
                    top: px(3.0),
                    right: px(20.0),
                    bottom: px(4.0),
                    left: px(10.0),
                },
                padding: Sides {
                    top: px(1.0),
                    right: Length::Percent(0.1),
                    bottom: px(2.0),
                    left: em(1.0),
                },
                alignment: Alignment::Right,
                ..BlockStyle::default()
            },
            vec![text("ghi jkl")],
        ),
        plain("mno"),
    ]));
}

#[test]
fn quote_takes_margin_on_both_sides() {
    insta::assert_snapshot!(drawn_in_tall_window(vec![
        paragraph(SENTENCE),
        quote(vec![paragraph(SENTENCE), paragraph(SENTENCE)]),
        paragraph(SENTENCE),
    ]));
}

#[test]
fn title_takes_its_size_and_margins() {
    let pages = pages_in_tall_window(vec![paragraph("a"), title("Gulls"), paragraph("b")]);
    let tops: Vec<f32> = pages[0].lines.iter().map(|line| line.top.0).collect();
    let first = tops[0];
    assert_eq!(
        tops,
        [
            first,
            first + 20.0 + 13.4,
            first + 20.0 + 13.4 + 40.0 + 13.4
        ]
    );
    assert_eq!(pages[0].lines[1].words[0].style.size, Pixels(20.0));
    assert!(pages[0].lines[1].words[0].style.weight == FontWeight::BOLD);
}

#[test]
fn line_height_comes_from_block_or_from_line_spacing_when_normal() {
    let with_line_height = |line_height: LineHeight| {
        let pages = pages_in_tall_window(vec![lines_with(
            BlockStyle {
                font: Font {
                    size: Size::Pixels(Pixels(12.0)),
                    ..Font::default()
                },
                line_height,
                ..BlockStyle::default()
            },
            vec![Inline::Text(Span {
                font: Font {
                    size: Size::Pixels(Pixels(12.0)),
                    ..Font::default()
                },
                line_height,
                ..span("ab")
            })],
        )]);
        let line = &pages[0].lines[0];
        let rounded = |pixels: Pixels| (pixels.0 * 100.0).round() / 100.0;
        (rounded(line.height), rounded(line.baseline - line.top))
    };
    assert_eq!(with_line_height(LineHeight::Normal), (24.0, 15.6));
    assert_eq!(with_line_height(LineHeight::Factor(1.5)), (18.0, 12.6));
    assert_eq!(
        with_line_height(LineHeight::Size(Size::Pixels(Pixels(30.0)))),
        (30.0, 18.6)
    );
    assert_eq!(
        with_line_height(LineHeight::Size(Size::TextSizes(TextSizes(1.5)))),
        (15.0, 11.1)
    );
}

#[test]
fn larger_text_in_line_makes_line_taller() {
    let pages = pages_in_tall_window(vec![lines_with(
        BlockStyle::default(),
        vec![
            text("small "),
            Inline::Text(Span {
                font: Font {
                    size: Size::TextSizes(TextSizes(2.0)),
                    ..Font::default()
                },
                ..span("large")
            }),
        ],
    )]);
    let line = &pages[0].lines[0];
    assert_eq!(line.height, Pixels(40.0));
    assert_eq!(line.baseline - line.top, Pixels(26.0));
    assert_eq!(line.words[1].style.size, Pixels(20.0));
}

#[test]
fn text_indent_moves_first_line_only_and_can_hang() {
    let indented = |text_indent: Length| {
        let pages = pages_in_tall_window(vec![lines_with(
            BlockStyle {
                text_indent,
                margin: Sides {
                    left: px(20.0),
                    ..Sides::all(Length::ZERO)
                },
                ..BlockStyle::default()
            },
            vec![text(SENTENCE)],
        )]);
        pages[0]
            .lines
            .iter()
            .take(2)
            .map(|line| (line.words[0].left - COLUMN_LEFT).0)
            .collect::<Vec<f32>>()
    };
    assert_eq!(indented(Length::ZERO), [20.0, 20.0]);
    assert_eq!(indented(em(1.5)), [35.0, 20.0]);
    assert_eq!(indented(px(-20.0)), [0.0, 20.0]);
    assert_eq!(indented(Length::Percent(0.1)), [33.0, 20.0]);
}

#[test]
fn each_alignment_puts_line_in_its_place() {
    insta::assert_snapshot!(drawn_with_word_positions(vec![
        aligned("start of it", Alignment::Start),
        aligned("end of it", Alignment::End),
        aligned("left of it", Alignment::Left),
        aligned("right of it", Alignment::Right),
        aligned("centre of it", Alignment::Centred),
        aligned(SENTENCE, Alignment::Justified),
    ]));
}

#[test]
fn list_has_marker_for_each_item_beside_its_first_line() {
    insta::assert_snapshot!(drawn_with_word_positions(vec![
        plain(SENTENCE),
        bulleted(vec![vec![plain("Rope")], vec![plain(SENTENCE)]]),
        numbered(vec![
            vec![
                plain("Sails"),
                bulleted(vec![vec![plain("Main")], vec![plain("Jib")]])
            ],
            vec![plain("Oars")],
        ]),
        plain(SENTENCE),
    ]));
}

#[test]
fn line_starts_count_characters_inside_quotes_and_lists() {
    let pages = pages_in_tall_window(vec![
        quote(vec![paragraph("abc def")]),
        bulleted(vec![vec![paragraph("ghi")]]),
        paragraph("jkl"),
    ]);
    let starts: Vec<usize> = pages[0].lines.iter().map(|line| line.start.0).collect();
    assert_eq!(starts, vec![0, 7, 10]);
}

#[test]
fn narrow_window_shrinks_column() {
    let dimensions = Dimensions {
        window_width: Pixels(120.0),
        ..DIMENSIONS
    };
    let column = window_column(
        dimensions.window_width,
        COLUMN.text_size,
        COLUMN_WIDTH,
        &FixedWidthMeasurer,
    );
    let pages = lay_out(&chapter(), column, &dimensions, &FixedWidthMeasurer);
    let rightmost = pages
        .iter()
        .flat_map(|page| &page.lines)
        .flat_map(|line| &line.words)
        .map(|word| (word.left + word.width).0)
        .fold(0.0, f32::max);
    assert!(rightmost <= 110.0, "a word ends at {rightmost}");
}

#[test]
fn empty_chapter_has_no_pages() {
    let empty_chapters = [
        Vec::new(),
        vec![empty_block(Length::Auto)],
        vec![page_break(), page_break()],
        vec![missing_picture(Description::Empty)],
        vec![horizontal_rule()],
        vec![lines_with(
            BlockStyle::default(),
            vec![text(" "), Inline::LineBreak],
        )],
    ];
    for blocks in empty_chapters {
        let pages = lay_out(
            &english(blocks.clone()),
            COLUMN,
            &DIMENSIONS,
            &FixedWidthMeasurer,
        );
        assert_eq!(pages, Vec::<Page>::new(), "{blocks:?}");
    }
}

#[test]
fn page_holding_place_is_last_one_that_starts_before_it() {
    let pages = lay_out(&chapter(), COLUMN, &DIMENSIONS, &FixedWidthMeasurer);
    assert!(pages.len() >= 3);
    assert_eq!(page_holding(&pages, CharacterCount(0)), 0);
    assert_eq!(page_holding(&pages, pages[1].start()), 1);
    assert_eq!(
        page_holding(&pages, CharacterCount(pages[2].start().0 - 1)),
        1
    );
    assert_eq!(
        page_holding(&pages, CharacterCount(usize::MAX)),
        pages.len() - 1
    );
}

#[test]
fn kept_white_space_keeps_line_breaks_and_spaces_and_wraps_long_line() {
    insta::assert_snapshot!(drawn_with_word_positions(vec![
        paragraph(SENTENCE),
        code("fn main() {\n    let keeper = Keeper::of(lighthouse);\n\n    keeper.light();\n}"),
        paragraph(SENTENCE),
    ]));
}

#[test]
fn monospace_text_takes_code_font_at_its_own_size() {
    let pages = pages_in_tall_window(vec![code("let lamp = 1;")]);
    let words: Vec<&str> = pages[0].lines[0]
        .words
        .iter()
        .map(|word| word.text.as_str())
        .collect();
    assert_eq!(words, ["let ", "lamp ", "= ", "1;"]);
    let word = &pages[0].lines[0].words[0];
    assert_eq!(word.style.typeface, Typeface::CODE);
    assert_eq!(word.style.size, COLUMN.text_size);
}

#[test]
fn spaces_alone_or_lone_line_break_make_blank_line() {
    let non_breaking_space = lines_with(BlockStyle::default(), vec![text("\u{a0}")]);
    let lone_line_break = lines_with(BlockStyle::default(), vec![Inline::LineBreak]);
    let spaces_in_code = lines_with(
        BlockStyle {
            white_space: WhiteSpace::Kept,
            ..BlockStyle::default()
        },
        vec![text("  \n ")],
    );
    assert_eq!(
        tops_from_first_row(vec![
            plain("a"),
            non_breaking_space,
            lone_line_break,
            spaces_in_code,
            plain("b"),
        ]),
        [0.0, 20.0, 40.0, 60.0, 80.0, 100.0]
    );
}

#[test]
fn line_break_ends_line_and_one_at_block_end_adds_none() {
    let pages = pages_in_tall_window(vec![
        lines_with(
            BlockStyle {
                alignment: Alignment::Justified,
                ..BlockStyle::default()
            },
            vec![
                text("The gulls"),
                Inline::LineBreak,
                Inline::LineBreak,
                text("walked."),
                Inline::LineBreak,
            ],
        ),
        plain("Next."),
    ]);
    let lines: Vec<String> = pages[0]
        .lines
        .iter()
        .map(|line| {
            let words: Vec<&str> = line.words.iter().map(|word| word.text.as_str()).collect();
            words.join(" ")
        })
        .collect();
    assert_eq!(lines, ["The gulls", "", "walked.", "Next."]);
    assert_eq!(pages[0].lines[0].words[1].left, COLUMN_LEFT + Pixels(20.0));
}

#[test]
fn table_that_fits_keeps_columns_side_by_side() {
    insta::assert_snapshot!(drawn_with_word_positions(vec![
        paragraph("Before."),
        table(&[
            &["Ship", "Day"],
            &["Arrow", "Thursday"],
            &["Gull", "Monday"]
        ]),
        paragraph("After."),
    ]));
}

#[test]
fn wide_table_fits_column_and_wraps_cell_text() {
    insta::assert_snapshot!(drawn_with_word_positions(vec![table(&[
        &["Ship", "What the keeper wrote about it"],
        &["Arrow", SENTENCE],
        &["Gull"],
    ])]));
}

#[test]
fn block_picture_starts_at_left_and_one_with_auto_margins_is_centred() {
    insta::assert_snapshot!(drawn_in_tall_window(vec![
        paragraph(SENTENCE),
        picture(60, 50),
        centred_picture(60, 50),
        paragraph(SENTENCE),
    ]));
}

#[test]
fn picture_wider_than_column_is_shrunk_to_it() {
    insta::assert_snapshot!(drawn_in_tall_window(vec![picture(600, 300)]));
}

#[test]
fn picture_taller_than_page_is_shrunk_to_it() {
    insta::assert_snapshot!(drawn(&lay_out(
        &english(vec![picture(100, 640)]),
        COLUMN,
        &DIMENSIONS,
        &FixedWidthMeasurer
    )));
}

#[test]
fn picture_that_does_not_fit_below_text_moves_to_next_page() {
    insta::assert_snapshot!(drawn(&lay_out(
        &english(vec![
            paragraph(SENTENCE),
            picture(60, 110),
            paragraph(SENTENCE)
        ]),
        COLUMN,
        &DIMENSIONS,
        &FixedWidthMeasurer
    )));
}

#[test]
fn space_above_picture_at_page_top_keeps_as_much_as_fits_over_picture() {
    let top_below = |space: f32| {
        let mut picture = picture(60, 150);
        picture.style.margin.top = px(space);
        let pages = lay_out(
            &english(vec![picture]),
            COLUMN,
            &DIMENSIONS,
            &FixedWidthMeasurer,
        );
        assert_eq!(pages.len(), 1);
        pages[0].pictures().next().unwrap().top
    };
    assert_eq!(top_below(5.0), Pixels(25.0));
    assert_eq!(top_below(10.0), Pixels(30.0));
    assert_eq!(top_below(40.0), Pixels(30.0));
}

#[test]
fn page_with_only_picture_has_its_own_place() {
    let pages = lay_out(
        &english(vec![paragraph("abc"), picture(60, 150), paragraph("def")]),
        COLUMN,
        &DIMENSIONS,
        &FixedWidthMeasurer,
    );
    let starts: Vec<usize> = pages.iter().map(|page| page.start().0).collect();
    assert_eq!(starts, vec![0, 3, 4]);
}

#[test]
fn block_picture_that_cannot_be_shown_shows_grey_description_at_its_top() {
    let pages = pages_in_tall_window(vec![
        paragraph(SENTENCE),
        missing_picture(Description::Words("A lighthouse".to_string())),
        paragraph(SENTENCE),
    ]);
    let description_line = pages[0]
        .lines
        .iter()
        .find(|line| line.words[0].text == "A")
        .unwrap();
    assert_eq!(description_line.words[0].style.tone, Tone::Grey);
    insta::assert_snapshot!(drawn(&pages));
}

#[test]
fn block_picture_with_empty_description_and_no_size_leaves_no_trace() {
    assert_eq!(
        drawn_in_tall_window(vec![
            paragraph(SENTENCE),
            missing_picture(Description::Empty),
            paragraph(SENTENCE)
        ]),
        drawn_in_tall_window(vec![paragraph(SENTENCE), paragraph(SENTENCE)])
    );
}

#[test]
fn notice_is_one_page_with_one_grey_line_in_middle() {
    let pages = lay_out_notice(
        "this chapter cannot be read",
        COLUMN,
        &TALL_WINDOW,
        &FixedWidthMeasurer,
    );
    assert_eq!(pages.len(), 1);
    assert!(
        pages[0]
            .lines
            .iter()
            .flat_map(|line| &line.words)
            .all(|word| word.style.tone == Tone::Grey)
    );
    insta::assert_snapshot!(drawn(&pages));
}

#[test]
fn page_break_starts_new_page_and_keeps_margin_after_it() {
    let pages = pages_in_tall_window(vec![
        paragraph(SENTENCE),
        page_break(),
        title("Part Two"),
        paragraph(SENTENCE),
    ]);
    assert_eq!(pages.len(), 2);
    assert_eq!(
        pages[1].lines[0].top,
        pages[0].lines[0].top - Pixels(10.0) + Pixels(13.4)
    );
    insta::assert_snapshot!(drawn(&pages));
}

#[test]
fn full_page_holds_as_many_lines_as_it_has_room_for_at_every_text_size() {
    let dimensions = Dimensions {
        window_width: Pixels(900.0),
        window_height: Pixels(650.0),
        line_spacing: LineSpacing::WhereBookSetsNone(1.45),
        picked_alignment: None,
        long_words: LongWords::Split,
        vertical_margin: LineHeights(2.0),
    };
    for text_size in (8..=40).map(|size| Pixels(size as f32)) {
        let column = Column {
            width: Pixels(600.0),
            text_size,
        };
        let room = rows_on_page(text_size, &dimensions);
        let blocks = (0..=room).map(|_| plain("A full row.")).collect();
        let pages = lay_out(&english(blocks), column, &dimensions, &FixedWidthMeasurer);
        assert_eq!(pages[0].lines.len(), room, "{text_size:?}");
    }
}

#[test]
fn margin_at_page_top_is_dropped_when_text_filled_page_before() {
    let rows_on_page = Geometry::new(COLUMN, &DIMENSIONS).rows_on_page;
    let mut blocks: Vec<Block> = (0..rows_on_page).map(|_| plain("A full row.")).collect();
    blocks.push(paragraph("The top of the next page."));
    blocks.push(paragraph("Under a margin."));
    let pages = lay_out(&english(blocks), COLUMN, &DIMENSIONS, &FixedWidthMeasurer);
    assert_eq!(pages[1].lines[0].top, pages[0].lines[0].top);
    assert_eq!(pages[1].lines[1].top, pages[1].lines[0].top + Pixels(30.0));
}

#[test]
fn horizontal_rule_is_drawn_by_its_borders_across_its_block() {
    insta::assert_snapshot!(drawn_in_tall_window(vec![
        paragraph("The first scene ends."),
        horizontal_rule(),
        paragraph("The second scene begins."),
        quote(vec![
            paragraph("Quoted."),
            horizontal_rule(),
            paragraph("Quoted again."),
        ]),
    ]));
}

#[test]
fn horizontal_rule_holds_no_characters() {
    let chapter = english(vec![
        paragraph("One."),
        horizontal_rule(),
        paragraph("Two."),
    ]);
    assert_eq!(chapter.length(), CharacterCount(8));
    let pages = lay_out(&chapter, COLUMN, &TALL_WINDOW, &FixedWidthMeasurer);
    assert_eq!(pages[0].lines[1].start, CharacterCount(4));
}

#[test]
fn page_breaks_leave_no_empty_page() {
    let with_breaks = english(vec![
        page_break(),
        paragraph(SENTENCE),
        page_break(),
        page_break(),
        bulleted(vec![vec![page_break(), paragraph("Rope")]]),
        page_break(),
    ]);
    let pages = lay_out(&with_breaks, COLUMN, &TALL_WINDOW, &FixedWidthMeasurer);
    assert_eq!(pages.len(), 2);
    assert!(pages.iter().all(|page| !page.lines.is_empty()));
    let marker_and_first_word: Vec<&str> = pages[1].lines[0]
        .words
        .iter()
        .map(|word| word.text.as_str())
        .collect();
    assert_eq!(marker_and_first_word, ["\u{2022}", "Rope"]);
    assert_eq!(
        pages[1].lines[0].words[1].left,
        pages_in_tall_window(vec![bulleted(vec![vec![paragraph("Rope")]])])[0].lines[0].words[1]
            .left
    );
}

#[test]
fn chapter_length_is_count_that_pages_are_laid_out_by() {
    let chapter = english(vec![
        title("The Harbour"),
        paragraph(SENTENCE),
        quote(vec![paragraph(SENTENCE_WITH_LONG_WORDS)]),
        numbered(vec![
            vec![paragraph("nets")],
            vec![paragraph("ropes"), code("tar")],
        ]),
        code("let tide = high;\nlet boats = 3;"),
        table(&[&["boat", "berth"], &["Gannet", "four"]]),
        picture(40, 20),
        missing_picture(Description::Words("a map of the harbour".to_string())),
        missing_picture(Description::Absent),
        missing_picture(Description::Empty),
        lines_with(BlockStyle::default(), vec![Inline::LineBreak, sign(10, 10)]),
        page_break(),
        paragraph(SENTENCE),
    ]);
    let geometry = Geometry::new(COLUMN, &DIMENSIONS);
    let mut flow = Flow::new(&DIMENSIONS, &geometry, &FixedWidthMeasurer, None, &[], &[]);
    for block in &chapter.blocks {
        flow.add_block(block, geometry.column());
    }
    assert_eq!(chapter.length(), flow.characters);
    assert!(chapter.length() > CharacterCount(SENTENCE.len() * 2));
}

#[test]
fn line_is_first_in_block_or_after_line_break_or_wrapped() {
    let pages = pages_in_tall_window(vec![
        title("Gulls"),
        lines_with(
            BlockStyle::default(),
            vec![text(SENTENCE), Inline::LineBreak, text("Boats")],
        ),
        code("let tide;\nlet boats;"),
    ]);
    let kinds: Vec<(&str, LineKind)> = pages[0]
        .lines
        .iter()
        .map(|line| (line.words[0].text.as_str(), line.kind))
        .collect();
    assert_eq!(
        kinds,
        [
            ("Gulls", LineKind::FirstInBlock),
            ("The", LineKind::FirstInBlock),
            ("harbour", LineKind::Wrapped),
            ("it.", LineKind::Wrapped),
            ("Boats", LineKind::AfterLineBreak),
            ("let ", LineKind::FirstInBlock),
            ("let ", LineKind::AfterLineBreak),
        ]
    );
}

fn word(left: f32, text: &str, first_character: usize) -> Word {
    Word {
        left: Pixels(left),
        width: Pixels(text.chars().count() as f32 * 5.0),
        text: text.to_string(),
        style: TextStyle::reading(Pixels(10.0)),
        characters_in_chapter: Some(
            CharacterCount(first_character)..CharacterCount(first_character + text.chars().count()),
        ),
    }
}

const LANE: Lane = Lane {
    left: Pixels(100.0),
    right: Pixels(200.0),
};

fn page_with_two_lines() -> Page {
    Page {
        lines: vec![
            Line {
                text_size: Pixels(10.0),
                top: Pixels(20.0),
                height: Pixels(20.0),
                baseline: Pixels(33.0),
                text_top: Pixels(20.0),
                text_height: Pixels(20.0),
                start: CharacterCount(0),
                kind: LineKind::FirstInBlock,
                lane: LANE,
                words: vec![word(100.0, "The", 0), word(120.0, "gulls", 4)],
                pictures: Vec::new(),
                wide_table_cell: None,
                floated_line_starts: Vec::new(),
                borders: Vec::new(),
                grounds: Vec::new(),
            },
            Line {
                text_size: Pixels(10.0),
                top: Pixels(40.0),
                height: Pixels(20.0),
                baseline: Pixels(53.0),
                text_top: Pixels(40.0),
                text_height: Pixels(20.0),
                start: CharacterCount(10),
                kind: LineKind::Wrapped,
                lane: LANE,
                words: vec![word(100.0, "walked", 10)],
                pictures: Vec::new(),
                wide_table_cell: None,
                floated_line_starts: Vec::new(),
                borders: Vec::new(),
                grounds: Vec::new(),
            },
        ],
        ..Page::default()
    }
}

#[test]
fn word_at_point_holds_that_point() {
    let page = page_with_two_lines();
    let found = page.word_at(Pixels(130.0), Pixels(30.0)).unwrap();
    assert_eq!(found.text, "gulls");
    assert_eq!(page.word_at(Pixels(117.0), Pixels(30.0)), None);
    assert_eq!(page.word_at(Pixels(130.0), Pixels(90.0)), None);
}

#[test]
fn nearest_word_is_found_for_point_off_text() {
    let page = page_with_two_lines();
    let below_text = page
        .word_point_nearest_to(Pixels(400.0), Pixels(300.0))
        .unwrap();
    assert_eq!(below_text.word.text, "walked");
    assert_eq!(below_text.left, Pixels(130.0));
    let above_text = page
        .word_point_nearest_to(Pixels(0.0), Pixels(0.0))
        .unwrap();
    assert_eq!(above_text.word.text, "The");
    assert_eq!(above_text.left, Pixels(100.0));
    assert_eq!(
        Page::default().word_point_nearest_to(Pixels(0.0), Pixels(0.0)),
        None
    );
}

#[test]
fn character_at_point_is_measured_inside_word() {
    let gulls = word(120.0, "gulls", 4);
    let at = |left: f32| gulls.character_at(Pixels(left), &FixedWidthMeasurer);
    assert_eq!(at(121.0), Some(CharacterCount(4)));
    assert_eq!(at(131.0), Some(CharacterCount(6)));
    assert_eq!(at(0.0), Some(CharacterCount(4)));
    assert_eq!(at(900.0), Some(CharacterCount(8)));
}

#[test]
fn added_hyphen_is_no_chapter_character() {
    let mut first_half = word(100.0, "be-", 20);
    first_half.characters_in_chapter = Some(CharacterCount(20)..CharacterCount(22));
    let at_hyphen = first_half.character_at(Pixels(112.0), &FixedWidthMeasurer);
    assert_eq!(at_hyphen, Some(CharacterCount(21)));
}

#[test]
fn justified_line_puts_no_space_between_picture_and_comma() {
    let pages = pages_in_tall_window(vec![lines_with(
        BlockStyle {
            alignment: Alignment::Justified,
            ..BlockStyle::default()
        },
        vec![
            text("The gulls saw "),
            sign(10, 10),
            text(", and they walked along the harbour wall as if they owned it."),
        ],
    )]);
    let picture = pages[0].pictures().next().unwrap();
    let line = &pages[0].lines[0];
    let comma = line.words.iter().find(|word| word.text == ",").unwrap();
    assert_eq!(comma.left, picture.left + picture.width);
    let last_word = line.words.last().unwrap();
    let justified_right = COLUMN_LEFT + COLUMN.width;
    assert!(
        ((last_word.left + last_word.width) - justified_right)
            .0
            .abs()
            < 0.01
    );
}

#[test]
fn picture_taller_than_page_shrinks_until_its_line_fits() {
    let pages = lay_out(
        &english(vec![lines_with(
            BlockStyle::default(),
            vec![text("A "), sign(10, 1000)],
        )]),
        COLUMN,
        &DIMENSIONS,
        &FixedWidthMeasurer,
    );
    let page_height = Pixels(160.0);
    let line = &pages[0].lines[0];
    assert_eq!(line.height, page_height);
    assert_eq!(pages[0].pictures().next().unwrap().height, Pixels(153.0));
}

#[test]
fn line_with_picture_taller_than_text_grows_to_hold_it_on_baseline() {
    let pages = pages_in_tall_window(vec![
        lines_with(BlockStyle::default(), vec![sign(10, 30), text(" Gulls")]),
        plain(SENTENCE),
    ]);
    let line = &pages[0].lines[0];
    let picture = pages[0].pictures().next().unwrap();
    assert_eq!(line.height, Pixels(37.0));
    assert_eq!(picture.top, line.top);
    assert_eq!(picture.top + picture.height, line.baseline);
    assert_eq!(line.text_top + line.text_height, line.top + line.height);
    assert_eq!(pages[0].lines[1].top, line.top + line.height);
}

mod decorated_blocks;
mod decorated_runs;
mod floated_pictures;
mod floated_text;
mod page_ends;
mod painted_pictures;
mod table_cells;
mod table_look;
mod table_repeats;
mod table_rows;
mod text_direction;

#[test]
fn words_take_little_memory() {
    assert!(size_of::<Word>() <= MOST_BYTES_IN_WORD);
    let chapter = Chapter {
        blocks: vec![paragraph(SENTENCE)],
        ..Chapter::default()
    };
    let pages = lay_out(&chapter, COLUMN, &DIMENSIONS, &FixedWidthMeasurer);
    for line in pages.iter().flat_map(|page| &page.lines) {
        assert_eq!(line.words.capacity(), line.words.len());
    }
}

#[test]
fn picked_line_spacing_leaves_place_of_rows_and_changes_how_many_lines_fit() {
    let with = |line_spacing: LineSpacing| Dimensions {
        window_height: Pixels(400.0),
        line_spacing,
        ..DIMENSIONS
    };
    let of_book = with(LineSpacing::WhereBookSetsNone(1.45));
    let picked = with(LineSpacing::InEveryBook(2.9));
    let size = COLUMN.text_size;
    assert_eq!(rows_on_page(size, &of_book), 25);
    assert_eq!(rows_on_page(size, &picked), 25);
    assert_eq!(lines_on_page(size, &of_book), 25);
    assert_eq!(lines_on_page(size, &picked), 12);
    assert_eq!(text_area(COLUMN, &of_book), text_area(COLUMN, &picked));
}
