use content::{
    Alignment, Block, Chapter, ChapterIndex, CharacterCount, Inline, Inside, LinkTarget, Size,
    Span, Table, TableCell, TableRow,
};

use super::{link_at, underlines_of};
use crate::pages::{self, Column, Page};
use crate::{FixedWidthMeasurer, LineHeights, Pixels};

const COLUMN: Column = Column {
    width: Pixels(150.0),
    text_size: Pixels(10.0),
};
const DIMENSIONS: pages::Dimensions = pages::Dimensions {
    window_width: Pixels(400.0),
    window_height: Pixels(200.0),
    line_spacing: 2.0,
    vertical_margin: LineHeights(1.0),
};
const TO_COAST: LinkTarget = LinkTarget::InBook {
    chapter: ChapterIndex(1),
    anchor: None,
};
const TO_ISLAND: LinkTarget = LinkTarget::InBook {
    chapter: ChapterIndex(2),
    anchor: None,
};

fn span(text: &str, link: Option<LinkTarget>) -> Span {
    Span {
        text: text.to_string(),
        is_italic: false,
        is_bold: false,
        is_monospace: false,
        size: Size::TEXT_SIZE,
        link,
    }
}

fn paragraph(spans: Vec<Span>) -> Block {
    Block {
        inside: Inside::Lines(spans.into_iter().map(Inline::Text).collect()),
        ..Block::default()
    }
}

fn pages_of(blocks: Vec<Block>) -> Vec<Page> {
    let chapter = Chapter {
        language: None,
        blocks,
        anchors: Vec::new(),
    };
    pages::lay_out(&chapter, COLUMN, &DIMENSIONS, &FixedWidthMeasurer)
}

fn links_of(page: &Page) -> Vec<(usize, usize, &LinkTarget)> {
    page.links
        .iter()
        .map(|link| (link.characters.start.0, link.characters.end.0, &link.target))
        .collect()
}

fn underlines_of_first_link(page: &Page) -> Vec<String> {
    underlines_of(page, &page.links[0], &FixedWidthMeasurer)
        .iter()
        .map(|underline| {
            format!(
                "from {} to {}",
                underline.left.0,
                (underline.left + underline.width).0
            )
        })
        .collect()
}

fn underlines_of_link_in_sentence(link_text: &str) -> Vec<String> {
    let pages = pages_of(vec![paragraph(vec![
        span("See ", None),
        span(link_text, Some(TO_COAST)),
        span(" today.", None),
    ])]);
    underlines_of_first_link(&pages[0])
}

fn word_middle(page: &Page, word_text: &str) -> (Pixels, Pixels) {
    let (line, word) = page
        .lines
        .iter()
        .find_map(|line| {
            let word = line.words.iter().find(|word| word.text == word_text)?;
            Some((line, word))
        })
        .unwrap();
    (word.left + word.width / 2.0, line.top + line.height / 2.0)
}

#[test]
fn page_holds_links_with_their_characters() {
    let pages = pages_of(vec![paragraph(vec![
        span("See ", None),
        span("the ", Some(TO_COAST)),
        Span {
            is_italic: true,
            ..span("coast", Some(TO_COAST))
        },
        span(" and ", None),
        span("the island", Some(TO_ISLAND)),
        span(".", None),
    ])]);
    assert_eq!(
        links_of(&pages[0]),
        [(4, 13, &TO_COAST), (18, 28, &TO_ISLAND)]
    );
}

#[test]
fn two_links_to_one_target_with_text_between_them_stay_two_links() {
    let pages = pages_of(vec![paragraph(vec![
        span("north", Some(TO_COAST)),
        span(" or ", None),
        span("south", Some(TO_COAST)),
    ])]);
    assert_eq!(links_of(&pages[0]), [(0, 5, &TO_COAST), (9, 14, &TO_COAST)]);
}

#[test]
fn link_is_only_on_pages_that_show_it() {
    let filler = "The gulls walked along the harbour wall as if they owned it. ".repeat(4);
    let pages = pages_of(vec![
        paragraph(vec![
            span(&filler, None),
            span("the island far away", Some(TO_ISLAND)),
        ]),
        paragraph(vec![span(&filler, None)]),
    ]);
    let pages_with_link: Vec<usize> = pages
        .iter()
        .enumerate()
        .filter(|(_, page)| !page.links.is_empty())
        .map(|(index, _)| index)
        .collect();
    assert!(pages.len() > pages_with_link.len());
    assert!(!pages_with_link.is_empty());
    for index in pages_with_link {
        let link = &pages[index].links[0];
        let shows_link = pages[index]
            .lines
            .iter()
            .flat_map(|line| &line.words)
            .filter_map(|word| word.characters_in_chapter.as_ref())
            .any(|word_characters| {
                word_characters.start < link.characters.end
                    && link.characters.start < word_characters.end
            });
        assert!(shows_link);
    }
}

#[test]
fn link_in_table_cell_is_on_page() {
    let pages = pages_of(vec![Block {
        inside: Inside::Table(Table {
            rows: vec![TableRow {
                cells: vec![
                    TableCell {
                        alignment: Alignment::Start,
                        spans: vec![span("Port", None)],
                    },
                    TableCell {
                        alignment: Alignment::Start,
                        spans: vec![span("Cray", Some(TO_COAST))],
                    },
                ],
            }],
        }),
        ..Block::default()
    }]);
    assert_eq!(links_of(&pages[0]), [(4, 8, &TO_COAST)]);
}

#[test]
fn point_on_link_word_or_between_two_link_words_finds_link() {
    let pages = pages_of(vec![paragraph(vec![
        span("See ", None),
        span("the coast", Some(TO_COAST)),
        span(" today.", None),
    ])]);
    let page = &pages[0];
    let (first_link_word_left, top) = word_middle(page, "the");
    let (last_link_word_left, _) = word_middle(page, "coast");
    let (word_before_link_left, _) = word_middle(page, "See");
    let (word_after_link_left, _) = word_middle(page, "today.");
    let between_link_words = (first_link_word_left + last_link_word_left) / 2.0;
    let target_at = |left: Pixels, top: Pixels| link_at(page, left, top).map(|link| &link.target);
    assert_eq!(target_at(first_link_word_left, top), Some(&TO_COAST));
    assert_eq!(target_at(last_link_word_left, top), Some(&TO_COAST));
    assert_eq!(target_at(between_link_words, top), Some(&TO_COAST));
    assert_eq!(target_at(word_before_link_left, top), None);
    assert_eq!(target_at(word_after_link_left, top), None);
    assert_eq!(target_at(first_link_word_left, top + Pixels(100.0)), None);
    assert_eq!(
        page.links[0].characters,
        CharacterCount(4)..CharacterCount(13)
    );
}

#[test]
fn link_with_no_bracket_at_its_ends_is_underlined_whole() {
    assert_eq!(
        underlines_of_link_in_sentence("the coast"),
        ["from 145 to 190"]
    );
    assert_eq!(
        underlines_of_link_in_sentence("see (5) there"),
        ["from 145 to 210"]
    );
}

#[test]
fn bracket_at_end_of_link_is_left_out_of_underline() {
    for (link_text, underline) in [
        ("[5]", "from 150 to 155"),
        ("(see)", "from 150 to 165"),
        ("{5}", "from 150 to 155"),
        ("[(5)]", "from 155 to 160"),
        ("(see", "from 150 to 165"),
        ("see)", "from 145 to 160"),
        ("see (5)", "from 145 to 175"),
    ] {
        assert_eq!(
            underlines_of_link_in_sentence(link_text),
            [underline],
            "{link_text}"
        );
    }
}

#[test]
fn link_of_brackets_alone_is_underlined_whole() {
    assert_eq!(underlines_of_link_in_sentence("[]"), ["from 145 to 155"]);
    assert_eq!(underlines_of_link_in_sentence("( )"), ["from 145 to 160"]);
}

#[test]
fn link_over_several_lines_leaves_out_bracket_only_where_it_shows() {
    let pages = pages_of(vec![paragraph(vec![span(
        "(the gulls walked along the harbour wall as if they owned it)",
        Some(TO_ISLAND),
    )])]);
    let page = &pages[0];
    let last_line = page.lines.len() - 1;
    let expected: Vec<String> = page
        .lines
        .iter()
        .enumerate()
        .map(|(index, line)| {
            let last_word = line.words.last().unwrap();
            let left = line.words[0].left.0 + if index == 0 { 5.0 } else { 0.0 };
            let right =
                (last_word.left + last_word.width).0 - if index == last_line { 5.0 } else { 0.0 };
            format!("from {left} to {right}")
        })
        .collect();
    assert!(page.lines.len() > 2);
    assert_eq!(underlines_of_first_link(page), expected);
}

#[test]
fn bracket_of_link_from_right_to_left_is_left_out_at_its_own_side() {
    let hebrew_word = "\u{5e9}\u{5dc}\u{5d5}\u{5dd}";
    let pages = pages_of(vec![paragraph(vec![
        span(&format!("{hebrew_word} "), None),
        span(&format!("({hebrew_word}"), Some(TO_COAST)),
        span(&format!(" {hebrew_word}"), None),
    ])]);
    let page = &pages[0];
    let link_word = page.lines[0]
        .words
        .iter()
        .find(|word| word.text.starts_with('('))
        .unwrap();
    let right = (link_word.left + link_word.width).0;
    assert_eq!(
        underlines_of_first_link(page),
        [format!("from {} to {}", link_word.left.0, right - 5.0)]
    );
}
