use content::ChapterIndex;
use layout::pages::Page;
use layout::{LineSpacing, Pixels};

use super::{BookOnOneThread, TALL_WINDOW_HEIGHT, TEXT_SIZE, assert_near, line_with, setup_with};

const BOOK: &str = "line-heights";
const PARTS: ChapterIndex = ChapterIndex(1);
const BOOK_LINE_HEIGHT: f32 = 1.2;
const TITLE_SIZE: f32 = 1.5;
const FLOATED_LETTER_SIZE: f32 = 3.0;
const FLOATED_LETTER_LINE_HEIGHT: f32 = 0.8;
const PLAIN_LETTER_SIZE: f32 = 2.0;

fn page_with(line_spacing: LineSpacing) -> Page {
    let book = BookOnOneThread::open(BOOK);
    let mut setup = setup_with(TEXT_SIZE);
    setup.dimensions.window_height = TALL_WINDOW_HEIGHT;
    setup.dimensions.line_spacing = line_spacing;
    book.laid_out_book.lay_out_for(setup);
    book.laid_out_book.pages_of(PARTS).unwrap()[0].clone()
}

fn height_of(page: &Page, text: &str) -> Pixels {
    line_with(page, text).height
}

#[test]
fn line_heights_of_book_hold_until_user_picks_number() {
    let page = page_with(LineSpacing::WhereBookSetsNone(1.45));
    assert_near(height_of(&page, "Title"), TEXT_SIZE * TITLE_SIZE);
    assert_near(height_of(&page, "Pixels"), Pixels(24.0));
    assert_near(height_of(&page, "Unset"), TEXT_SIZE * 1.45);
    assert_near(
        height_of(&page, "rop letters"),
        TEXT_SIZE * BOOK_LINE_HEIGHT,
    );
}

#[test]
fn picked_number_stands_in_place_of_line_height_of_every_block() {
    for spacing in [1.0, 1.45, 2.0] {
        let page = page_with(LineSpacing::InEveryBook(spacing));
        assert_near(height_of(&page, "Title"), TEXT_SIZE * TITLE_SIZE * spacing);
        for text in ["Pixels", "Unset", "rop letters", "very other"] {
            assert_near(height_of(&page, text), TEXT_SIZE * spacing);
        }
    }
}

#[test]
fn note_number_with_no_line_height_pushes_no_lines_apart() {
    let page = page_with(LineSpacing::WhereBookSetsNone(1.45));
    assert_near(height_of(&page, "Noted"), Pixels(24.0));
    let page = page_with(LineSpacing::InEveryBook(1.0));
    assert_near(height_of(&page, "Noted"), TEXT_SIZE);
}

#[test]
fn part_of_line_keeps_line_height_that_book_gives_it_alone() {
    for line_spacing in [
        LineSpacing::WhereBookSetsNone(1.45),
        LineSpacing::InEveryBook(2.0),
    ] {
        let page = page_with(line_spacing);
        assert_near(height_of(&page, "Tall"), TEXT_SIZE * 3.0);
        assert_near(
            height_of(&page, "D"),
            TEXT_SIZE * FLOATED_LETTER_SIZE * FLOATED_LETTER_LINE_HEIGHT,
        );
    }
}

#[test]
fn part_of_line_with_no_line_height_takes_that_of_its_block() {
    let page = page_with(LineSpacing::WhereBookSetsNone(1.45));
    assert_near(height_of(&page, "Common"), TEXT_SIZE * BOOK_LINE_HEIGHT);
    let page = page_with(LineSpacing::InEveryBook(2.0));
    assert_near(height_of(&page, "Common"), TEXT_SIZE * 2.0);
}

#[test]
fn part_of_line_with_line_height_of_its_block_follows_picked_number() {
    let page = page_with(LineSpacing::InEveryBook(2.0));
    assert_near(height_of(&page, "E"), TEXT_SIZE * PLAIN_LETTER_SIZE * 2.0);
}
