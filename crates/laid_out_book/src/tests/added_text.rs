use std::sync::Arc;

use content::{ChapterIndex, CharacterCount, Place};
use layout::pages::{Line, Page, Word};

use super::{BookOnOneThread, searched};
use crate::WordPoint;

const BOOK_WITH_ADDED_TEXT: &str = "added-text";
const LISTS: ChapterIndex = ChapterIndex(0);
const PLAY: ChapterIndex = ChapterIndex(1);
const LISTS_TEXT: &str = "Rope\nSail\nHarbour\nQuay\nLighthouse\nCrossing";
const PLAY_TEXT: &str = "CAPTAIN. Looks at the sea. We sail at dawn.\nMATE. Dawn is early for us, he says.\nMarlow 1902";

fn pages_of(book: &BookOnOneThread, chapter: ChapterIndex) -> Arc<[Page]> {
    book.laid_out_book.pages_of(chapter).unwrap()
}

fn lines_of(pages: &[Page]) -> impl Iterator<Item = &Line> {
    pages.iter().flat_map(|page| &page.lines)
}

fn is_text(word: &Word) -> bool {
    word.characters_in_chapter.is_some()
}

fn line_holding<'a>(pages: &'a [Page], text_word: &str) -> &'a Line {
    lines_of(pages)
        .find(|line| {
            line.words
                .iter()
                .any(|word| is_text(word) && word.text == text_word)
        })
        .unwrap_or_else(|| panic!("no line holds {text_word}"))
}

fn shown_line(pages: &[Page], text_word: &str) -> Vec<String> {
    line_holding(pages, text_word)
        .words
        .iter()
        .map(|word| match is_text(word) {
            true => word.text.clone(),
            false => format!("+{}", word.text),
        })
        .collect()
}

fn whole_chapter(chapter: ChapterIndex, text: &str) -> std::ops::Range<Place> {
    let place = |characters| Place {
        chapter,
        distance_from_chapter_start: CharacterCount(characters),
    };
    place(0)..place(text.chars().count())
}

#[test]
fn bullets_and_numbers_from_before_stand_before_their_items() {
    let book = BookOnOneThread::laid_out_whole(BOOK_WITH_ADDED_TEXT);
    let pages = pages_of(&book, LISTS);
    assert_eq!(shown_line(&pages, "Rope"), ["+\u{25aa}", "Rope"]);
    assert_eq!(shown_line(&pages, "Sail"), ["+\u{25aa}", "Sail"]);
    assert_eq!(shown_line(&pages, "Harbour"), ["+1.", "Harbour"]);
    assert_eq!(shown_line(&pages, "Quay"), ["+1.1.", "Quay"]);
    assert_eq!(shown_line(&pages, "Lighthouse"), ["+1.2.", "Lighthouse"]);
    assert_eq!(shown_line(&pages, "Crossing"), ["+2.", "Crossing"]);
}

#[test]
fn brackets_and_quotes_from_before_and_after_stand_around_their_words() {
    let book = BookOnOneThread::laid_out_whole(BOOK_WITH_ADDED_TEXT);
    let pages = pages_of(&book, PLAY);
    let direction = shown_line(&pages, "Looks").join(" ");
    assert!(
        direction.contains("+( Looks at the sea. +) We"),
        "{direction}"
    );
    let quotation = shown_line(&pages, "early").join(" ");
    assert!(
        quotation.contains("+\u{ab} Dawn is +\u{2039} early +\u{203a} for us +\u{bb} ,"),
        "{quotation}"
    );
    assert_eq!(shown_line(&pages, "Marlow"), ["Marlow", "+(", "1902", "+)"]);
}

#[test]
fn added_text_counts_no_character_of_place() {
    let book = BookOnOneThread::laid_out_whole(BOOK_WITH_ADDED_TEXT);
    let chapter_lengths = book.laid_out_book.chapter_lengths();
    let length = |text: &str| CharacterCount(text.replace('\n', "").chars().count());
    assert_eq!(chapter_lengths, [length(LISTS_TEXT), length(PLAY_TEXT)]);
}

#[test]
fn copy_leaves_added_text_out() {
    let book = BookOnOneThread::open(BOOK_WITH_ADDED_TEXT);
    let without_line_ends = |text: &str| text.replace('\n', "");
    assert_eq!(
        book.laid_out_book
            .text_between(&whole_chapter(LISTS, &without_line_ends(LISTS_TEXT))),
        LISTS_TEXT
    );
    assert_eq!(
        book.laid_out_book
            .text_between(&whole_chapter(PLAY, &without_line_ends(PLAY_TEXT))),
        PLAY_TEXT
    );
}

#[test]
fn search_finds_no_added_text_and_runs_through_it() {
    let book = BookOnOneThread::laid_out_whole(BOOK_WITH_ADDED_TEXT);
    let count = |text: &str| book.laid_out_book.matches_of(&searched(text)).count();
    for added in [
        "\u{25aa}", "1.1.", "(Looks", "sea.)", "\u{ab}", "\u{2039}", "(1902)",
    ] {
        assert_eq!(count(added), 0, "{added}");
    }
    for text in [
        "Looks at the sea. We",
        "Dawn is early for us,",
        "Marlow 1902",
    ] {
        assert_eq!(count(text), 1, "{text}");
    }
}

#[test]
fn cursor_never_stands_on_added_text() {
    let book = BookOnOneThread::laid_out_whole(BOOK_WITH_ADDED_TEXT);
    let pages = pages_of(&book, LISTS);
    let line = line_holding(&pages, "Harbour");
    let character_under = |word: &Word| {
        book.laid_out_book.character_under(&WordPoint {
            left: word.left,
            word: word.clone(),
        })
    };
    let number = line.words.iter().find(|word| !is_text(word)).unwrap();
    let text_word = line.words.iter().find(|word| is_text(word)).unwrap();
    assert_eq!(character_under(number), None);
    assert_eq!(
        character_under(text_word),
        Some(CharacterCount("RopeSail".len()))
    );
}
