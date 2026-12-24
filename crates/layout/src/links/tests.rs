use content::{
    Block, BlockStyle, Chapter, ChapterIndex, CharacterCount, Description, Font, Inline, Inside,
    LineHeight, LinkIndex, LinkTarget, Picture, PictureDisplay, PictureFile, PictureHref,
    PictureSize, PictureStyle, RowGroup, Size, Span, Table, TableCell, TableRow, TextSide,
};

use super::{LabelSide, LastPart, LinkEnd, end_of, link_at, underlines_of};
use crate::highlights::Highlight;
use crate::pages::{self, Column, Page, Word};
use crate::{FixedWidthMeasurer, LineHeights, LineSpacing, LongWords, Pixels};

const COLUMN: Column = Column {
    width: Pixels(150.0),
    text_size: Pixels(10.0),
};
const DIMENSIONS: pages::Dimensions = pages::Dimensions {
    window_width: Pixels(400.0),
    window_height: Pixels(200.0),
    line_spacing: LineSpacing::WhereBookSetsNone(2.0),
    picked_alignment: None,
    long_words: LongWords::Split,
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
const COAST_LINK: LinkIndex = LinkIndex(0);
const ISLAND_LINK: LinkIndex = LinkIndex(1);
const OTHER_COAST_LINK: LinkIndex = LinkIndex(2);
const LAST_COAST_LINK: LinkIndex = LinkIndex(3);
const LINK_TARGETS: [LinkTarget; 4] = [TO_COAST, TO_ISLAND, TO_COAST, TO_COAST];
const SIGN_WIDTH: u32 = 10;
const SIGN_HEIGHT: u32 = 30;

fn span(text: &str, link: Option<LinkIndex>) -> Span {
    Span {
        line_height: LineHeight::Normal,
        text: text.to_string(),
        font: Font::default(),
        link,
        decorated_run: None,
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
        links: LINK_TARGETS.to_vec(),
        decorated_runs: Vec::new(),
        painted_pictures: Vec::new(),
        usual_code_typeface: None,
    };
    pages::lay_out(&chapter, COLUMN, &DIMENSIONS, &FixedWidthMeasurer)
}

fn links_of(page: &Page) -> Vec<(usize, usize, &LinkTarget)> {
    page.links
        .iter()
        .map(|link| (link.characters.start.0, link.characters.end.0, &link.target))
        .collect()
}

fn first_link_underlines(page: &Page) -> Vec<String> {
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

fn first_link_last_part(page: &Page) -> LastPart {
    end_of(page, &page.links[0].characters, &FixedWidthMeasurer)
        .unwrap()
        .last_part
}

fn link_underlines_in_sentence(link_text: &str) -> Vec<String> {
    let pages = pages_of(vec![paragraph(vec![
        span("See ", None),
        span(link_text, Some(COAST_LINK)),
        span(" today.", None),
    ])]);
    first_link_underlines(&pages[0])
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
fn link_end_holds_larger_size_among_its_letters_and_text_around_it() {
    for (letter_size, end_size) in [(5.0, 10.0), (10.0, 10.0), (30.0, 30.0)] {
        let link = Span {
            font: Font {
                size: Size::Pixels(Pixels(letter_size)),
                ..Font::default()
            },
            ..span("coast", Some(COAST_LINK))
        };
        let pages = pages_of(vec![paragraph(vec![span("See ", None), link])]);
        let page = &pages[0];
        let end = end_of(page, &page.links[0].characters, &FixedWidthMeasurer).unwrap();
        assert_eq!(end.text_size, Pixels(end_size));
        assert_eq!(end.baseline, page.lines[0].baseline);
    }
}

#[test]
fn page_holds_links_with_their_characters() {
    let pages = pages_of(vec![paragraph(vec![
        span("See ", None),
        span("the ", Some(COAST_LINK)),
        Span {
            font: Font {
                is_italic: true,
                ..Font::default()
            },
            ..span("coast", Some(COAST_LINK))
        },
        span(" and ", None),
        span("the island", Some(ISLAND_LINK)),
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
        span("north", Some(COAST_LINK)),
        span(" or ", None),
        span("south", Some(OTHER_COAST_LINK)),
    ])]);
    assert_eq!(links_of(&pages[0]), [(0, 5, &TO_COAST), (9, 14, &TO_COAST)]);
}

#[test]
fn link_is_only_on_pages_that_show_it() {
    let filler = "The gulls walked along the harbour wall as if they owned it. ".repeat(4);
    let pages = pages_of(vec![
        paragraph(vec![
            span(&filler, None),
            span("the island far away", Some(ISLAND_LINK)),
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
            bodies: vec![RowGroup {
                rows: vec![TableRow {
                    cells: [span("Port", None), span("Cray", Some(COAST_LINK))]
                        .map(|span| TableCell {
                            blocks: vec![paragraph(vec![span])],
                            ..TableCell::default()
                        })
                        .to_vec(),
                    ..TableRow::default()
                }],
                ..RowGroup::default()
            }],
            ..Table::default()
        }),
        ..Block::default()
    }]);
    assert_eq!(links_of(&pages[0]), [(4, 8, &TO_COAST)]);
}

#[test]
fn link_in_cut_row_is_only_on_page_that_shows_it() {
    let long_cell = vec![paragraph(vec![span(&"Port ".repeat(80), None)])];
    let cell_with_link = vec![paragraph(vec![span("Cray", Some(COAST_LINK))])];
    let pages = pages_of(vec![Block {
        inside: Inside::Table(Table {
            bodies: vec![RowGroup {
                rows: vec![TableRow {
                    cells: [long_cell, cell_with_link]
                        .map(|blocks| TableCell {
                            blocks,
                            ..TableCell::default()
                        })
                        .to_vec(),
                    ..TableRow::default()
                }],
                ..RowGroup::default()
            }],
            ..Table::default()
        }),
        ..Block::default()
    }]);
    let links_on_pages: Vec<usize> = pages.iter().map(|page| page.links.len()).collect();
    assert_eq!(links_on_pages, [1, 0]);
}

fn cell(blocks: Vec<Block>) -> TableCell {
    TableCell {
        blocks,
        ..TableCell::default()
    }
}

fn group(rows: Vec<Vec<Block>>) -> RowGroup {
    RowGroup {
        rows: rows
            .into_iter()
            .map(|blocks| TableRow {
                cells: vec![cell(blocks)],
                ..TableRow::default()
            })
            .collect(),
        ..RowGroup::default()
    }
}

fn long_table(head: Vec<Block>, foot: Vec<Block>) -> Block {
    let body = (0..12)
        .map(|_| vec![paragraph(vec![span("Port", None)])])
        .collect();
    Block {
        inside: Inside::Table(Table {
            head: Some(group(vec![head])),
            bodies: vec![group(body)],
            foot: Some(group(vec![foot])),
            ..Table::default()
        }),
        ..Block::default()
    }
}

#[test]
fn link_in_repeated_head_is_one_it_repeats() {
    let pages = pages_of(vec![long_table(
        vec![lines(vec![
            text("See ", None),
            text("(the coast)", Some(COAST_LINK)),
            sign_as_high_as_letters(Some(ISLAND_LINK)),
        ])],
        Vec::new(),
    )]);
    let [first_page, next_page] = pages.as_slice() else {
        panic!("{} pages", pages.len());
    };
    assert_eq!(first_page.repeated_lines, []);
    let [repeat] = next_page.repeated_lines.as_slice() else {
        panic!("{} lines are repeated", next_page.repeated_lines.len());
    };
    let expected_links = [(4, 15, &TO_COAST), (15, 16, &TO_ISLAND)];
    assert_eq!(links_of(first_page), expected_links);
    assert_eq!(links_of(next_page), expected_links);

    let link_word = &repeat.words[1];
    let middle = repeat.top + repeat.height / 2.0;
    assert_eq!(
        target_at(next_page, link_word.left, middle),
        Some(&TO_COAST)
    );
    let picture = &repeat.pictures[0];
    assert_eq!(
        target_at(next_page, picture.left, picture.top),
        Some(&TO_ISLAND)
    );
    assert_eq!(
        first_link_underlines(next_page),
        first_link_underlines(first_page)
    );
    let end_on = |page: &Page, link: usize| {
        end_of(page, &page.links[link].characters, &FixedWidthMeasurer).unwrap()
    };
    let LastPart::Letters(last_letters) = end_on(next_page, 0).last_part else {
        panic!("link does not end with letters");
    };
    assert_eq!(last_letters.top, repeat.text_top);
    for link in [0, 1] {
        assert_eq!(end_on(next_page, link), end_on(first_page, link));
    }
}

#[test]
fn head_and_foot_with_links_hold_each_link_once() {
    let link = |name: &str, link: LinkIndex| paragraph(vec![span(name, Some(link))]);
    let head_too_tall_to_repeat = vec![link("Cray", COAST_LINK), link("Skye", ISLAND_LINK)];
    let foot = vec![link("Mull", OTHER_COAST_LINK)];
    let pages = pages_of(vec![long_table(head_too_tall_to_repeat, foot)]);
    let foot_start = 8 + 12 * 4;
    let link_in_foot = (foot_start, foot_start + 4, &TO_COAST);
    assert_eq!(
        links_of(&pages[0]),
        [(0, 4, &TO_COAST), (4, 8, &TO_ISLAND), link_in_foot]
    );
    for page in &pages[1..] {
        assert_eq!(links_of(page), [link_in_foot]);
    }
}

#[test]
fn point_on_link_word_or_between_two_link_words_finds_link() {
    let pages = pages_of(vec![paragraph(vec![
        span("See ", None),
        span("the coast", Some(COAST_LINK)),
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
        link_underlines_in_sentence("the coast"),
        ["from 145 to 190"]
    );
    assert_eq!(
        link_underlines_in_sentence("see (5) there"),
        ["from 145 to 210"]
    );
}

#[test]
fn underline_leaves_out_bracket_at_link_end() {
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
            link_underlines_in_sentence(link_text),
            [underline],
            "{link_text}"
        );
    }
}

#[test]
fn link_with_only_brackets_is_underlined_whole() {
    assert_eq!(link_underlines_in_sentence("[]"), ["from 145 to 155"]);
    assert_eq!(link_underlines_in_sentence("( )"), ["from 145 to 160"]);
}

#[test]
fn link_over_several_lines_leaves_out_bracket_only_where_it_shows() {
    let pages = pages_of(vec![paragraph(vec![span(
        "(the gulls walked along the harbour wall as if they owned it)",
        Some(ISLAND_LINK),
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
    assert_eq!(first_link_underlines(page), expected);
}

#[test]
fn underline_leaves_out_bracket_in_right_to_left_link_at_its_own_side() {
    let hebrew_word = "\u{5e9}\u{5dc}\u{5d5}\u{5dd}";
    let pages = pages_of(vec![paragraph(vec![
        span(&format!("{hebrew_word} "), None),
        span(&format!("({hebrew_word}"), Some(COAST_LINK)),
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
        first_link_underlines(page),
        [format!("from {} to {}", link_word.left.0, right - 5.0)]
    );
}

fn sign(link: Option<LinkIndex>) -> Inline {
    sign_with_height(SIGN_HEIGHT, link)
}

fn sign_as_high_as_letters(link: Option<LinkIndex>) -> Inline {
    sign_with_height(10, link)
}

fn sign_with_height(height: u32, link: Option<LinkIndex>) -> Inline {
    Inline::Picture(Box::new(picture_with_height(height, link)))
}

fn picture_with_height(height: u32, link: Option<LinkIndex>) -> Picture {
    Picture {
        file: Some(PictureFile {
            href: PictureHref("sign.png".to_string()),
            size: PictureSize {
                width: SIGN_WIDTH,
                height,
            },
        }),
        description: Description::Words("sign".to_string()),
        style: PictureStyle::default(),
        link,
        decorated_run: None,
    }
}

fn text(text: &str, link: Option<LinkIndex>) -> Inline {
    Inline::Text(span(text, link))
}

fn lines(inlines: Vec<Inline>) -> Block {
    Block {
        inside: Inside::Lines(inlines),
        ..Block::default()
    }
}

fn only_picture(page: &Page) -> &pages::Picture {
    let mut pictures = page.pictures();
    let picture = pictures.next().unwrap();
    assert!(pictures.next().is_none());
    picture
}

fn target_at(page: &Page, left: Pixels, top: Pixels) -> Option<&LinkTarget> {
    link_at(page, left, top).map(|link| &link.target)
}

fn word_of<'a>(page: &'a Page, word_text: &str) -> &'a Word {
    page.lines
        .iter()
        .flat_map(|line| &line.words)
        .find(|word| word.text == word_text)
        .unwrap()
}

fn word_edges(page: &Page, word_text: &str) -> String {
    let word = word_of(page, word_text);
    format!("from {} to {}", word.left.0, (word.left + word.width).0)
}

#[test]
fn picture_alone_in_link_is_followed_anywhere_on_it_and_ends_its_link() {
    assert_picture_starting_page_is_link(lines(vec![sign(Some(COAST_LINK))]));
}

#[test]
fn floated_picture_in_link_is_followed_anywhere_on_it_and_ends_its_link() {
    let floated = Inline::Floated(Box::new(Block {
        style: BlockStyle {
            floated_at: Some(TextSide::Left),
            ..BlockStyle::default()
        },
        inside: Inside::Picture(picture_with_height(SIGN_HEIGHT, Some(COAST_LINK))),
    }));
    let text_beside = text("Fog over the harbour", None);
    assert_picture_starting_page_is_link(lines(vec![floated, text_beside]));
}

fn assert_picture_starting_page_is_link(block: Block) {
    let pages = pages_of(vec![block]);
    let page = &pages[0];
    let picture = only_picture(page);
    let right = picture.left + picture.width;
    let bottom = picture.top + picture.height;
    let just_inside = Pixels(0.5);
    assert_eq!(links_of(page), [(0, 1, &TO_COAST)]);
    assert_eq!(target_at(page, picture.left, picture.top), Some(&TO_COAST));
    assert_eq!(
        target_at(page, right - just_inside, bottom - just_inside),
        Some(&TO_COAST)
    );
    assert_eq!(target_at(page, right + just_inside, picture.top), None);
    assert!(underlines_of(page, &page.links[0], &FixedWidthMeasurer).is_empty());
    assert_eq!(
        end_of(page, &page.links[0].characters, &FixedWidthMeasurer),
        Some(LinkEnd {
            last_part: LastPart::Picture(Highlight {
                left: picture.left,
                top: picture.top,
                width: picture.width,
                height: picture.height,
            }),
            label_side: LabelSide::Right(right),
            baseline: page.lines[0].baseline,
            text_size: Pixels(10.0),
        })
    );
}

#[test]
fn picture_in_sentence_is_link_with_no_underline_and_words_beside_it_are_no_link() {
    let pages = pages_of(vec![lines(vec![
        text("See ", None),
        sign(Some(COAST_LINK)),
        text(" today.", None),
    ])]);
    let page = &pages[0];
    let picture = only_picture(page);
    let (word_before_left, top) = word_middle(page, "See");
    assert_eq!(links_of(page), [(4, 5, &TO_COAST)]);
    assert!(underlines_of(page, &page.links[0], &FixedWidthMeasurer).is_empty());
    assert_eq!(
        target_at(
            page,
            picture.left + picture.width / 2.0,
            picture.top + picture.height / 2.0
        ),
        Some(&TO_COAST)
    );
    assert_eq!(target_at(page, word_before_left, top), None);
    assert!(matches!(first_link_last_part(page), LastPart::Picture(_)));
}

#[test]
fn link_in_both_directions_is_underlined_piece_by_piece() {
    let pages = pages_of(vec![lines(vec![
        text("See ", None),
        text("Tide \u{5d0}\u{5d1}\u{5d2}", Some(COAST_LINK)),
        text(" \u{5d3}\u{5d4} now.", None),
    ])]);
    let page = &pages[0];
    assert_eq!(
        first_link_underlines(page),
        [
            word_edges(page, "Tide"),
            word_edges(page, "\u{5d0}\u{5d1}\u{5d2}")
        ]
    );
}

#[test]
fn words_and_picture_in_one_link_are_one_link_underlined_beside_picture_only() {
    let pages = pages_of(vec![lines(vec![
        text("Ask at ", None),
        text("the ", Some(COAST_LINK)),
        sign(Some(COAST_LINK)),
        text(" beacon", Some(COAST_LINK)),
        text(" tonight.", None),
    ])]);
    let page = &pages[0];
    let picture = only_picture(page);
    assert_eq!(links_of(page), [(7, 19, &TO_COAST)]);
    assert_eq!(
        first_link_underlines(page),
        [word_edges(page, "the"), word_edges(page, "beacon")]
    );
    for underline in underlines_of(page, &page.links[0], &FixedWidthMeasurer) {
        let underline_right = underline.left + underline.width;
        assert!(underline_right <= picture.left || picture.left + picture.width <= underline.left);
    }
    let LastPart::Letters(end) = first_link_last_part(page) else {
        panic!("the link ends in letters");
    };
    let beacon = word_of(page, "beacon");
    assert_eq!((end.left, end.width), (beacon.left, beacon.width));
}

#[test]
fn touching_links_with_one_target_stay_apart_also_across_paragraphs() {
    let pages = pages_of(vec![
        lines(vec![text("12 Quay Street", Some(COAST_LINK))]),
        lines(vec![
            sign(Some(OTHER_COAST_LINK)),
            sign(Some(LAST_COAST_LINK)),
        ]),
    ]);
    assert_eq!(
        links_of(&pages[0]),
        [(0, 14, &TO_COAST), (14, 15, &TO_COAST), (15, 16, &TO_COAST)]
    );
}

#[test]
fn link_whose_spans_cross_paragraph_end_is_one_link() {
    let pages = pages_of(vec![
        lines(vec![text("the coast", Some(COAST_LINK))]),
        lines(vec![sign(Some(COAST_LINK))]),
    ]);
    assert_eq!(links_of(&pages[0]), [(0, 10, &TO_COAST)]);
}

#[test]
fn block_picture_in_link_puts_link_on_page_that_shows_only_it() {
    let block_picture = Picture {
        style: PictureStyle {
            display: PictureDisplay::Block,
            ..PictureStyle::default()
        },
        ..picture_with_height(SIGN_HEIGHT, Some(ISLAND_LINK))
    };
    let pages = pages_of(vec![Block {
        inside: Inside::Picture(block_picture),
        ..Block::default()
    }]);
    let page = &pages[0];
    let picture = only_picture(page);
    assert_eq!(links_of(page), [(0, 1, &TO_ISLAND)]);
    assert_eq!(
        target_at(
            page,
            picture.left + picture.width / 2.0,
            picture.top + picture.height / 2.0
        ),
        Some(&TO_ISLAND)
    );
    assert!(matches!(first_link_last_part(page), LastPart::Picture(_)));
}

#[test]
fn description_that_replaces_picture_is_underlined_and_ends_link() {
    let lost_chart = Inline::Picture(Box::new(Picture {
        file: None,
        description: Description::Words("the lost chart".to_string()),
        style: PictureStyle::default(),
        link: Some(COAST_LINK),
        decorated_run: None,
    }));
    let pages = pages_of(vec![lines(vec![text("See ", None), lost_chart])]);
    let page = &pages[0];
    assert_eq!(links_of(page), [(4, 18, &TO_COAST)]);
    assert_eq!(first_link_underlines(page), ["from 145 to 215"]);
    assert!(matches!(first_link_last_part(page), LastPart::Letters(_)));
}
