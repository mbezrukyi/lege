use content::{ChapterIndex, CharacterCount, Place};
use layout::pages::{Line, LineKind, Word};
use layout::{Pixels, TextDirection};

use super::{
    BookOnOneThread, TEXT_SIZE, assert_near, column_left, column_right, setup_with, start_of,
};

const BOOK_WITH_TEXT_DIRECTION: &str = "text-direction";
const PARAGRAPHS: ChapterIndex = ChapterIndex(0);
const WORDS: ChapterIndex = ChapterIndex(1);
const LISTS: ChapterIndex = ChapterIndex(2);
const TABLES: ChapterIndex = ChapterIndex(3);
const HARBOUR: &str = "נמל";
const HARBOUR_AND_COMMA: &str = "נמל,";
const HARBOUR_AND_COLON: &str = "נמל:";
const SEA: &str = "ים";
const SEA_AND_FULL_STOP: &str = "ים.";
const SHIP: &str = "ספינה";
const ANCHOR: &str = "עוגן";
const LIGHTHOUSE: &str = "מגדלור";
const WIND: &str = "רוח";
const ROPE: &str = "חבל";
const SAIL: &str = "מפרש";
const FISH_AND_COMMA: &str = "דג,";
const BOAT: &str = "סירה";
const LIST_INSET: Pixels = Pixels(40.0);
const BLOCK_QUOTE_MARGIN: Pixels = Pixels(40.0);
const SPACE_WIDTH: Pixels = Pixels(9.0);
const HTML_SPACE_BETWEEN_CELLS: Pixels = Pixels(2.0);
const HTML_CELL_PADDING: Pixels = Pixels(1.0);

fn lines_of(chapter: ChapterIndex) -> Vec<Line> {
    let book = BookOnOneThread::laid_out_whole(BOOK_WITH_TEXT_DIRECTION);
    let pages = book.laid_out_book.pages_of(chapter).unwrap();
    pages.iter().flat_map(|page| page.lines.clone()).collect()
}

fn paragraph_lines(chapter: ChapterIndex, anchor_name: &str) -> Vec<Line> {
    let book = BookOnOneThread::laid_out_whole(BOOK_WITH_TEXT_DIRECTION);
    let start = book.anchor_place(chapter.0, anchor_name).unwrap();
    let mut lines = lines_of(chapter)
        .into_iter()
        .skip_while(|line| line.start < start.distance_from_chapter_start);
    let first = lines.next();
    first
        .into_iter()
        .chain(lines.take_while(|line| line.kind == LineKind::Wrapped))
        .collect()
}

fn paragraph_line(chapter: ChapterIndex, anchor_name: &str) -> Line {
    paragraph_lines(chapter, anchor_name).remove(0)
}

fn texts_from_left(line: &Line) -> Vec<&str> {
    assert!(line.words.is_sorted_by(|one, next| one.left < next.left));
    line.words.iter().map(|word| word.text.as_str()).collect()
}

fn left_of(line: &Line) -> Pixels {
    line.words[0].left
}

fn right_of(line: &Line) -> Pixels {
    let last = line.words.last().unwrap();
    last.left + last.width
}

fn line_and_word<'a>(lines: &'a [Line], text: &str) -> (&'a Line, &'a Word) {
    lines
        .iter()
        .find_map(|line| Some((line, line.words.iter().find(|word| word.text == text)?)))
        .unwrap_or_else(|| panic!("no word {text}"))
}

fn edges_of(lines: &[Line], text: &str) -> (Pixels, Pixels) {
    let word = line_and_word(lines, text).1;
    (word.left, word.left + word.width)
}

#[test]
fn hebrew_paragraph_with_dir_starts_at_right_with_its_indent() {
    let lines = paragraph_lines(PARAGRAPHS, "set");
    let (first, after_first) = lines.split_first().unwrap();
    assert_near(right_of(first), column_right() - TEXT_SIZE * 2.0);
    assert_eq!(texts_from_left(first).last(), Some(&HARBOUR));
    assert!(!after_first.is_empty());
    for line in after_first {
        assert_near(right_of(line), column_right());
    }
    assert_eq!(
        texts_from_left(lines.last().unwrap())[..3],
        [".", "1633", FISH_AND_COMMA]
    );
}

#[test]
fn hebrew_paragraph_without_dir_starts_at_left() {
    let line = paragraph_line(PARAGRAPHS, "unset");
    assert_eq!(texts_from_left(&line), [SEA, HARBOUR_AND_COMMA, "."]);
    assert_near(left_of(&line), column_left());
}

#[test]
fn first_letter_decides_under_dir_auto() {
    let hebrew = paragraph_line(PARAGRAPHS, "auto-hebrew");
    assert_eq!(
        texts_from_left(&hebrew),
        [".", "harbour", HARBOUR, ",", "1633"]
    );
    assert_near(right_of(&hebrew), column_right());
    let english = paragraph_line(PARAGRAPHS, "auto-english");
    assert_eq!(
        texts_from_left(&english),
        ["1633,", "harbour", HARBOUR, "."]
    );
    assert_near(left_of(&english), column_left());
}

#[test]
fn direction_in_stylesheet_counts_and_wins_over_dir() {
    let from_right = paragraph_line(PARAGRAPHS, "stylesheet");
    assert_eq!(texts_from_left(&from_right), [".", "Harbour", "lights"]);
    assert_near(right_of(&from_right), column_right());
    let from_left = paragraph_line(PARAGRAPHS, "stylesheet-over-dir");
    assert_eq!(texts_from_left(&from_left), ["Harbour", "lights."]);
    assert_near(left_of(&from_left), column_left());
}

#[test]
fn quote_runs_as_nearest_element_with_dir() {
    let line = paragraph_line(PARAGRAPHS, "inherited");
    assert_eq!(texts_from_left(&line), [SEA_AND_FULL_STOP, HARBOUR]);
    assert_near(right_of(&line), column_right() - BLOCK_QUOTE_MARGIN);
}

#[test]
fn text_align_left_is_page_side_in_paragraph_from_right_to_left() {
    let line = paragraph_line(PARAGRAPHS, "at-left");
    assert_eq!(texts_from_left(&line), [SEA_AND_FULL_STOP, HARBOUR]);
    assert_near(left_of(&line), column_left());
}

#[test]
fn comma_after_hebrew_word_stands_at_its_right_in_english_line() {
    let line = paragraph_line(WORDS, "comma");
    assert_eq!(
        texts_from_left(&line),
        ["The", "harbour,", HARBOUR, ",", "lay", "quiet."]
    );
    let [_, _, harbour, comma, lay, _] = &line.words[..] else {
        panic!("the line has {} words", line.words.len());
    };
    assert_eq!(harbour.style.text_direction, TextDirection::RightToLeft);
    assert_eq!(comma.style.text_direction, TextDirection::LeftToRight);
    assert_near(comma.left, harbour.left + harbour.width);
    assert_near(lay.left, comma.left + comma.width + SPACE_WIDTH);
}

#[test]
fn bdi_keeps_hebrew_name_apart_from_number_after_it() {
    let beside_name = paragraph_line(WORDS, "number-after-name");
    assert_eq!(
        texts_from_left(&beside_name),
        ["Harbour", "3", HARBOUR_AND_COLON, "boats."]
    );
    let beside_bdi = paragraph_line(WORDS, "number-after-bdi");
    assert_eq!(
        texts_from_left(&beside_bdi),
        ["Harbour", HARBOUR, ":", "3", "boats."]
    );
}

#[test]
fn dir_on_few_words_gives_them_order_among_themselves() {
    let line = paragraph_line(WORDS, "dir-on-words");
    assert_eq!(
        texts_from_left(&line),
        ["Boats", HARBOUR, ",", "Seal", "sail."]
    );
}

#[test]
fn bdo_and_override_in_stylesheet_turn_every_letter() {
    for anchor_name in ["bdo", "override-in-stylesheet"] {
        let line = paragraph_line(WORDS, anchor_name);
        assert_eq!(texts_from_left(&line), ["Knots", "sail", "rope", "hold."]);
        let directions: Vec<TextDirection> = line
            .words
            .iter()
            .map(|word| word.style.text_direction)
            .collect();
        assert_eq!(
            directions,
            [
                TextDirection::LeftToRight,
                TextDirection::RightToLeft,
                TextDirection::RightToLeft,
                TextDirection::LeftToRight,
            ]
        );
    }
}

#[test]
fn list_from_right_to_left_has_inset_and_marker_at_right() {
    let lines = lines_of(LISTS);
    let [first, second, nested, from_left] = &lines[..] else {
        panic!("the lists have {} lines", lines.len());
    };
    assert_eq!(texts_from_left(first), [SEA, HARBOUR, ".", "1"]);
    assert_eq!(texts_from_left(second), [ANCHOR, SHIP, ".", "2"]);
    assert_eq!(texts_from_left(nested), [WIND, LIGHTHOUSE, "\u{25E6}"]);
    for (line, inset) in [
        (first, LIST_INSET),
        (second, LIST_INSET),
        (nested, LIST_INSET * 2.0),
    ] {
        let first_word = &line.words[1];
        let marker = &line.words[2];
        assert_near(first_word.left + first_word.width, column_right() - inset);
        assert_near(marker.left, column_right() - inset + SPACE_WIDTH);
    }
    assert_eq!(texts_from_left(from_left), ["1.", SAIL, ROPE]);
    assert_near(from_left.words[1].left, column_left() + LIST_INSET);
}

#[test]
fn table_from_right_to_left_has_first_table_column_at_right() {
    let lines = lines_of(TABLES);
    let (harbour_left, harbour_right) = edges_of(&lines, HARBOUR);
    let (_, ship_right) = edges_of(&lines, SHIP);
    assert!(ship_right < harbour_left);
    assert_near(edges_of(&lines, SEA).1, harbour_right);
    let (year_line, _) = line_and_word(&lines, "1633");
    assert_eq!(texts_from_left(year_line), [".", "1633"]);
    assert_near(right_of(year_line), ship_right);
    let (rope_left, _) = edges_of(&lines, "Rope");
    let (_, sail_right) = edges_of(&lines, "Sail");
    assert!(sail_right < rope_left);
}

#[test]
fn table_stands_where_block_around_it_starts() {
    let lines = lines_of(TABLES);
    let cell_edge = HTML_SPACE_BETWEEN_CELLS + HTML_CELL_PADDING;
    assert_near(edges_of(&lines, SHIP).0, column_left() + cell_edge);
    assert_near(edges_of(&lines, ANCHOR).1, column_right() - cell_edge);
    assert!(edges_of(&lines, WIND).1 < edges_of(&lines, ANCHOR).0);
}

#[test]
fn hebrew_word_stays_in_its_table_column_in_english_table() {
    let lines = lines_of(TABLES);
    assert_near(edges_of(&lines, BOAT).0, edges_of(&lines, "Lighthouse").0);
}

#[test]
fn copy_follows_reading_order() {
    let book = BookOnOneThread::open(BOOK_WITH_TEXT_DIRECTION);
    book.laid_out_book.lay_out_for(setup_with(TEXT_SIZE));
    let chapter_end = Place {
        chapter: WORDS,
        distance_from_chapter_start: CharacterCount(usize::MAX),
    };
    assert_eq!(
        book.laid_out_book
            .text_between(&(start_of(WORDS.0)..chapter_end))
            .lines()
            .collect::<Vec<&str>>(),
        [
            format!("The harbour, {HARBOUR}, lay quiet."),
            format!("Harbour {HARBOUR}: 3 boats."),
            format!("Harbour {HARBOUR}: 3 boats."),
            format!("Boats Seal, {HARBOUR} sail."),
            "Knots rope sail hold.".to_string(),
            "Knots rope sail hold.".to_string(),
        ]
    );
}
