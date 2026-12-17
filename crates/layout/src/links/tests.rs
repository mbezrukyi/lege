use content::{
    Alignment, Block, Chapter, ChapterIndex, CharacterCount, LinkTarget, Paragraph, Span, Table,
    TableCell, TableRow,
};

use super::link_at;
use crate::{Column, FixedWidthMeasurer, LineHeights, Page, PageSettings, Pixels, lay_out};

const COLUMN: Column = Column {
    width: Pixels(150.0),
    text_size: Pixels(10.0),
};
const SETTINGS: PageSettings = PageSettings {
    window_width: Pixels(400.0),
    window_height: Pixels(200.0),
    line_spacing: 2.0,
    vertical_margin: LineHeights(1.0),
};
const TO_THE_COAST: LinkTarget = LinkTarget::InBook {
    chapter: ChapterIndex(1),
    anchor: None,
};
const TO_THE_ISLAND: LinkTarget = LinkTarget::InBook {
    chapter: ChapterIndex(2),
    anchor: None,
};

fn span(text: &str, link: Option<LinkTarget>) -> Span {
    Span {
        text: text.to_string(),
        is_italic: false,
        is_bold: false,
        link,
    }
}

fn paragraph(spans: Vec<Span>) -> Block {
    Block::Paragraph(Paragraph {
        alignment: Alignment::Start,
        spans,
    })
}

fn pages_of(blocks: Vec<Block>) -> Vec<Page> {
    let chapter = Chapter {
        language: None,
        blocks,
        anchors: Vec::new(),
    };
    lay_out(&chapter, COLUMN, &SETTINGS, &FixedWidthMeasurer)
}

fn links_of(page: &Page) -> Vec<(usize, usize, &LinkTarget)> {
    page.links
        .iter()
        .map(|link| (link.characters.start.0, link.characters.end.0, &link.target))
        .collect()
}

fn words_of_the_link(page: &Page, text_of_first_word: &str) -> (Pixels, Pixels) {
    let (line, word) = page
        .lines
        .iter()
        .find_map(|line| {
            let word = line
                .words
                .iter()
                .find(|word| word.text == text_of_first_word)?;
            Some((line, word))
        })
        .unwrap();
    (word.left + word.width / 2.0, line.top + line.height / 2.0)
}

#[test]
fn a_page_holds_its_links_with_the_characters_of_each() {
    let pages = pages_of(vec![paragraph(vec![
        span("See ", None),
        span("the ", Some(TO_THE_COAST)),
        Span {
            is_italic: true,
            ..span("coast", Some(TO_THE_COAST))
        },
        span(" and ", None),
        span("the island", Some(TO_THE_ISLAND)),
        span(".", None),
    ])]);
    assert_eq!(
        links_of(&pages[0]),
        [(4, 13, &TO_THE_COAST), (18, 28, &TO_THE_ISLAND)]
    );
}

#[test]
fn two_links_to_one_target_with_text_between_them_stay_two_links() {
    let pages = pages_of(vec![paragraph(vec![
        span("north", Some(TO_THE_COAST)),
        span(" or ", None),
        span("south", Some(TO_THE_COAST)),
    ])]);
    assert_eq!(
        links_of(&pages[0]),
        [(0, 5, &TO_THE_COAST), (9, 14, &TO_THE_COAST)]
    );
}

#[test]
fn a_link_is_only_on_the_pages_that_show_a_part_of_it() {
    let filler = "The gulls walked along the harbour wall as if they owned it. ".repeat(4);
    let pages = pages_of(vec![
        paragraph(vec![
            span(&filler, None),
            span("the island far away", Some(TO_THE_ISLAND)),
        ]),
        paragraph(vec![span(&filler, None)]),
    ]);
    let pages_with_the_link: Vec<usize> = pages
        .iter()
        .enumerate()
        .filter(|(_, page)| !page.links.is_empty())
        .map(|(index, _)| index)
        .collect();
    assert!(pages.len() > pages_with_the_link.len());
    assert!(!pages_with_the_link.is_empty());
    for index in pages_with_the_link {
        let link = &pages[index].links[0];
        let shows_a_part_of_the_link = pages[index]
            .lines
            .iter()
            .flat_map(|line| &line.words)
            .filter_map(|word| word.characters_of_the_chapter.as_ref())
            .any(|of_word| {
                of_word.start < link.characters.end && link.characters.start < of_word.end
            });
        assert!(shows_a_part_of_the_link);
    }
}

#[test]
fn a_link_in_a_cell_of_a_table_is_on_the_page() {
    let pages = pages_of(vec![Block::Table(Table {
        rows: vec![TableRow {
            cells: vec![
                TableCell {
                    alignment: Alignment::Start,
                    spans: vec![span("Port", None)],
                },
                TableCell {
                    alignment: Alignment::Start,
                    spans: vec![span("Cray", Some(TO_THE_COAST))],
                },
            ],
        }],
    })]);
    assert_eq!(links_of(&pages[0]), [(4, 8, &TO_THE_COAST)]);
}

#[test]
fn a_point_on_a_word_of_a_link_or_between_two_of_its_words_finds_the_link() {
    let pages = pages_of(vec![paragraph(vec![
        span("See ", None),
        span("the coast", Some(TO_THE_COAST)),
        span(" today.", None),
    ])]);
    let page = &pages[0];
    let (left_of_the, top) = words_of_the_link(page, "the");
    let (left_of_coast, _) = words_of_the_link(page, "coast");
    let (left_of_see, _) = words_of_the_link(page, "See");
    let (left_of_today, _) = words_of_the_link(page, "today.");
    let between_the_two_words = (left_of_the + left_of_coast) / 2.0;
    let target_at = |left: Pixels, top: Pixels| link_at(page, left, top).map(|link| &link.target);
    assert_eq!(target_at(left_of_the, top), Some(&TO_THE_COAST));
    assert_eq!(target_at(left_of_coast, top), Some(&TO_THE_COAST));
    assert_eq!(target_at(between_the_two_words, top), Some(&TO_THE_COAST));
    assert_eq!(target_at(left_of_see, top), None);
    assert_eq!(target_at(left_of_today, top), None);
    assert_eq!(target_at(left_of_the, top + Pixels(100.0)), None);
    assert_eq!(
        page.links[0].characters,
        CharacterCount(4)..CharacterCount(13)
    );
}
