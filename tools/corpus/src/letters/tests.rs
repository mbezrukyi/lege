use content::{
    Block, Chapter, Description, Font, Inline, Inside, LanguageTag, LineHeight, ListItem, Marker,
    Picture, PictureStyle, Span,
};
use layout::pages::{self, Column, Page};
use layout::{FixedWidthMeasurer, LineHeights, LineSpacing, LongWords, Pixels};

use super::Letters;

const COLUMN: Column = Column {
    width: Pixels(270.0),
    text_size: Pixels(18.0),
};
const DIMENSIONS: pages::Dimensions = pages::Dimensions {
    window_width: Pixels(600.0),
    window_height: Pixels(400.0),
    line_spacing: LineSpacing::WhereBookSetsNone(1.45),
    picked_alignment: None,
    long_words: LongWords::Split,
    vertical_margin: LineHeights(2.0),
};

fn plain(text: &str) -> Inline {
    Inline::Text(Span {
        line_height: LineHeight::Normal,
        text: text.to_string(),
        font: Font::default(),
        link: None,
        decorated_run: None,
    })
}

fn lines(inlines: Vec<Inline>) -> Block {
    Block {
        inside: Inside::Lines(inlines),
        ..Block::default()
    }
}

fn paragraph(text: &str) -> Block {
    lines(vec![plain(text)])
}

fn picture_without_file(description: &str) -> Picture {
    Picture {
        file: None,
        description: Description::Words(description.to_string()),
        style: PictureStyle::default(),
        link: None,
        decorated_run: None,
    }
}

fn chapter_with_hyphenated_text_list_and_pictures_without_file() -> Chapter {
    Chapter {
        language: Some(LanguageTag("en".to_string())),
        blocks: vec![
            paragraph(
                "Extraordinary circumstances notwithstanding, the harbourmaster \
                 acknowledged the unmistakable responsibility of the lighthouse keepers.",
            ),
            Block {
                inside: Inside::Blocks(vec![Block {
                    inside: Inside::ListItem(ListItem {
                        outside_marker: Some(Marker::Text(Span {
                            line_height: LineHeight::Normal,
                            text: "1. ".to_string(),
                            font: Font::default(),
                            link: None,
                            decorated_run: None,
                        })),
                        blocks: vec![paragraph("The first of 2 tides.")],
                    }),
                    ..Block::default()
                }]),
                ..Block::default()
            },
            Block {
                inside: Inside::Picture(picture_without_file("A chart of the coast")),
                ..Block::default()
            },
            lines(vec![
                plain("The keeper drew "),
                Inline::Picture(Box::new(picture_without_file("a gull"))),
                plain(" on the wall."),
            ]),
        ],
        anchors: Vec::new(),
        links: Vec::new(),
        decorated_runs: Vec::new(),
        painted_pictures: Vec::new(),
        usual_code_typeface: None,
    }
}

fn pages_of(chapter: &Chapter) -> Vec<Page> {
    pages::lay_out(chapter, COLUMN, &DIMENSIONS, &FixedWidthMeasurer)
}

#[test]
fn pages_hold_content_letters() {
    let chapter = chapter_with_hyphenated_text_list_and_pictures_without_file();
    let pages = pages_of(&chapter);
    let is_any_word_hyphenated = pages
        .iter()
        .flat_map(|page| &page.lines)
        .filter_map(|line| line.words.last())
        .any(|word| word.text.ends_with('-'));
    assert!(is_any_word_hyphenated);
    assert_eq!(Letters::in_pages(&pages), Letters::in_content(&chapter));
}

#[test]
fn pages_with_lost_line_hold_other_letters_than_content() {
    let chapter = chapter_with_hyphenated_text_list_and_pictures_without_file();
    let mut pages = pages_of(&chapter);
    let lost_line = pages[0].lines.remove(0);
    assert!(!lost_line.words.is_empty());
    let page_letters = Letters::in_pages(&pages);
    let content_letters = Letters::in_content(&chapter);
    assert_ne!(page_letters, content_letters);
    assert!(
        page_letters
            .difference_from(&content_letters)
            .contains("E 0/1")
    );
}
