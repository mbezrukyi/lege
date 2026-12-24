use content::{
    Block, BlockStyle, BorderModel, Chapter, CharacterCount, Description, Font, Inline, Inside,
    LanguageTag, LineHeight, Picture, PictureFile, PictureHref, PictureSize, PictureStyle,
    RowGroup, Size, Span, Table, TableCell, TableRow,
};

use super::{Height, Highlight, highlights_of};
use crate::pages::{self, Column, Page};
use crate::{FixedWidthMeasurer, LineHeights, LineSpacing, LongWords, Pixels, TextSizes};

const COLUMN: Column = Column {
    width: Pixels(150.0),
    text_size: Pixels(10.0),
};
const DIMENSIONS: pages::Dimensions = pages::Dimensions {
    window_width: Pixels(400.0),
    window_height: Pixels(1000.0),
    line_spacing: LineSpacing::WhereBookSetsNone(2.0),
    picked_alignment: None,
    long_words: LongWords::Split,
    vertical_margin: LineHeights(1.0),
};
const HEBREW_WORD: &str = "\u{5e9}\u{5dc}\u{5d5}\u{5dd}";
const SENTENCE_WITH_LONG_WORDS: &str =
    "Nobody remembered when the extraordinarily patient harbourmaster had disappeared.";

fn page_of(text: &str) -> Page {
    let chapter = Chapter {
        anchors: Vec::new(),
        links: Vec::new(),
        language: Some(LanguageTag("en".to_string())),
        blocks: vec![Block {
            inside: Inside::Lines(vec![Inline::Text(Span {
                line_height: LineHeight::Normal,
                text: text.to_string(),
                font: Font::default(),
                link: None,
                decorated_run: None,
            })]),
            ..Block::default()
        }],
        decorated_runs: Vec::new(),
        painted_pictures: Vec::new(),
        usual_code_typeface: None,
    };
    pages::lay_out(&chapter, COLUMN, &DIMENSIONS, &FixedWidthMeasurer).remove(0)
}

fn highlights_over(page: &Page, page_text: &str, highlighted: &str) -> Vec<String> {
    let start = page_text[..page_text.find(highlighted).unwrap()]
        .chars()
        .count();
    let characters = CharacterCount(start)..CharacterCount(start + highlighted.chars().count());
    highlights_of(page, &characters, Height::Letters, &FixedWidthMeasurer)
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
        ["top 20 from 160 to 210"]
    );
}

#[test]
fn word_part_is_highlighted_only_as_wide_as_that_part() {
    let page = page_of(SENTENCE_WITH_LONG_WORDS);
    assert_eq!(
        highlights_over(&page, SENTENCE_WITH_LONG_WORDS, "member"),
        ["top 20 from 170 to 200"]
    );
}

#[test]
fn right_to_left_word_part_is_highlighted_from_word_right_edge() {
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
fn line_in_both_directions_is_highlighted_piece_by_piece() {
    let text = "The words \u{5d0}\u{5d1}\u{5d2} \u{5d3}\u{5d4} lie";
    let page = page_of(text);
    let edges_over = |highlighted: &str, height: Height| -> Vec<(f32, f32)> {
        let start = text[..text.find(highlighted).unwrap()].chars().count();
        character_highlights(&page, start..start + highlighted.chars().count(), height)
            .iter()
            .map(|highlight| (highlight.left.0, (highlight.left + highlight.width).0))
            .collect()
    };
    for height in [Height::Letters, Height::Line] {
        assert_eq!(
            edges_over("words \u{5d0}\u{5d1}\u{5d2}", height),
            [(145.0, 170.0), (190.0, 205.0)]
        );
        assert_eq!(
            edges_over("words \u{5d0}", height),
            [(145.0, 170.0), (200.0, 205.0)]
        );
        assert_eq!(edges_over("\u{5d2} \u{5d3}", height), [(180.0, 195.0)]);
        assert_eq!(
            edges_over("words \u{5d0}\u{5d1}\u{5d2} \u{5d3}\u{5d4} lie", height),
            [(145.0, 225.0)]
        );
    }
}

#[test]
fn word_across_added_hyphen_is_highlighted_on_both_lines() {
    let page = page_of(SENTENCE_WITH_LONG_WORDS);
    assert_eq!(
        highlights_over(&page, SENTENCE_WITH_LONG_WORDS, "harbourmaster"),
        ["top 40 from 235 to 275", "top 60 from 125 to 155"]
    );
}

#[test]
fn words_across_line_break_are_highlighted_with_gap_between_them() {
    let page = page_of(SENTENCE_WITH_LONG_WORDS);
    assert_eq!(
        highlights_over(&page, SENTENCE_WITH_LONG_WORDS, "when the extraordinarily"),
        ["top 20 from 215 to 275", "top 40 from 125 to 190"]
    );
}

fn span(text: &str, is_italic: bool) -> Inline {
    Inline::Text(Span {
        line_height: LineHeight::Normal,
        text: text.to_string(),
        font: Font {
            is_italic,
            ..Font::default()
        },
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

#[test]
fn block_text_starts_where_layout_counts_it() {
    let chapter = Chapter {
        anchors: Vec::new(),
        language: None,
        blocks: vec![
            lines(vec![span("one ", false), span("two", true)]),
            lines(vec![span("three", false)]),
        ],
        links: Vec::new(),
        decorated_runs: Vec::new(),
        painted_pictures: Vec::new(),
        usual_code_typeface: None,
    };
    let texts: Vec<(usize, String)> = chapter
        .block_texts()
        .into_iter()
        .map(|text| (text.start.0, text.searched()))
        .collect();
    assert_eq!(
        texts,
        [(0, "one two".to_string()), (7, "three".to_string())]
    );
    let pages = pages::lay_out(&chapter, COLUMN, &DIMENSIONS, &FixedWidthMeasurer);
    let starts: Vec<usize> = pages[0].lines.iter().map(|line| line.start.0).collect();
    assert_eq!(starts, [0, 7]);
}

fn page_with_title_and_sign() -> Page {
    let sign = Inline::Picture(Box::new(Picture {
        file: Some(PictureFile {
            href: PictureHref("gull.png".to_string()),
            size: PictureSize {
                width: 10,
                height: 30,
            },
        }),
        description: Description::Absent,
        style: PictureStyle::default(),
        link: None,
        decorated_run: None,
    }));
    let chapter = Chapter {
        anchors: Vec::new(),
        links: Vec::new(),
        language: None,
        blocks: vec![
            Block {
                style: BlockStyle {
                    font: Font {
                        size: Size::TextSizes(TextSizes(2.0)),
                        ..Font::default()
                    },
                    ..BlockStyle::default()
                },
                inside: Inside::Lines(vec![span("Gulls", false)]),
            },
            lines(vec![sign, span(" walked", false)]),
        ],
        decorated_runs: Vec::new(),
        painted_pictures: Vec::new(),
        usual_code_typeface: None,
    };
    pages::lay_out(&chapter, COLUMN, &DIMENSIONS, &FixedWidthMeasurer).remove(0)
}

fn character_highlights(
    page: &Page,
    characters: std::ops::Range<usize>,
    height: Height,
) -> Vec<Highlight> {
    let characters = CharacterCount(characters.start)..CharacterCount(characters.end);
    highlights_of(page, &characters, height, &FixedWidthMeasurer)
}

#[test]
fn highlight_is_as_tall_as_its_line_text_and_not_picture_beside_it() {
    let page = page_with_title_and_sign();
    let in_title = character_highlights(&page, 0..5, Height::Letters)[0];
    let title_line = &page.lines[0];
    assert_eq!(title_line.height, Pixels(40.0));
    assert_eq!(in_title.height, Pixels(40.0));
    assert_eq!(in_title.top, title_line.top);
    let beside_picture = character_highlights(&page, 7..13, Height::Letters)[0];
    let line_with_picture = &page.lines[1];
    assert_eq!(line_with_picture.height, Pixels(37.0));
    assert_eq!(beside_picture.height, Pixels(20.0));
    assert_eq!(beside_picture.top, line_with_picture.top + Pixels(17.0));
}

#[test]
fn line_height_highlight_fills_line_that_picture_made_taller() {
    let page = page_with_title_and_sign();
    let line_with_picture = &page.lines[1];
    let picture = &line_with_picture.pictures[0];
    let walked_end = line_with_picture
        .words
        .last()
        .map(|word| word.left + word.width);
    assert_eq!(
        character_highlights(&page, 5..13, Height::Line),
        [Highlight {
            left: picture.left,
            top: line_with_picture.top,
            width: walked_end.unwrap() - picture.left,
            height: line_with_picture.height,
        }]
    );
    let beside_picture = character_highlights(&page, 7..13, Height::Line)[0];
    assert_eq!(beside_picture.top, line_with_picture.top);
    assert_eq!(beside_picture.height, line_with_picture.height);
}

#[test]
fn cells_side_by_side_have_highlight_each_and_none_over_gap() {
    let cells = ["Rope", "Sail"].map(|text| TableCell {
        blocks: vec![lines(vec![span(text, false)])],
        ..TableCell::default()
    });
    let chapter = Chapter {
        blocks: vec![Block {
            inside: Inside::Table(Table {
                border_model: BorderModel::Separated {
                    space_between_columns: Size::Pixels(Pixels(10.0)),
                    space_between_rows: Size::ZERO,
                },
                bodies: vec![RowGroup {
                    rows: vec![TableRow {
                        cells: cells.to_vec(),
                        ..TableRow::default()
                    }],
                    ..RowGroup::default()
                }],
                ..Table::default()
            }),
            ..Block::default()
        }],
        ..Chapter::default()
    };
    let page = pages::lay_out(&chapter, COLUMN, &DIMENSIONS, &FixedWidthMeasurer).remove(0);
    for height in [Height::Letters, Height::Line] {
        let edges: Vec<(f32, f32)> = character_highlights(&page, 0..8, height)
            .iter()
            .map(|highlight| (highlight.left.0, (highlight.left + highlight.width).0))
            .collect();
        assert_eq!(edges, [(135.0, 155.0), (165.0, 185.0)]);
    }
}

#[test]
fn letter_height_highlight_on_picture_covers_picture_alone() {
    let page = page_with_title_and_sign();
    let picture = &page.lines[1].pictures[0];
    assert_eq!(
        character_highlights(&page, 5..6, Height::Letters),
        [Highlight {
            left: picture.left,
            top: picture.top,
            width: picture.width,
            height: picture.height,
        }]
    );
}
