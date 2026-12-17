use content::{
    Alignment, Block, Chapter, LanguageTag, List, ListItem, ListKind, Paragraph, Picture, Span,
};
use layout::pages::{self, Column, Page};
use layout::{FixedWidthMeasurer, LineHeights, Pixels};

use super::Letters;

const COLUMN: Column = Column {
    width: Pixels(270.0),
    text_size: Pixels(18.0),
};
const DIMENSIONS: pages::Dimensions = pages::Dimensions {
    window_width: Pixels(600.0),
    window_height: Pixels(400.0),
    line_spacing: 1.45,
    vertical_margin: LineHeights(2.0),
};

fn paragraph(text: &str) -> Block {
    Block::Paragraph(Paragraph {
        alignment: Alignment::Start,
        spans: vec![Span {
            text: text.to_string(),
            is_italic: false,
            is_bold: false,
            link: None,
        }],
    })
}

fn chapter_of_hyphenated_text_a_list_and_a_picture_that_cannot_be_shown() -> Chapter {
    Chapter {
        language: Some(LanguageTag("en".to_string())),
        blocks: vec![
            paragraph(
                "Extraordinary circumstances notwithstanding, the harbourmaster \
                 acknowledged the unmistakable responsibility of the lighthouse keepers.",
            ),
            Block::List(List {
                kind: ListKind::Numbered,
                items: vec![ListItem {
                    blocks: vec![paragraph("The first of 2 tides.")],
                }],
            }),
            Block::Picture(Picture {
                file: None,
                description: Some("A chart of the coast".to_string()),
            }),
        ],
        anchors: Vec::new(),
    }
}

fn pages_of(chapter: &Chapter) -> Vec<Page> {
    pages::lay_out(chapter, COLUMN, &DIMENSIONS, &FixedWidthMeasurer)
}

#[test]
fn the_pages_of_a_chapter_hold_the_letters_of_its_content() {
    let chapter = chapter_of_hyphenated_text_a_list_and_a_picture_that_cannot_be_shown();
    let pages = pages_of(&chapter);
    let is_a_word_hyphenated = pages
        .iter()
        .flat_map(|page| &page.lines)
        .filter_map(|line| line.words.last())
        .any(|word| word.text.ends_with('-'));
    assert!(is_a_word_hyphenated);
    assert_eq!(Letters::of_pages(&pages), Letters::of_content(&chapter));
}

#[test]
fn pages_that_lost_a_line_hold_other_letters_than_the_content() {
    let chapter = chapter_of_hyphenated_text_a_list_and_a_picture_that_cannot_be_shown();
    let mut pages = pages_of(&chapter);
    let lost_line = pages[0].lines.remove(0);
    assert!(!lost_line.words.is_empty());
    let letters_of_the_pages = Letters::of_pages(&pages);
    let letters_of_the_content = Letters::of_content(&chapter);
    assert_ne!(letters_of_the_pages, letters_of_the_content);
    assert!(
        letters_of_the_pages
            .difference_from(&letters_of_the_content)
            .contains("E 0/1")
    );
}
