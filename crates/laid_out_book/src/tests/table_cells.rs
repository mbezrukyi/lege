use std::sync::Arc;

use content::{ChapterIndex, CharacterCount, Place};
use layout::Pixels;
use layout::pages::{Line, Page, Picture, Word};

use super::{BookOnOneThread, LARGER_TEXT_SIZE, TEXT_SIZE, assert_near, setup_with, start_of};

const BOOK_WITH_TABLE_CELLS: &str = "table-cells";
const BLOCKS: ChapterIndex = ChapterIndex(0);
const PICTURES: ChapterIndex = ChapterIndex(1);
const SLASHES: ChapterIndex = ChapterIndex(2);
const PARAGRAPH_MARGIN: Pixels = TEXT_SIZE;
const SPACE_OF_HTML_BETWEEN_CELLS: Pixels = Pixels(2.0);
const PADDING_OF_HTML_IN_CELL: Pixels = Pixels(1.0);
const HARBOUR_BOARD: &str = "harbour-board.png";
const HARBOUR_BOARD_WIDTH: Pixels = Pixels(120.0);
const HARBOUR_BOARD_HEIGHT: Pixels = Pixels(60.0);
const COAST: &str = "coast.png";
const COAST_SHAPE: f32 = 90.0 / 1600.0;
const SIGN: &str = "sign.png";
const SIGN_SHAPE: f32 = 12.0 / 9.0;
const FIXED_WIDTH: Pixels = Pixels(90.0);

fn space_between_words_of_cells() -> Pixels {
    PADDING_OF_HTML_IN_CELL + SPACE_OF_HTML_BETWEEN_CELLS + PADDING_OF_HTML_IN_CELL
}

fn pages_at(text_size: Pixels, chapter: ChapterIndex) -> Arc<[Page]> {
    let book = BookOnOneThread::open(BOOK_WITH_TABLE_CELLS);
    book.lay_out_whole_for(setup_with(text_size));
    book.laid_out_book.pages_of(chapter).unwrap()
}

fn lines_of(pages: &[Page]) -> impl Iterator<Item = &Line> {
    pages.iter().flat_map(|page| &page.lines)
}

fn chapter_text_of(line: &Line) -> String {
    let words: Vec<&str> = line
        .words
        .iter()
        .filter(|word| word.characters_in_chapter.is_some())
        .map(|word| word.text.as_str())
        .collect();
    words.join(" ")
}

fn line_and_word<'a>(pages: &'a [Page], text: &str) -> (&'a Line, &'a Word) {
    lines_of(pages)
        .find_map(|line| {
            let word = line.words.iter().find(|word| word.text == text)?;
            Some((line, word))
        })
        .unwrap_or_else(|| panic!("no word {text}"))
}

fn left_of(pages: &[Page], text: &str) -> Pixels {
    line_and_word(pages, text).1.left
}

fn pictures_named<'a>(pages: &'a [Page], name: &str) -> Vec<&'a Picture> {
    pages
        .iter()
        .flat_map(|page| page.pictures())
        .filter(|picture| picture.href().is_some_and(|href| href.0.ends_with(name)))
        .collect()
}

#[test]
fn each_paragraph_list_item_and_line_break_in_cell_starts_line_of_its_own() {
    let pages = pages_at(TEXT_SIZE, BLOCKS);
    let lines: Vec<(String, f32)> = lines_of(&pages)
        .map(|line| (chapter_text_of(line), line.top.0))
        .collect();
    let line_height = TEXT_SIZE * setup_with(TEXT_SIZE).dimensions.line_spacing;
    let first_paragraph_top = line_and_word(&pages, "Lit").0.top;
    let last_paragraph_top = first_paragraph_top + line_height + PARAGRAPH_MARGIN;
    let row_middle = (first_paragraph_top + last_paragraph_top + line_height) / 2.0;
    let expected = [
        ("Lit at dusk.", first_paragraph_top),
        ("Out at dawn.", last_paragraph_top),
        ("Rope", row_middle - line_height),
        ("Sail", row_middle),
        ("Above", row_middle - line_height),
        ("Below", row_middle),
    ]
    .map(|(text, top)| (text.to_string(), top.0));
    assert_eq!(lines, expected);
}

#[test]
fn copy_gives_each_block_in_cell_line_of_its_own() {
    let book = BookOnOneThread::open(BOOK_WITH_TABLE_CELLS);
    let chapter_end = Place {
        chapter: BLOCKS,
        distance_from_chapter_start: CharacterCount(usize::MAX),
    };
    assert_eq!(
        book.laid_out_book
            .text_between(&(start_of(BLOCKS.0)..chapter_end)),
        "Lit at dusk.\nOut at dawn.\nRope\nSail\nAbove\nBelow"
    );
}

#[test]
fn picture_alone_in_cell_has_rows_of_its_own_with_caption_under_it() {
    let pages = pages_at(TEXT_SIZE, PICTURES);
    let board = pictures_named(&pages, HARBOUR_BOARD)[0];
    assert_eq!(
        (board.width, board.height),
        (HARBOUR_BOARD_WIDTH, HARBOUR_BOARD_HEIGHT)
    );
    let (caption_line, caption) = line_and_word(&pages, "Board.");
    assert_eq!(caption.left, board.left);
    assert!(caption_line.top >= board.top + board.height);
    assert_eq!(
        left_of(&pages, "Beside"),
        board.left + HARBOUR_BOARD_WIDTH + space_between_words_of_cells()
    );
}

#[test]
fn picture_as_wide_as_its_cell_shrinks_beside_text_and_keeps_its_shape() {
    let pages = pages_at(TEXT_SIZE, PICTURES);
    let coast = pictures_named(&pages, COAST)[0];
    assert_near(
        left_of(&pages, "Shrunk"),
        coast.left + coast.width + space_between_words_of_cells(),
    );
    assert!(coast.width > Pixels::ZERO);
    assert_near(coast.height, coast.width * COAST_SHAPE);
}

#[test]
fn signs_in_em_keep_their_size_in_every_table_column() {
    for text_size in [TEXT_SIZE, LARGER_TEXT_SIZE] {
        let pages = pages_at(text_size, PICTURES);
        let signs = pictures_named(&pages, SIGN);
        assert_eq!(signs.len(), 3);
        for sign in &signs {
            assert_near(sign.height, text_size);
            assert_near(sign.width, text_size / SIGN_SHAPE);
        }
        let mut lefts: Vec<f32> = signs.iter().map(|sign| sign.left.0).collect();
        lefts.sort_by(f32::total_cmp);
        assert!(lefts.is_sorted_by(|one, next| one < next), "{lefts:?}");
    }
}

#[test]
fn picture_in_block_or_inline_block_of_fixed_width_has_that_width_whatever_stands_beside() {
    let pages = pages_at(TEXT_SIZE, PICTURES);
    let coasts = pictures_named(&pages, COAST);
    for (coast, word_beside) in [(coasts[1], "Fixed"), (coasts[2], "Boxed")] {
        assert_near(coast.width, FIXED_WIDTH);
        assert_near(
            left_of(&pages, word_beside),
            coast.left + FIXED_WIDTH + space_between_words_of_cells(),
        );
    }
}

#[test]
fn no_line_breaks_between_slash_and_digit_or_other_slash() {
    let pages = pages_at(TEXT_SIZE, SLASHES);
    line_and_word(&pages, "2006/2007");
    let (paragraph_line, _) = line_and_word(&pages, "2006/2007.");
    assert_eq!(chapter_text_of(paragraph_line), "2006/2007.");
    let address_left = left_of(&pages, "log");
    let address: Vec<String> = lines_of(&pages)
        .filter(|line| line.words[0].left == address_left)
        .map(chapter_text_of)
        .collect();
    assert_eq!(
        address,
        ["https://harbour.exam-", "ple/lights/2006/07/", "log"]
    );
}
