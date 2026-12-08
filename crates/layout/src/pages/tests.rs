use content::{
    Alignment, Block, BlockQuote, Chapter, CharacterCount, Heading, HeadingLevel, LanguageTag,
    List, ListItem, ListKind, Paragraph, Span,
};

use super::{Page, PageSettings, lay_out, page_holding};
use crate::{FixedWidthMeasurer, Pixels};

const SETTINGS: PageSettings = PageSettings {
    window_width: Pixels(400.0),
    window_height: Pixels(200.0),
    text_size: Pixels(10.0),
    line_spacing: 2.0,
    column_width_in_characters: 30,
    vertical_margin_in_lines: 1.0,
};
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
    }
    text
}

fn drawn_in_a_tall_window(blocks: Vec<Block>) -> String {
    drawn(&lay_out(
        &english(blocks),
        &TALL_WINDOW,
        &FixedWidthMeasurer,
    ))
}

#[test]
fn a_chapter_becomes_pages_of_whole_lines_in_a_centred_column() {
    insta::assert_snapshot!(drawn(&lay_out(&chapter(), &SETTINGS, &FixedWidthMeasurer)));
}

#[test]
fn no_line_is_cut_by_the_vertical_margin() {
    let margin = SETTINGS.text_size.0 * SETTINGS.line_spacing * SETTINGS.vertical_margin_in_lines;
    for page in lay_out(&chapter(), &SETTINGS, &FixedWidthMeasurer) {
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
        language: None,
        blocks: vec![paragraph(SENTENCE_OF_LONG_WORDS)],
    };
    insta::assert_snapshot!(drawn(&lay_out(&chapter, &TALL_WINDOW, &FixedWidthMeasurer)));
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
    let pages = lay_out(&chapter(), &settings, &FixedWidthMeasurer);
    let rightmost = pages
        .iter()
        .flat_map(|page| &page.lines)
        .flat_map(|line| &line.words)
        .map(|word| (word.left + word.width).0)
        .fold(0.0, f32::max);
    assert!(rightmost <= 110.0, "a word ends at {rightmost}");
}

#[test]
fn an_empty_chapter_is_one_empty_page() {
    let pages = lay_out(&Chapter::default(), &SETTINGS, &FixedWidthMeasurer);
    assert_eq!(pages, vec![Page::default()]);
}

#[test]
fn the_page_of_a_place_is_the_last_one_that_starts_before_it() {
    let pages = lay_out(&chapter(), &SETTINGS, &FixedWidthMeasurer);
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
