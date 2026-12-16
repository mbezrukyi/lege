use content::{
    Alignment, Block, BlockQuote, Chapter, CharacterCount, CodeBlock, Column, Heading,
    HeadingLevel, LanguageTag, List, ListItem, ListKind, Paragraph, Picture, PictureFile,
    PictureHref, PictureSize, Span, Table, TableCell, TableRow,
};

use super::{
    FirstParagraph, Flow, Geometry, Page, PageSettings, column_of_window, lay_out, lay_out_notice,
    length_of, page_holding,
};
use crate::{FixedWidthMeasurer, Pixels, Tone, Typeface};

const COLUMN: Column = Column {
    width: Pixels(150.0),
    text_size: Pixels(10.0),
};
const SETTINGS: PageSettings = PageSettings {
    window_width: Pixels(400.0),
    window_height: Pixels(200.0),
    line_spacing: 2.0,
    vertical_margin_in_lines: 1.0,
};
const CHARACTERS_OF_THE_COLUMN: usize = 30;
const TALL_WINDOW: PageSettings = PageSettings {
    window_height: Pixels(1000.0),
    ..SETTINGS
};
const SENTENCE: &str = "The gulls walked along the harbour wall as if they owned it.";
const SENTENCE_OF_LONG_WORDS: &str =
    "Nobody remembered when the extraordinarily patient harbourmaster had disappeared.";

fn plain(text: &str) -> Vec<Span> {
    vec![Span {
        text: text.to_string(),
        is_italic: false,
        is_bold: false,
        link: None,
    }]
}

fn heading(text: &str) -> Block {
    Block::Heading(Heading {
        level: HeadingLevel::One,
        alignment: Alignment::Start,
        spans: plain(text),
    })
}

fn aligned(text: &str, alignment: Alignment) -> Block {
    Block::Paragraph(Paragraph {
        alignment,
        spans: plain(text),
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

fn drawn_with_the_place_of_each_word(blocks: Vec<Block>) -> String {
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

fn drawn_in_a_tall_window(blocks: Vec<Block>) -> String {
    drawn(&lay_out(
        &english(blocks),
        COLUMN,
        &TALL_WINDOW,
        &FixedWidthMeasurer,
    ))
}

#[test]
fn a_chapter_becomes_pages_of_whole_lines_in_a_centred_column() {
    insta::assert_snapshot!(drawn(&lay_out(
        &chapter(),
        COLUMN,
        &SETTINGS,
        &FixedWidthMeasurer
    )));
}

#[test]
fn no_line_is_cut_by_the_vertical_margin() {
    let margin = COLUMN.text_size.0 * SETTINGS.line_spacing * SETTINGS.vertical_margin_in_lines;
    for page in lay_out(&chapter(), COLUMN, &SETTINGS, &FixedWidthMeasurer) {
        for line in &page.lines {
            assert!(line.top.0 >= margin, "a line starts at {}", line.top.0);
            let bottom = (line.top + line.height).0;
            assert!(
                bottom <= SETTINGS.window_height.0 - margin,
                "a line ends at {bottom}"
            );
        }
    }
}

#[test]
fn every_paragraph_is_justified_with_an_indent_and_no_gap_before_it() {
    insta::assert_snapshot!(drawn_in_a_tall_window(vec![
        paragraph(SENTENCE),
        paragraph(SENTENCE),
    ]));
}

#[test]
fn a_paragraph_is_hyphenated_in_the_language_of_the_chapter() {
    insta::assert_snapshot!(drawn_in_a_tall_window(vec![paragraph(
        SENTENCE_OF_LONG_WORDS
    )]));
}

#[test]
fn a_chapter_with_no_language_is_justified_without_hyphens() {
    let chapter = Chapter {
        anchors: Vec::new(),
        language: None,
        blocks: vec![paragraph(SENTENCE_OF_LONG_WORDS)],
    };
    insta::assert_snapshot!(drawn(&lay_out(
        &chapter,
        COLUMN,
        &TALL_WINDOW,
        &FixedWidthMeasurer
    )));
}

#[test]
fn a_heading_has_a_gap_around_it_and_is_not_justified() {
    insta::assert_snapshot!(drawn_in_a_tall_window(vec![
        paragraph(SENTENCE),
        heading("The Harbour and the Old Wall"),
        paragraph(SENTENCE),
    ]));
}

#[test]
fn a_block_quote_is_narrower_on_both_sides_with_a_gap_around_it() {
    insta::assert_snapshot!(drawn_in_a_tall_window(vec![
        paragraph(SENTENCE),
        Block::BlockQuote(BlockQuote {
            blocks: vec![paragraph(SENTENCE), paragraph(SENTENCE)],
        }),
        paragraph(SENTENCE),
    ]));
}

#[test]
fn a_list_has_a_marker_for_each_item_and_a_gap_around_it() {
    insta::assert_snapshot!(drawn_in_a_tall_window(vec![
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
fn centred_and_end_aligned_lines_keep_their_place_in_the_column() {
    insta::assert_snapshot!(drawn_in_a_tall_window(vec![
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
fn the_page_of_a_place_counts_the_characters_inside_quotes_and_lists() {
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
fn a_narrow_window_shrinks_the_column() {
    let settings = PageSettings {
        window_width: Pixels(120.0),
        ..SETTINGS
    };
    let column = column_of_window(
        settings.window_width,
        COLUMN.text_size,
        CHARACTERS_OF_THE_COLUMN,
        &FixedWidthMeasurer,
    );
    let pages = lay_out(&chapter(), column, &settings, &FixedWidthMeasurer);
    let rightmost = pages
        .iter()
        .flat_map(|page| &page.lines)
        .flat_map(|line| &line.words)
        .map(|word| (word.left + word.width).0)
        .fold(0.0, f32::max);
    assert!(rightmost <= 110.0, "a word ends at {rightmost}");
}

#[test]
fn a_chapter_with_nothing_to_show_has_no_pages() {
    let chapters_with_nothing_to_show = [
        Vec::new(),
        vec![Block::HorizontalRule],
        vec![Block::BlankLine, Block::PageBreak, Block::BlankLine],
        vec![missing_picture(None)],
    ];
    for blocks in chapters_with_nothing_to_show {
        let pages = lay_out(
            &english(blocks.clone()),
            COLUMN,
            &SETTINGS,
            &FixedWidthMeasurer,
        );
        assert_eq!(pages, Vec::<Page>::new(), "{blocks:?}");
    }
}

#[test]
fn the_page_of_a_place_is_the_last_one_that_starts_before_it() {
    let pages = lay_out(&chapter(), COLUMN, &SETTINGS, &FixedWidthMeasurer);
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
fn a_picture_carries_its_description_for_the_window_that_cannot_show_it() {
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
fn a_code_block_keeps_its_line_breaks_and_wraps_a_long_line() {
    insta::assert_snapshot!(drawn_in_a_tall_window(vec![
        paragraph(SENTENCE),
        code("fn main() {\n    let keeper = Keeper::of(lighthouse);\n\n    keeper.light();\n}"),
        paragraph(SENTENCE),
    ]));
}

#[test]
fn code_is_set_in_the_code_font_a_little_smaller_than_the_text() {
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
fn a_table_that_fits_keeps_its_columns_side_by_side() {
    insta::assert_snapshot!(drawn_with_the_place_of_each_word(vec![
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
fn a_wide_table_fits_the_column_and_wraps_the_text_of_its_cells() {
    insta::assert_snapshot!(drawn_with_the_place_of_each_word(vec![table(&[
        &["Ship", "What the keeper wrote about it"],
        &["Arrow", SENTENCE],
        &["Gull"],
    ])]));
}

#[test]
fn a_picture_shows_at_its_own_size_in_the_middle_of_the_column() {
    insta::assert_snapshot!(drawn_in_a_tall_window(vec![
        paragraph(SENTENCE),
        picture(60, 50),
        paragraph(SENTENCE),
    ]));
}

#[test]
fn a_picture_wider_than_the_column_is_shrunk_to_it() {
    insta::assert_snapshot!(drawn_in_a_tall_window(vec![picture(600, 300)]));
}

#[test]
fn a_picture_taller_than_the_page_is_shrunk_to_it() {
    insta::assert_snapshot!(drawn(&lay_out(
        &english(vec![picture(100, 640)]),
        COLUMN,
        &SETTINGS,
        &FixedWidthMeasurer
    )));
}

#[test]
fn a_picture_that_does_not_fit_in_the_rest_of_the_page_moves_to_the_next_one() {
    insta::assert_snapshot!(drawn(&lay_out(
        &english(vec![
            paragraph(SENTENCE),
            picture(60, 110),
            paragraph(SENTENCE)
        ]),
        COLUMN,
        &SETTINGS,
        &FixedWidthMeasurer
    )));
}

#[test]
fn a_page_of_only_a_picture_has_a_place_of_its_own() {
    let pages = lay_out(
        &english(vec![paragraph("abc"), picture(60, 150), paragraph("def")]),
        COLUMN,
        &SETTINGS,
        &FixedWidthMeasurer,
    );
    let starts: Vec<usize> = pages.iter().map(|page| page.start.0).collect();
    assert_eq!(starts, vec![0, 3, 4]);
}

#[test]
fn a_missing_picture_shows_its_description_as_a_grey_centred_line() {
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
fn a_missing_picture_with_no_description_leaves_no_trace() {
    assert_eq!(
        drawn_in_a_tall_window(vec![
            paragraph(SENTENCE),
            missing_picture(None),
            paragraph(SENTENCE)
        ]),
        drawn_in_a_tall_window(vec![paragraph(SENTENCE), paragraph(SENTENCE)])
    );
}

#[test]
fn a_notice_is_one_page_with_one_grey_line_in_its_middle() {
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
fn a_paragraph_from_right_to_left_starts_at_the_right_with_its_indent_there() {
    insta::assert_snapshot!(drawn_with_the_place_of_each_word(vec![paragraph(
        HEBREW_SENTENCE
    )]));
}

#[test]
fn a_page_break_starts_a_new_page() {
    insta::assert_snapshot!(drawn_in_a_tall_window(vec![
        paragraph(SENTENCE),
        Block::PageBreak,
        heading("Part Two"),
        paragraph(SENTENCE),
    ]));
}

#[test]
fn several_blank_lines_in_a_row_are_one_row() {
    insta::assert_snapshot!(drawn_in_a_tall_window(vec![
        paragraph("All men are mortal."),
        Block::BlankLine,
        Block::BlankLine,
        Block::BlankLine,
        paragraph("Socrates is a man."),
        paragraph("Socrates is mortal."),
    ]));
}

#[test]
fn a_blank_line_beside_a_heading_a_block_quote_or_a_list_adds_nothing() {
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
    let with_blank_lines = drawn_in_a_tall_window(blocks_with(1));
    assert_eq!(with_blank_lines, drawn_in_a_tall_window(blocks_with(0)));
    insta::assert_snapshot!(with_blank_lines);
}

#[test]
fn no_blank_line_shows_at_the_start_of_a_chapter() {
    insta::assert_snapshot!(drawn_in_a_tall_window(vec![
        Block::BlankLine,
        Block::BlockQuote(BlockQuote {
            blocks: vec![Block::BlankLine, paragraph("Quoted first.")],
        }),
        paragraph("Then the text."),
    ]));
}

#[test]
fn no_blank_line_shows_at_the_top_of_a_page() {
    let rows_on_a_page = Geometry::new(COLUMN, &SETTINGS).rows_on_a_page;
    let mut blocks: Vec<Block> = (0..rows_on_a_page)
        .map(|_| paragraph("A full row."))
        .collect();
    blocks.push(Block::BlankLine);
    blocks.push(paragraph("The top of the next page."));
    blocks.push(Block::BlankLine);
    blocks.push(paragraph("Under a blank line."));
    insta::assert_snapshot!(drawn(&lay_out(
        &english(blocks),
        COLUMN,
        &SETTINGS,
        &FixedWidthMeasurer
    )));
}

#[test]
fn a_blank_line_first_in_a_list_item_leaves_the_paragraph_beside_the_marker() {
    let left_of_first_word = |blocks_of_item: Vec<Block>| {
        lay_out(
            &english(vec![list(ListKind::Bulleted, vec![blocks_of_item])]),
            COLUMN,
            &TALL_WINDOW,
            &FixedWidthMeasurer,
        )[0]
        .lines[0]
            .words[1]
            .left
    };
    assert_eq!(
        left_of_first_word(vec![Block::BlankLine, paragraph("Rope")]),
        left_of_first_word(vec![paragraph("Rope")])
    );
}

#[test]
fn a_horizontal_rule_between_two_paragraphs_is_one_row_with_a_centred_line() {
    insta::assert_snapshot!(drawn_in_a_tall_window(vec![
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
fn a_horizontal_rule_beside_a_heading_shows_nothing() {
    let blocks_with = |horizontal_rules: usize| {
        let rule = || vec![Block::HorizontalRule; horizontal_rules];
        let mut blocks = vec![paragraph("Before the heading.")];
        blocks.extend(rule());
        blocks.push(heading("Gulls"));
        blocks.extend(rule());
        blocks.push(paragraph("After the heading."));
        blocks
    };
    let with_horizontal_rules = drawn_in_a_tall_window(blocks_with(1));
    assert_eq!(
        with_horizontal_rules,
        drawn_in_a_tall_window(blocks_with(0))
    );
    assert!(!with_horizontal_rules.contains("horizontal rule"));
}

#[test]
fn a_horizontal_rule_with_a_blank_line_between_it_and_a_heading_shows_nothing() {
    let drawn = drawn_in_a_tall_window(vec![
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
        drawn_in_a_tall_window(vec![
            paragraph("Before the heading."),
            heading("Gulls"),
            paragraph("After the heading."),
        ])
    );
}

#[test]
fn a_horizontal_rule_at_the_start_or_the_end_of_a_chapter_or_beside_a_page_break_shows_nothing() {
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
fn a_horizontal_rule_shows_as_the_last_row_of_a_page_and_as_the_first() {
    let rows_on_a_page = Geometry::new(COLUMN, &SETTINGS).rows_on_a_page;
    let full_rows = |count: usize| (0..count).map(|_| paragraph("A full row."));
    let mut blocks: Vec<Block> = full_rows(rows_on_a_page - 1).collect();
    blocks.push(Block::HorizontalRule);
    blocks.extend(full_rows(rows_on_a_page));
    blocks.push(Block::HorizontalRule);
    blocks.push(paragraph("Under the horizontal rule."));
    insta::assert_snapshot!(drawn(&lay_out(
        &english(blocks),
        COLUMN,
        &SETTINGS,
        &FixedWidthMeasurer
    )));
}

#[test]
fn a_horizontal_rule_takes_in_the_blank_lines_and_the_horizontal_rules_beside_it() {
    let alone = drawn_in_a_tall_window(vec![
        paragraph("The first scene ends."),
        Block::HorizontalRule,
        paragraph("The second scene begins."),
    ]);
    let beside_blank_lines = drawn_in_a_tall_window(vec![
        paragraph("The first scene ends."),
        Block::BlankLine,
        Block::HorizontalRule,
        Block::BlankLine,
        paragraph("The second scene begins."),
    ]);
    let two_in_a_row = drawn_in_a_tall_window(vec![
        paragraph("The first scene ends."),
        Block::HorizontalRule,
        Block::BlankLine,
        Block::HorizontalRule,
        paragraph("The second scene begins."),
    ]);
    assert_eq!(beside_blank_lines, alone);
    assert_eq!(two_in_a_row, alone);
    assert_eq!(alone.matches("horizontal rule").count(), 1);
}

#[test]
fn a_horizontal_rule_holds_no_characters() {
    let chapter = english(vec![
        paragraph("One."),
        Block::HorizontalRule,
        paragraph("Two."),
    ]);
    assert_eq!(length_of(&chapter), CharacterCount(8));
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
fn the_length_of_a_chapter_is_the_count_that_the_pages_are_laid_out_by() {
    let chapter = english(vec![
        heading("The Harbour"),
        paragraph(SENTENCE),
        Block::BlockQuote(BlockQuote {
            blocks: vec![paragraph(SENTENCE_OF_LONG_WORDS)],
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
    let geometry = Geometry::new(COLUMN, &SETTINGS);
    let mut flow = Flow::new(&SETTINGS, &geometry, &FixedWidthMeasurer, None);
    flow.add_blocks(&chapter.blocks, geometry.column(), FirstParagraph::Indented);
    assert_eq!(length_of(&chapter), flow.characters);
    assert!(length_of(&chapter) > CharacterCount(SENTENCE.len() * 2));
}

#[test]
fn a_chapter_with_nothing_to_read_has_no_length() {
    let chapter = english(vec![
        missing_picture(None),
        Block::BlankLine,
        Block::PageBreak,
    ]);
    assert_eq!(length_of(&chapter), CharacterCount(0));
}

#[test]
fn only_the_first_line_of_a_block_starts_it() {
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
    let first_words_of_the_blocks: Vec<&str> = pages[0]
        .lines
        .iter()
        .filter(|line| line.starts_a_block)
        .map(|line| line.words[0].text.as_str())
        .collect();
    assert_eq!(
        first_words_of_the_blocks,
        ["Gulls", "The", "let tide = high;"]
    );
    assert!(pages[0].lines.len() > first_words_of_the_blocks.len());
}
