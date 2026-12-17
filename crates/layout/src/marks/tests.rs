use content::{Alignment, Block, Chapter, CharacterCount, LanguageTag, Paragraph, Span};

use super::marks_of;
use crate::{Column, FixedWidthMeasurer, LineHeights, Page, PageSettings, Pixels, lay_out};

const COLUMN: Column = Column {
    width: Pixels(150.0),
    text_size: Pixels(10.0),
};
const SETTINGS: PageSettings = PageSettings {
    window_width: Pixels(400.0),
    window_height: Pixels(1000.0),
    line_spacing: 2.0,
    vertical_margin: LineHeights(1.0),
};
const SENTENCE_OF_LONG_WORDS: &str =
    "Nobody remembered when the extraordinarily patient harbourmaster had disappeared.";

fn page_of(text: &str) -> Page {
    let chapter = Chapter {
        anchors: Vec::new(),
        language: Some(LanguageTag("en".to_string())),
        blocks: vec![Block::Paragraph(Paragraph {
            alignment: Alignment::Start,
            spans: vec![Span {
                text: text.to_string(),
                is_italic: false,
                is_bold: false,
                link: None,
            }],
        })],
    };
    lay_out(&chapter, COLUMN, &SETTINGS, &FixedWidthMeasurer).remove(0)
}

fn marks_of_the_text(page: &Page, text_of_page: &str, marked: &str) -> Vec<String> {
    let start = text_of_page[..text_of_page.find(marked).unwrap()]
        .chars()
        .count();
    let characters = CharacterCount(start)..CharacterCount(start + marked.chars().count());
    marks_of(page, &characters, &FixedWidthMeasurer)
        .iter()
        .map(|mark| {
            format!(
                "top {} from {} to {}",
                mark.top.0,
                mark.left.0.round(),
                (mark.left + mark.width).0.round()
            )
        })
        .collect()
}

#[test]
fn a_word_is_marked_from_its_first_character_to_its_last() {
    let page = page_of(SENTENCE_OF_LONG_WORDS);
    assert_eq!(
        marks_of_the_text(&page, SENTENCE_OF_LONG_WORDS, "remembered"),
        ["top 20 from 175 to 225"]
    );
}

#[test]
fn a_part_of_a_word_is_marked_only_as_wide_as_that_part() {
    let page = page_of(SENTENCE_OF_LONG_WORDS);
    assert_eq!(
        marks_of_the_text(&page, SENTENCE_OF_LONG_WORDS, "member"),
        ["top 20 from 185 to 215"]
    );
}

#[test]
fn a_word_across_a_hyphen_that_the_layout_added_is_marked_on_both_lines() {
    let page = page_of(SENTENCE_OF_LONG_WORDS);
    assert_eq!(
        marks_of_the_text(&page, SENTENCE_OF_LONG_WORDS, "harbourmaster"),
        ["top 40 from 255 to 275", "top 60 from 125 to 175"]
    );
}

#[test]
fn words_across_a_line_break_are_marked_with_the_gap_between_them() {
    let page = page_of(SENTENCE_OF_LONG_WORDS);
    assert_eq!(
        marks_of_the_text(&page, SENTENCE_OF_LONG_WORDS, "when the extraordinarily"),
        ["top 20 from 232 to 275", "top 40 from 125 to 200"]
    );
}

#[test]
fn the_text_of_a_chapter_starts_where_the_layout_counts_it() {
    let chapter = Chapter {
        anchors: Vec::new(),
        language: None,
        blocks: vec![
            Block::Paragraph(Paragraph {
                alignment: Alignment::Start,
                spans: vec![
                    Span {
                        text: "one ".to_string(),
                        is_italic: false,
                        is_bold: false,
                        link: None,
                    },
                    Span {
                        text: "two".to_string(),
                        is_italic: true,
                        is_bold: false,
                        link: None,
                    },
                ],
            }),
            Block::Paragraph(Paragraph {
                alignment: Alignment::Start,
                spans: vec![Span {
                    text: "three".to_string(),
                    is_italic: false,
                    is_bold: false,
                    link: None,
                }],
            }),
        ],
    };
    let texts: Vec<(usize, String)> = chapter
        .block_texts()
        .into_iter()
        .map(|text| (text.start.0, text.text))
        .collect();
    assert_eq!(
        texts,
        [(0, "one two".to_string()), (7, "three".to_string())]
    );
    let pages = lay_out(&chapter, COLUMN, &SETTINGS, &FixedWidthMeasurer);
    let starts: Vec<usize> = pages[0].lines.iter().map(|line| line.start.0).collect();
    assert_eq!(starts, [0, 7]);
}

#[test]
fn a_mark_in_a_heading_is_as_tall_as_a_line_of_its_own_text_would_be() {
    let chapter = Chapter {
        anchors: Vec::new(),
        language: None,
        blocks: vec![
            Block::Heading(content::Heading {
                level: content::HeadingLevel::One,
                alignment: Alignment::Start,
                spans: vec![Span {
                    text: "Gulls".to_string(),
                    is_italic: false,
                    is_bold: false,
                    link: None,
                }],
            }),
            Block::Paragraph(Paragraph {
                alignment: Alignment::Start,
                spans: vec![Span {
                    text: "walked".to_string(),
                    is_italic: false,
                    is_bold: false,
                    link: None,
                }],
            }),
        ],
    };
    let page = lay_out(&chapter, COLUMN, &SETTINGS, &FixedWidthMeasurer).remove(0);
    let mark_of = |characters: std::ops::Range<usize>| {
        let characters = CharacterCount(characters.start)..CharacterCount(characters.end);
        marks_of(&page, &characters, &FixedWidthMeasurer)[0]
    };
    let in_the_heading = mark_of(0..5);
    let line_of_the_heading = &page.lines[0];
    assert_eq!(line_of_the_heading.height, Pixels(40.0));
    assert_eq!(in_the_heading.height, Pixels(32.0));
    assert_eq!(in_the_heading.top, line_of_the_heading.top + Pixels(4.0));
    let in_the_paragraph = mark_of(5..11);
    assert_eq!(in_the_paragraph.height, page.lines[1].height);
    assert_eq!(in_the_paragraph.top, page.lines[1].top);
}
