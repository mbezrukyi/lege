use content::{Alignment, Block, Chapter, CharacterCount, Inline, LanguageTag, Paragraph, Span};

use super::highlights_of;
use crate::pages::{self, Column, Page};
use crate::{FixedWidthMeasurer, LineHeights, Pixels};

const COLUMN: Column = Column {
    width: Pixels(150.0),
    text_size: Pixels(10.0),
};
const DIMENSIONS: pages::Dimensions = pages::Dimensions {
    window_width: Pixels(400.0),
    window_height: Pixels(1000.0),
    line_spacing: 2.0,
    vertical_margin: LineHeights(1.0),
};
const HEBREW_WORD: &str = "\u{5e9}\u{5dc}\u{5d5}\u{5dd}";
const SENTENCE_WITH_LONG_WORDS: &str =
    "Nobody remembered when the extraordinarily patient harbourmaster had disappeared.";

fn page_of(text: &str) -> Page {
    let chapter = Chapter {
        anchors: Vec::new(),
        language: Some(LanguageTag("en".to_string())),
        blocks: vec![Block::Paragraph(Paragraph {
            alignment: Alignment::Start,
            inlines: vec![Inline::Text(Span {
                text: text.to_string(),
                is_italic: false,
                is_bold: false,
                link: None,
            })],
        })],
    };
    pages::lay_out(&chapter, COLUMN, &DIMENSIONS, &FixedWidthMeasurer).remove(0)
}

fn highlights_over(page: &Page, page_text: &str, highlighted: &str) -> Vec<String> {
    let start = page_text[..page_text.find(highlighted).unwrap()]
        .chars()
        .count();
    let characters = CharacterCount(start)..CharacterCount(start + highlighted.chars().count());
    highlights_of(page, &characters, &FixedWidthMeasurer)
        .iter()
        .map(|highlight| {
            format!(
                "top {} from {} to {}",
                highlight.top.0,
                highlight.left.0.round(),
                (highlight.left + highlight.width).0.round()
            )
        })
        .collect()
}

#[test]
fn word_is_highlighted_from_first_character_to_last() {
    let page = page_of(SENTENCE_WITH_LONG_WORDS);
    assert_eq!(
        highlights_over(&page, SENTENCE_WITH_LONG_WORDS, "remembered"),
        ["top 20 from 175 to 225"]
    );
}

#[test]
fn word_part_is_highlighted_only_as_wide_as_that_part() {
    let page = page_of(SENTENCE_WITH_LONG_WORDS);
    assert_eq!(
        highlights_over(&page, SENTENCE_WITH_LONG_WORDS, "member"),
        ["top 20 from 185 to 215"]
    );
}

#[test]
fn word_part_from_right_to_left_is_highlighted_from_right_edge_of_word() {
    let text = format!("{HEBREW_WORD} {HEBREW_WORD}");
    let page = page_of(&text);
    let first_word = page.lines[0]
        .words
        .iter()
        .find(|word| word.characters_in_chapter == Some(CharacterCount(0)..CharacterCount(4)))
        .unwrap();
    let right = (first_word.left + first_word.width).0;
    let first_two_letters: String = HEBREW_WORD.chars().take(2).collect();
    let last_two_letters: String = HEBREW_WORD.chars().skip(2).collect();
    assert_eq!(
        highlights_over(&page, &text, &first_two_letters),
        [format!("top 20 from {} to {right}", right - 10.0)]
    );
    assert_eq!(
        highlights_over(&page, &text, &format!("{last_two_letters} ")),
        [format!(
            "top 20 from {} to {}",
            first_word.left.0,
            right - 10.0
        )]
    );
}

#[test]
fn word_across_added_hyphen_is_highlighted_on_both_lines() {
    let page = page_of(SENTENCE_WITH_LONG_WORDS);
    assert_eq!(
        highlights_over(&page, SENTENCE_WITH_LONG_WORDS, "harbourmaster"),
        ["top 40 from 255 to 275", "top 60 from 125 to 175"]
    );
}

#[test]
fn words_across_line_break_are_highlighted_with_gap_between_them() {
    let page = page_of(SENTENCE_WITH_LONG_WORDS);
    assert_eq!(
        highlights_over(&page, SENTENCE_WITH_LONG_WORDS, "when the extraordinarily"),
        ["top 20 from 232 to 275", "top 40 from 125 to 200"]
    );
}

#[test]
fn block_text_starts_where_layout_counts_it() {
    let chapter = Chapter {
        anchors: Vec::new(),
        language: None,
        blocks: vec![
            Block::Paragraph(Paragraph {
                alignment: Alignment::Start,
                inlines: vec![
                    Inline::Text(Span {
                        text: "one ".to_string(),
                        is_italic: false,
                        is_bold: false,
                        link: None,
                    }),
                    Inline::Text(Span {
                        text: "two".to_string(),
                        is_italic: true,
                        is_bold: false,
                        link: None,
                    }),
                ],
            }),
            Block::Paragraph(Paragraph {
                alignment: Alignment::Start,
                inlines: vec![Inline::Text(Span {
                    text: "three".to_string(),
                    is_italic: false,
                    is_bold: false,
                    link: None,
                })],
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
    let pages = pages::lay_out(&chapter, COLUMN, &DIMENSIONS, &FixedWidthMeasurer);
    let starts: Vec<usize> = pages[0].lines.iter().map(|line| line.start.0).collect();
    assert_eq!(starts, [0, 7]);
}

#[test]
fn highlight_in_heading_is_as_tall_as_line_in_heading_text_size() {
    let chapter = Chapter {
        anchors: Vec::new(),
        language: None,
        blocks: vec![
            Block::Heading(content::Heading {
                level: content::HeadingLevel::One,
                alignment: Alignment::Start,
                inlines: vec![Inline::Text(Span {
                    text: "Gulls".to_string(),
                    is_italic: false,
                    is_bold: false,
                    link: None,
                })],
            }),
            Block::Paragraph(Paragraph {
                alignment: Alignment::Start,
                inlines: vec![Inline::Text(Span {
                    text: "walked".to_string(),
                    is_italic: false,
                    is_bold: false,
                    link: None,
                })],
            }),
        ],
    };
    let page = pages::lay_out(&chapter, COLUMN, &DIMENSIONS, &FixedWidthMeasurer).remove(0);
    let highlight_of = |characters: std::ops::Range<usize>| {
        let characters = CharacterCount(characters.start)..CharacterCount(characters.end);
        highlights_of(&page, &characters, &FixedWidthMeasurer)[0]
    };
    let in_heading = highlight_of(0..5);
    let heading_line = &page.lines[0];
    assert_eq!(heading_line.height, Pixels(40.0));
    assert_eq!(in_heading.height, Pixels(32.0));
    assert_eq!(in_heading.top, heading_line.top + Pixels(4.0));
    let in_paragraph = highlight_of(5..11);
    assert_eq!(in_paragraph.height, page.lines[1].height);
    assert_eq!(in_paragraph.top, page.lines[1].top);
}
