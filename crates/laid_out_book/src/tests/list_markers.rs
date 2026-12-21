use std::sync::Arc;

use content::ChapterIndex;
use layout::pages::{Column, Line, Page, Word, window_column};
use layout::{FixedWidthMeasurer, Measurer, Pixels, TextStyle};

use super::{BookOnOneThread, TEXT_SIZE, setup_with};

const BOOK_WITH_LIST_MARKERS: &str = "list-markers";
const NAVIGATION_DOCUMENT: ChapterIndex = ChapterIndex(0);
const KINDS: ChapterIndex = ChapterIndex(1);
const PLACES: ChapterIndex = ChapterIndex(2);
const PICTURES: ChapterIndex = ChapterIndex(3);
const LIST_INSET: Pixels = Pixels(40.0);
const LEAF_WIDTH: Pixels = Pixels(14.0);
const LEAF_HEIGHT: Pixels = Pixels(40.0);

fn pages_of(chapter: ChapterIndex) -> Arc<[Page]> {
    let book = BookOnOneThread::laid_out_whole(BOOK_WITH_LIST_MARKERS);
    book.laid_out_book.pages_of(chapter).unwrap()
}

fn column_left() -> Pixels {
    let setup = setup_with(TEXT_SIZE);
    let column: Column = window_column(
        setup.dimensions.window_width,
        TEXT_SIZE,
        setup.column_width,
        &FixedWidthMeasurer,
    );
    (setup.dimensions.window_width - column.width) / 2.0
}

fn lines_of(pages: &[Page]) -> impl Iterator<Item = &Line> {
    pages.iter().flat_map(|page| &page.lines)
}

fn is_text(word: &Word) -> bool {
    word.characters_in_chapter.is_some()
}

fn line_with<'a>(pages: &'a [Page], first_word: &str) -> &'a Line {
    lines_of(pages)
        .find(|line| {
            line.words
                .iter()
                .find(|word| is_text(word))
                .is_some_and(|word| word.text == first_word)
        })
        .unwrap_or_else(|| panic!("no line starts with {first_word}"))
}

fn word<'a>(pages: &'a [Page], text: &str) -> &'a Word {
    lines_of(pages)
        .flat_map(|line| &line.words)
        .find(|word| is_text(word) && word.text == text)
        .unwrap_or_else(|| panic!("no word {text}"))
}

fn marker_before<'a>(pages: &'a [Page], first_word: &str) -> Option<&'a Word> {
    line_with(pages, first_word)
        .words
        .iter()
        .find(|word| !is_text(word))
}

fn marker_text_before(pages: &[Page], first_word: &str) -> Option<String> {
    marker_before(pages, first_word).map(|marker| marker.text.clone())
}

fn space_width(style: TextStyle) -> Pixels {
    FixedWidthMeasurer.width_of(" ", style)
}

#[test]
fn every_item_has_marker_of_kind_and_number_that_its_book_asks_for() {
    let pages = pages_of(KINDS);
    let markers: Vec<(&str, Option<String>)> = [
        "Rope",
        "Sail",
        "Mainsail",
        "Topsail",
        "Anchor",
        "Buoy",
        "Ash",
        "Birch",
        "Alder",
        "Fourth",
        "Last",
        "Beyond",
        "Herodotus",
        "Ninth",
        "Tenth",
        "Three",
        "Two",
        "One",
        "Bare",
    ]
    .into_iter()
    .map(|first_word| (first_word, marker_text_before(&pages, first_word)))
    .collect();
    let expected: Vec<(&str, Option<String>)> = [
        ("Rope", Some("\u{2022}")),
        ("Sail", Some("\u{2022}")),
        ("Mainsail", Some("\u{25E6}")),
        ("Topsail", Some("\u{25AA}")),
        ("Anchor", Some("1.")),
        ("Buoy", Some("2.")),
        ("Ash", Some("a.")),
        ("Birch", Some("b.")),
        ("Alder", Some("A.")),
        ("Fourth", Some("iv.")),
        ("Last", Some("MMMCMXCIX.")),
        ("Beyond", Some("4000.")),
        ("Herodotus", Some("501.")),
        ("Ninth", Some("9.")),
        ("Tenth", Some("10.")),
        ("Three", Some("3.")),
        ("Two", Some("2.")),
        ("One", Some("1.")),
        ("Bare", None),
    ]
    .into_iter()
    .map(|(first_word, marker)| (first_word, marker.map(str::to_string)))
    .collect();
    assert_eq!(markers, expected);
}

#[test]
fn list_and_list_inside_it_stand_in_by_html_inset() {
    let pages = pages_of(KINDS);
    assert_eq!(word(&pages, "Rope").left, column_left() + LIST_INSET);
    assert_eq!(
        word(&pages, "Mainsail").left,
        column_left() + LIST_INSET * 2.0
    );
    assert_eq!(
        word(&pages, "Topsail").left,
        column_left() + LIST_INSET * 3.0
    );
}

#[test]
fn marker_and_its_space_end_where_box_of_item_starts_in_style_of_item() {
    let pages = pages_of(PLACES);
    let item_left = column_left() + LIST_INSET;
    for first_word in ["Heavy", "Indented", "Plain"] {
        let marker = marker_before(&pages, first_word).unwrap();
        assert_eq!(
            marker.left + marker.width + space_width(marker.style),
            item_left,
            "{first_word}"
        );
    }
    assert!(marker_before(&pages, "Heavy").unwrap().style.is_bold);
    assert!(!marker_before(&pages, "Plain").unwrap().style.is_bold);
    assert_eq!(word(&pages, "Plain").left, item_left);
    assert_eq!(word(&pages, "Indented").left, item_left + TEXT_SIZE * 2.0);
}

#[test]
fn inside_marker_is_first_word_of_first_line() {
    let pages = pages_of(PLACES);
    let line = line_with(&pages, "Inside");
    let texts: Vec<&str> = line.words.iter().map(|word| word.text.as_str()).collect();
    assert_eq!(texts, ["\u{2022}", "Inside", "rope"]);
    let marker = &line.words[0];
    assert_eq!(marker.left, column_left() + LIST_INSET);
    assert_eq!(
        line.words[1].left,
        marker.left + marker.width + space_width(marker.style)
    );
}

#[test]
fn only_element_shown_as_list_item_has_marker() {
    let pages = pages_of(PLACES);
    assert_eq!(marker_text_before(&pages, "Blockish"), None);
    assert_eq!(
        marker_text_before(&pages, "Loose").as_deref(),
        Some("\u{2022}")
    );
    assert_eq!(
        marker_text_before(&pages, "Division").as_deref(),
        Some("\u{2022}")
    );
    let lines_of_marker_alone = lines_of(&pages)
        .filter(|line| {
            let texts: Vec<&str> = line.words.iter().map(|word| word.text.as_str()).collect();
            texts == ["\u{2022}"]
        })
        .count();
    assert_eq!(lines_of_marker_alone, 1);
}

#[test]
fn picture_marker_shows_at_its_own_size_or_gives_way_to_marker_of_its_type() {
    let pages = pages_of(PICTURES);
    let leafy = line_with(&pages, "Leafy");
    assert_eq!(marker_text_before(&pages, "Leafy"), None);
    let leaf = &leafy.pictures[0];
    assert_eq!(
        leaf.href().map(|href| href.0.as_str()),
        Some("/EPUB/pictures/leaf.png")
    );
    assert_eq!((leaf.width, leaf.height), (LEAF_WIDTH, LEAF_HEIGHT));
    assert_eq!(leaf.character_in_chapter, None);
    assert_eq!(leaf.top + leaf.height, leafy.baseline);
    let leafy_word = word(&pages, "Leafy");
    assert_eq!(
        leaf.left + leaf.width + space_width(leafy_word.style),
        leafy_word.left
    );
    assert_eq!(
        marker_text_before(&pages, "Branch").as_deref(),
        Some("\u{2022}")
    );
}

#[test]
fn lists_of_navigation_document_have_no_marker() {
    let pages = pages_of(NAVIGATION_DOCUMENT);
    for first_word in ["Kinds", "Places", "Inside", "Pictures"] {
        assert_eq!(marker_text_before(&pages, first_word), None, "{first_word}");
    }
}
