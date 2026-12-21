use content::{
    Alignment, Block, BlockQuote, Chapter, CharacterCount, CodeBlock, Heading, HeadingLevel,
    Inline, LanguageTag, List, ListItem, ListKind, Paragraph, Picture, PictureFile, PictureHref,
    PictureSize, Span, Table, TableCell, TableRow,
};

use super::{
    Column, Dimensions, FirstParagraph, Flow, Geometry, Line, Page, Word, lay_out, lay_out_notice,
    page_holding, window_column,
};
use crate::{CharacterWidths, FixedWidthMeasurer, LineHeights, Pixels, TextStyle, Tone, Typeface};

const COLUMN: Column = Column {
    width: Pixels(150.0),
    text_size: Pixels(10.0),
};
const DIMENSIONS: Dimensions = Dimensions {
    window_width: Pixels(400.0),
    window_height: Pixels(200.0),
    line_spacing: 2.0,
    vertical_margin: LineHeights(1.0),
};
const COLUMN_WIDTH: CharacterWidths = CharacterWidths(30);
const TALL_WINDOW: Dimensions = Dimensions {
    window_height: Pixels(1000.0),
    ..DIMENSIONS
};
const SENTENCE: &str = "The gulls walked along the harbour wall as if they owned it.";
const HEBREW_WORD: &str = "\u{5e9}\u{5dc}\u{5d5}\u{5dd}";
const SENTENCE_WITH_LONG_WORDS: &str =
    "Nobody remembered when the extraordinarily patient harbourmaster had disappeared.";

fn plain(text: &str) -> Vec<Span> {
    vec![Span {
        text: text.to_string(),
        is_italic: false,
        is_bold: false,
        link: None,
    }]
}

fn plain_inlines(text: &str) -> Vec<Inline> {
    plain(text).into_iter().map(Inline::Text).collect()
}

fn heading(text: &str) -> Block {
    Block::Heading(Heading {
        level: HeadingLevel::One,
        alignment: Alignment::Start,
        inlines: plain_inlines(text),
    })
}

fn aligned(text: &str, alignment: Alignment) -> Block {
    Block::Paragraph(Paragraph {
        alignment,
        inlines: plain_inlines(text),
    })
}

fn paragraph(text: &str) -> Block {
    aligned(text, Alignment::Start)
}

fn list(kind: ListKind, items: Vec<Vec<Block>>) -> Block {
    Block::List(List {
        kind,
        items: items
            .into_iter()
            .map(|blocks| ListItem { blocks })
            .collect(),
    })
}

fn english(blocks: Vec<Block>) -> Chapter {
    Chapter {
        anchors: Vec::new(),
        language: Some(LanguageTag("en".to_string())),
        blocks,
    }
}

fn chapter() -> Chapter {
    let mut blocks = vec![heading("The Harbour")];
    blocks.extend((0..5).map(|_| paragraph(SENTENCE)));
    english(blocks)
}

fn drawn(pages: &[Page]) -> String {
    let mut text = String::new();
    for (index, page) in pages.iter().enumerate() {
        text.push_str(&format!("page {index}, from character {}\n", page.start.0));
        for line in &page.lines {
            let words: Vec<&str> = line.words.iter().map(|word| word.text.as_str()).collect();
            let left = line.words.first().map_or(0.0, |word| word.left.0);
            let right = line
                .words
                .last()
                .map_or(0.0, |word| (word.left + word.width).0);
            text.push_str(&format!(
                "  top {:>5} from {:>5} to {:>5}  {}\n",
                line.top.0,
                left,
                right,
                words.join(" ")
            ));
        }
        for horizontal_rule in &page.horizontal_rules {
            text.push_str(&format!(
                "  centre {:>5} from {:>5} to {:>5}  horizontal rule\n",
                horizontal_rule.vertical_centre.0,
                horizontal_rule.left.0,
                (horizontal_rule.left + horizontal_rule.width).0
            ));
        }
        for picture in &page.pictures {
            text.push_str(&format!(
                "  top {:>5} from {:>5} to {:>5}  picture {} high, {}\n",
                picture.top.0,
                picture.left.0,
                (picture.left + picture.width).0,
                picture.height.0,
                picture.href.0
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

fn drawn_in_tall_window(blocks: Vec<Block>) -> String {
    drawn(&lay_out(
        &english(blocks),
        COLUMN,
        &TALL_WINDOW,
        &FixedWidthMeasurer,
    ))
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
fn every_paragraph_is_justified_with_indent_and_no_gap_before_it() {
    insta::assert_snapshot!(drawn_in_tall_window(vec![
        paragraph(SENTENCE),
        paragraph(SENTENCE),
    ]));
}

#[test]
fn paragraph_is_hyphenated_in_chapter_language() {
    insta::assert_snapshot!(drawn_in_tall_window(vec![paragraph(
        SENTENCE_WITH_LONG_WORDS
    )]));
}

#[test]
fn chapter_with_no_language_is_justified_without_hyphens() {
    let chapter = Chapter {
        anchors: Vec::new(),
        language: None,
        blocks: vec![paragraph(SENTENCE_WITH_LONG_WORDS)],
    };
    insta::assert_snapshot!(drawn(&lay_out(
        &chapter,
        COLUMN,
        &TALL_WINDOW,
        &FixedWidthMeasurer
    )));
}

#[test]
fn heading_has_gap_around_it_and_is_not_justified() {
    insta::assert_snapshot!(drawn_in_tall_window(vec![
        paragraph(SENTENCE),
        heading("The Harbour and the Old Wall"),
        paragraph(SENTENCE),
    ]));
}

#[test]
fn block_quote_is_narrower_on_both_sides_with_gap_around_it() {
    insta::assert_snapshot!(drawn_in_tall_window(vec![
        paragraph(SENTENCE),
        Block::BlockQuote(BlockQuote {
            blocks: vec![paragraph(SENTENCE), paragraph(SENTENCE)],
        }),
        paragraph(SENTENCE),
    ]));
}

#[test]
fn list_has_marker_for_each_item_and_gap_around_it() {
    insta::assert_snapshot!(drawn_in_tall_window(vec![
        paragraph(SENTENCE),
        list(
            ListKind::Bulleted,
            vec![vec![paragraph("Rope")], vec![paragraph(SENTENCE)]],
        ),
        list(
            ListKind::Numbered,
            vec![
                vec![
                    paragraph("Sails"),
                    list(
                        ListKind::Bulleted,
                        vec![vec![paragraph("Main")], vec![paragraph("Jib")]],
                    ),
                ],
                vec![paragraph("Oars")],
            ],
        ),
        paragraph(SENTENCE),
    ]));
}

#[test]
fn centred_and_end_aligned_lines_keep_position_in_column() {
    insta::assert_snapshot!(drawn_in_tall_window(vec![
        paragraph(SENTENCE),
        aligned("* * *", Alignment::Centred),
        aligned(
            "O Captain! my Captain! our fearful trip is done",
            Alignment::Centred
        ),
        aligned("The Author", Alignment::End),
        paragraph(SENTENCE),
    ]));
}

#[test]
fn line_starts_count_characters_inside_quotes_and_lists() {
    let pages = lay_out(
        &english(vec![
            Block::BlockQuote(BlockQuote {
                blocks: vec![paragraph("abc def")],
            }),
            list(ListKind::Bulleted, vec![vec![paragraph("ghi")]]),
            paragraph("jkl"),
        ]),
        COLUMN,
        &TALL_WINDOW,
        &FixedWidthMeasurer,
    );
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
        vec![Block::HorizontalRule],
        vec![Block::BlankLine, Block::PageBreak, Block::BlankLine],
        vec![missing_picture(None)],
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
    assert_eq!(page_holding(&pages, pages[1].start), 1);
    assert_eq!(
        page_holding(&pages, CharacterCount(pages[2].start.0 - 1)),
        1
    );
    assert_eq!(
        page_holding(&pages, CharacterCount(usize::MAX)),
        pages.len() - 1
    );
}

fn code(text: &str) -> Block {
    Block::CodeBlock(CodeBlock {
        text: text.to_string(),
    })
}

fn table(rows: &[&[&str]]) -> Block {
    Block::Table(Table {
        rows: rows
            .iter()
            .map(|cells| TableRow {
                cells: cells
                    .iter()
                    .map(|text| TableCell {
                        alignment: Alignment::Start,
                        spans: plain(text),
                    })
                    .collect(),
            })
            .collect(),
    })
}

fn picture(width: u32, height: u32) -> Block {
    Block::Picture(Picture {
        file: Some(PictureFile {
            href: PictureHref(format!("pictures/{width}x{height}.png")),
            size: PictureSize { width, height },
        }),
        description: Some("A lighthouse".to_string()),
    })
}

#[test]
fn picture_carries_description_for_window_that_cannot_show_it() {
    let pages = lay_out(
        &english(vec![picture(60, 50)]),
        COLUMN,
        &TALL_WINDOW,
        &FixedWidthMeasurer,
    );
    let picture = &pages[0].pictures[0];
    let description = picture.description_if_it_cannot_be_shown.as_ref().unwrap();
    let words: Vec<&str> = description
        .words
        .iter()
        .map(|word| word.text.as_str())
        .collect();
    assert_eq!(words, vec!["A", "lighthouse"]);
    assert_eq!(description.words[0].style.tone, Tone::Grey);
    assert_eq!(
        (description.top + description.height / 2.0).0,
        (picture.top + picture.height / 2.0).0
    );
}

fn missing_picture(description: Option<&str>) -> Block {
    Block::Picture(Picture {
        file: None,
        description: description.map(str::to_string),
    })
}

const HEBREW_SENTENCE: &str = "\u{5d4}\u{5e9}\u{5d7}\u{5e4}\u{5d9}\u{5dd} \u{5d4}\u{5dc}\u{5db}\u{5d5} \u{5dc}\u{5d0}\u{5d5}\u{5e8}\u{5da} \u{5d7}\u{5d5}\u{5de}\u{5ea} \u{5d4}\u{5e0}\u{5de}\u{5dc} Harbour Wall \u{5db}\u{5d0}\u{5d9}\u{5dc}\u{5d5} \u{5d4}\u{5d9}\u{5d0} \u{5e9}\u{5dc}\u{5d4}\u{5dd}.";

#[test]
fn code_block_keeps_line_breaks_and_wraps_long_line() {
    insta::assert_snapshot!(drawn_in_tall_window(vec![
        paragraph(SENTENCE),
        code("fn main() {\n    let keeper = Keeper::of(lighthouse);\n\n    keeper.light();\n}"),
        paragraph(SENTENCE),
    ]));
}

#[test]
fn code_is_in_code_font_slightly_smaller_than_text() {
    let pages = lay_out(
        &english(vec![code("let lamp = 1;")]),
        COLUMN,
        &TALL_WINDOW,
        &FixedWidthMeasurer,
    );
    let word = &pages[0].lines[0].words[0];
    assert_eq!(word.text, "let lamp = 1;");
    assert_eq!(word.style.typeface, Typeface::Code);
    assert_eq!(word.style.size, Pixels(9.0));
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
fn picture_shows_at_its_own_size_in_column_middle() {
    insta::assert_snapshot!(drawn_in_tall_window(vec![
        paragraph(SENTENCE),
        picture(60, 50),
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
fn page_with_only_picture_has_its_own_place() {
    let pages = lay_out(
        &english(vec![paragraph("abc"), picture(60, 150), paragraph("def")]),
        COLUMN,
        &DIMENSIONS,
        &FixedWidthMeasurer,
    );
    let starts: Vec<usize> = pages.iter().map(|page| page.start.0).collect();
    assert_eq!(starts, vec![0, 3, 4]);
}

#[test]
fn missing_picture_shows_description_as_grey_centred_line() {
    let pages = lay_out(
        &english(vec![
            paragraph(SENTENCE),
            missing_picture(Some("A lighthouse")),
            paragraph(SENTENCE),
        ]),
        COLUMN,
        &TALL_WINDOW,
        &FixedWidthMeasurer,
    );
    assert_eq!(pages[0].lines[3].words[0].style.tone, Tone::Grey);
    insta::assert_snapshot!(drawn(&pages));
}

#[test]
fn missing_picture_with_no_description_leaves_no_trace() {
    assert_eq!(
        drawn_in_tall_window(vec![
            paragraph(SENTENCE),
            missing_picture(None),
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
fn paragraph_from_right_to_left_starts_at_right_with_indent_there() {
    insta::assert_snapshot!(drawn_with_word_positions(vec![paragraph(HEBREW_SENTENCE)]));
}

#[test]
fn page_break_starts_new_page() {
    insta::assert_snapshot!(drawn_in_tall_window(vec![
        paragraph(SENTENCE),
        Block::PageBreak,
        heading("Part Two"),
        paragraph(SENTENCE),
    ]));
}

#[test]
fn consecutive_blank_lines_are_one_row() {
    insta::assert_snapshot!(drawn_in_tall_window(vec![
        paragraph("All men are mortal."),
        Block::BlankLine,
        Block::BlankLine,
        Block::BlankLine,
        paragraph("Socrates is a man."),
        paragraph("Socrates is mortal."),
    ]));
}

#[test]
fn blank_line_beside_heading_block_quote_or_list_adds_nothing() {
    let blocks_with = |blank_lines: usize| {
        let blank = || vec![Block::BlankLine; blank_lines];
        let mut blocks = vec![paragraph("Before the heading.")];
        blocks.extend(blank());
        blocks.push(heading("Gulls"));
        blocks.extend(blank());
        blocks.push(Block::BlockQuote(BlockQuote {
            blocks: vec![paragraph("Quoted.")],
        }));
        blocks.extend(blank());
        blocks.push(list(ListKind::Bulleted, vec![vec![paragraph("Rope")]]));
        blocks.extend(blank());
        blocks.push(paragraph("After the list."));
        blocks
    };
    let with_blank_lines = drawn_in_tall_window(blocks_with(1));
    assert_eq!(with_blank_lines, drawn_in_tall_window(blocks_with(0)));
    insta::assert_snapshot!(with_blank_lines);
}

#[test]
fn no_blank_line_shows_at_chapter_start() {
    insta::assert_snapshot!(drawn_in_tall_window(vec![
        Block::BlankLine,
        Block::BlockQuote(BlockQuote {
            blocks: vec![Block::BlankLine, paragraph("Quoted first.")],
        }),
        paragraph("Then the text."),
    ]));
}

#[test]
fn no_blank_line_shows_at_page_top() {
    let rows_on_page = Geometry::new(COLUMN, &DIMENSIONS).rows_on_page;
    let mut blocks: Vec<Block> = (0..rows_on_page)
        .map(|_| paragraph("A full row."))
        .collect();
    blocks.push(Block::BlankLine);
    blocks.push(paragraph("The top of the next page."));
    blocks.push(Block::BlankLine);
    blocks.push(paragraph("Under a blank line."));
    insta::assert_snapshot!(drawn(&lay_out(
        &english(blocks),
        COLUMN,
        &DIMENSIONS,
        &FixedWidthMeasurer
    )));
}

#[test]
fn blank_line_first_in_list_item_leaves_paragraph_beside_marker() {
    let first_word_left = |item_blocks: Vec<Block>| {
        lay_out(
            &english(vec![list(ListKind::Bulleted, vec![item_blocks])]),
            COLUMN,
            &TALL_WINDOW,
            &FixedWidthMeasurer,
        )[0]
        .lines[0]
            .words[1]
            .left
    };
    assert_eq!(
        first_word_left(vec![Block::BlankLine, paragraph("Rope")]),
        first_word_left(vec![paragraph("Rope")])
    );
}

#[test]
fn horizontal_rule_between_two_paragraphs_is_one_row_with_centred_line() {
    insta::assert_snapshot!(drawn_in_tall_window(vec![
        paragraph("The first scene ends."),
        Block::HorizontalRule,
        paragraph("The second scene begins."),
        Block::BlockQuote(BlockQuote {
            blocks: vec![
                paragraph("Quoted."),
                Block::HorizontalRule,
                paragraph("Quoted again."),
            ],
        }),
    ]));
}

#[test]
fn horizontal_rule_beside_heading_shows_nothing() {
    let blocks_with = |horizontal_rules: usize| {
        let rule = || vec![Block::HorizontalRule; horizontal_rules];
        let mut blocks = vec![paragraph("Before the heading.")];
        blocks.extend(rule());
        blocks.push(heading("Gulls"));
        blocks.extend(rule());
        blocks.push(paragraph("After the heading."));
        blocks
    };
    let with_horizontal_rules = drawn_in_tall_window(blocks_with(1));
    assert_eq!(with_horizontal_rules, drawn_in_tall_window(blocks_with(0)));
    assert!(!with_horizontal_rules.contains("horizontal rule"));
}

#[test]
fn horizontal_rule_with_blank_line_between_it_and_heading_shows_nothing() {
    let drawn = drawn_in_tall_window(vec![
        paragraph("Before the heading."),
        Block::HorizontalRule,
        Block::BlankLine,
        heading("Gulls"),
        Block::BlankLine,
        Block::HorizontalRule,
        paragraph("After the heading."),
    ]);
    assert_eq!(
        drawn,
        drawn_in_tall_window(vec![
            paragraph("Before the heading."),
            heading("Gulls"),
            paragraph("After the heading."),
        ])
    );
}

#[test]
fn horizontal_rule_at_chapter_start_or_end_or_beside_page_break_shows_nothing() {
    let pages = lay_out(
        &english(vec![
            Block::HorizontalRule,
            paragraph("The first page."),
            Block::HorizontalRule,
            Block::PageBreak,
            Block::HorizontalRule,
            paragraph("The second page."),
            Block::HorizontalRule,
        ]),
        COLUMN,
        &TALL_WINDOW,
        &FixedWidthMeasurer,
    );
    assert_eq!(
        drawn(&pages),
        drawn(&lay_out(
            &english(vec![
                paragraph("The first page."),
                Block::PageBreak,
                paragraph("The second page."),
            ]),
            COLUMN,
            &TALL_WINDOW,
            &FixedWidthMeasurer,
        ))
    );
    assert_eq!(pages.len(), 2);
}

#[test]
fn horizontal_rule_shows_as_last_row_on_page_and_as_first() {
    let rows_on_page = Geometry::new(COLUMN, &DIMENSIONS).rows_on_page;
    let full_rows = |count: usize| (0..count).map(|_| paragraph("A full row."));
    let mut blocks: Vec<Block> = full_rows(rows_on_page - 1).collect();
    blocks.push(Block::HorizontalRule);
    blocks.extend(full_rows(rows_on_page));
    blocks.push(Block::HorizontalRule);
    blocks.push(paragraph("Under the horizontal rule."));
    insta::assert_snapshot!(drawn(&lay_out(
        &english(blocks),
        COLUMN,
        &DIMENSIONS,
        &FixedWidthMeasurer
    )));
}

#[test]
fn horizontal_rule_takes_in_blank_lines_and_horizontal_rules_beside_it() {
    let alone = drawn_in_tall_window(vec![
        paragraph("The first scene ends."),
        Block::HorizontalRule,
        paragraph("The second scene begins."),
    ]);
    let beside_blank_lines = drawn_in_tall_window(vec![
        paragraph("The first scene ends."),
        Block::BlankLine,
        Block::HorizontalRule,
        Block::BlankLine,
        paragraph("The second scene begins."),
    ]);
    let two_horizontal_rules = drawn_in_tall_window(vec![
        paragraph("The first scene ends."),
        Block::HorizontalRule,
        Block::BlankLine,
        Block::HorizontalRule,
        paragraph("The second scene begins."),
    ]);
    assert_eq!(beside_blank_lines, alone);
    assert_eq!(two_horizontal_rules, alone);
    assert_eq!(alone.matches("horizontal rule").count(), 1);
}

#[test]
fn horizontal_rule_holds_no_characters() {
    let chapter = english(vec![
        paragraph("One."),
        Block::HorizontalRule,
        paragraph("Two."),
    ]);
    assert_eq!(chapter.length(), CharacterCount(8));
    let pages = lay_out(&chapter, COLUMN, &TALL_WINDOW, &FixedWidthMeasurer);
    assert_eq!(pages[0].lines[1].start, CharacterCount(4));
}

#[test]
fn page_breaks_leave_no_empty_page() {
    let with_breaks = english(vec![
        Block::PageBreak,
        paragraph(SENTENCE),
        Block::PageBreak,
        Block::PageBreak,
        list(
            ListKind::Bulleted,
            vec![vec![Block::PageBreak, paragraph("Rope")]],
        ),
        Block::PageBreak,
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
        lay_out(
            &english(vec![list(
                ListKind::Bulleted,
                vec![vec![paragraph("Rope")]]
            )]),
            COLUMN,
            &TALL_WINDOW,
            &FixedWidthMeasurer
        )[0]
        .lines[0]
            .words[1]
            .left
    );
}

#[test]
fn chapter_length_is_count_that_pages_are_laid_out_by() {
    let chapter = english(vec![
        heading("The Harbour"),
        paragraph(SENTENCE),
        Block::BlockQuote(BlockQuote {
            blocks: vec![paragraph(SENTENCE_WITH_LONG_WORDS)],
        }),
        list(
            ListKind::Numbered,
            vec![
                vec![paragraph("nets")],
                vec![paragraph("ropes"), code("tar")],
            ],
        ),
        code("let tide = high;\nlet boats = 3;"),
        table(&[&["boat", "berth"], &["Gannet", "four"]]),
        picture(40, 20),
        missing_picture(Some("a map of the harbour")),
        missing_picture(None),
        Block::BlankLine,
        Block::PageBreak,
        paragraph(SENTENCE),
    ]);
    let geometry = Geometry::new(COLUMN, &DIMENSIONS);
    let mut flow = Flow::new(&DIMENSIONS, &geometry, &FixedWidthMeasurer, None);
    flow.add_blocks(&chapter.blocks, geometry.column(), FirstParagraph::Indented);
    assert_eq!(chapter.length(), flow.characters);
    assert!(chapter.length() > CharacterCount(SENTENCE.len() * 2));
}

#[test]
fn only_first_line_in_block_starts_it() {
    let pages = lay_out(
        &english(vec![
            heading("Gulls"),
            paragraph(SENTENCE),
            code("let tide = high;\nlet boats = 3;"),
        ]),
        COLUMN,
        &TALL_WINDOW,
        &FixedWidthMeasurer,
    );
    let first_words: Vec<&str> = pages[0]
        .lines
        .iter()
        .filter(|line| line.starts_block)
        .map(|line| line.words[0].text.as_str())
        .collect();
    assert_eq!(first_words, ["Gulls", "The", "let tide = high;"]);
    assert!(pages[0].lines.len() > first_words.len());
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

fn page_with_two_lines() -> Page {
    Page {
        lines: vec![
            Line {
                top: Pixels(20.0),
                height: Pixels(20.0),
                text_top: Pixels(20.0),
                text_height: Pixels(20.0),
                start: CharacterCount(0),
                starts_block: true,
                words: vec![word(100.0, "The", 0), word(120.0, "gulls", 4)],
            },
            Line {
                top: Pixels(40.0),
                height: Pixels(20.0),
                text_top: Pixels(40.0),
                text_height: Pixels(20.0),
                start: CharacterCount(10),
                starts_block: false,
                words: vec![word(100.0, "walked", 10)],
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
    let below_text = page.word_nearest_to(Pixels(400.0), Pixels(300.0)).unwrap();
    assert_eq!(below_text.text, "walked");
    let above_text = page.word_nearest_to(Pixels(0.0), Pixels(0.0)).unwrap();
    assert_eq!(above_text.text, "The");
    assert_eq!(
        Page::default().word_nearest_to(Pixels(0.0), Pixels(0.0)),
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
fn character_at_point_is_counted_from_right_in_word_from_right_to_left() {
    let hebrew = word(100.0, HEBREW_WORD, 4);
    let at = |left: f32| hebrew.character_at(Pixels(left), &FixedWidthMeasurer);
    assert_eq!(at(119.0), Some(CharacterCount(4)));
    assert_eq!(at(109.0), Some(CharacterCount(6)));
    assert_eq!(at(900.0), Some(CharacterCount(4)));
    assert_eq!(at(0.0), Some(CharacterCount(7)));
}

#[test]
fn added_hyphen_is_no_chapter_character() {
    let mut first_half = word(100.0, "be-", 20);
    first_half.characters_in_chapter = Some(CharacterCount(20)..CharacterCount(22));
    let at_hyphen = first_half.character_at(Pixels(112.0), &FixedWidthMeasurer);
    assert_eq!(at_hyphen, Some(CharacterCount(21)));
}

fn sign(width: u32, height: u32) -> Inline {
    Inline::Picture(Picture {
        file: Some(PictureFile {
            href: PictureHref(format!("pictures/{width}x{height}.png")),
            size: PictureSize { width, height },
        }),
        description: None,
    })
}

fn paragraph_of(inlines: Vec<Inline>) -> Block {
    Block::Paragraph(Paragraph {
        alignment: Alignment::Start,
        inlines,
    })
}

fn text(text: &str) -> Inline {
    Inline::Text(plain(text).remove(0))
}

#[test]
fn justified_line_puts_no_space_between_picture_and_comma() {
    let pages = lay_out(
        &english(vec![paragraph_of(vec![
            text("The gulls saw "),
            sign(10, 10),
            text(", and they walked along the harbour wall as if they owned it."),
        ])]),
        COLUMN,
        &TALL_WINDOW,
        &FixedWidthMeasurer,
    );
    let picture = &pages[0].pictures[0];
    let line = &pages[0].lines[0];
    let comma = line.words.iter().find(|word| word.text == ",").unwrap();
    assert_eq!(comma.left, picture.left + picture.width);
    let last_word = line.words.last().unwrap();
    let justified_right = line.words[0].left + COLUMN.width - COLUMN.text_size * 1.2;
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
        &english(vec![paragraph_of(vec![text("A "), sign(10, 1000)])]),
        COLUMN,
        &DIMENSIONS,
        &FixedWidthMeasurer,
    );
    let page_height = Pixels(160.0);
    let line = &pages[0].lines[0];
    assert_eq!(line.height, page_height);
    assert_eq!(pages[0].pictures[0].height, Pixels(153.0));
}

#[test]
fn heading_with_picture_taller_than_its_line_takes_whole_rows() {
    let pages = lay_out(
        &english(vec![
            Block::Heading(Heading {
                level: HeadingLevel::One,
                alignment: Alignment::Start,
                inlines: vec![sign(10, 30), text(" Gulls")],
            }),
            paragraph(SENTENCE),
        ]),
        COLUMN,
        &TALL_WINDOW,
        &FixedWidthMeasurer,
    );
    let heading_line = &pages[0].lines[0];
    let picture = &pages[0].pictures[0];
    assert_eq!(heading_line.height, Pixels(60.0));
    assert!(heading_line.top < picture.top);
    assert!(picture.top + picture.height < heading_line.text_top + heading_line.text_height);
    let row_height = Pixels(20.0);
    assert_eq!(
        pages[0].lines[1].top,
        heading_line.top + heading_line.height + row_height
    );
}
