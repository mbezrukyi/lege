use content::ChapterIndex;
use layout::Pixels;
use layout::pages::{Line, Page};

use super::BookOnOneThread;

const BOOK_WITH_REPEATED_HEADS: &str = "repeated-heads";
const TIDES: ChapterIndex = ChapterIndex(0);
const BOATS: ChapterIndex = ChapterIndex(1);

fn top_of(lines: &[Line], word_text: &str) -> Option<Pixels> {
    lines
        .iter()
        .find(|line| line.words.iter().any(|word| word.text == word_text))
        .map(|line| line.top)
}

fn pages_with(pages: &[Page], word_text: &str) -> Vec<usize> {
    indices_of(pages, |page| top_of(&page.lines, word_text).is_some())
}

fn pages_that_repeat(pages: &[Page], word_text: &str) -> Vec<usize> {
    indices_of(pages, |page| {
        top_of(&page.repeated_lines, word_text).is_some()
    })
}

fn indices_of(pages: &[Page], is_wanted: impl Fn(&Page) -> bool) -> Vec<usize> {
    (0..pages.len())
        .filter(|index| is_wanted(&pages[*index]))
        .collect()
}

#[test]
fn head_and_foot_stand_around_rows_on_each_page() {
    let book = BookOnOneThread::laid_out_whole(BOOK_WITH_REPEATED_HEADS);
    let pages = book.laid_out_book.pages_of(TIDES).unwrap();
    let pages_with_rows = pages_with(&pages, "Hour");
    let last_page = pages_with_rows.len() - 1;
    assert!(last_page > 2);
    assert_eq!(pages_with_rows, (0..=last_page).collect::<Vec<usize>>());
    assert_eq!(pages_with(&pages, "Water"), [0]);
    assert_eq!(pages_that_repeat(&pages, "Water"), pages_with_rows[1..]);
    assert_eq!(pages_with(&pages, "measured"), [last_page]);
    assert_eq!(
        pages_that_repeat(&pages, "measured"),
        pages_with_rows[..last_page]
    );
    for index in 1..last_page {
        let page = &pages[index];
        let head_top = top_of(&page.repeated_lines, "Water").unwrap();
        let foot_top = top_of(&page.repeated_lines, "measured").unwrap();
        for line in &page.lines {
            assert!(head_top < line.top && line.top < foot_top);
        }
    }
}

#[test]
fn element_that_stylesheet_shows_as_header_group_repeats() {
    let book = BookOnOneThread::laid_out_whole(BOOK_WITH_REPEATED_HEADS);
    let pages = book.laid_out_book.pages_of(BOATS).unwrap();
    let pages_with_rows = pages_with(&pages, "Berth");
    assert!(pages_with_rows.len() > 2);
    assert_eq!(pages_with(&pages, "Mooring"), [0]);
    assert_eq!(pages_that_repeat(&pages, "Mooring"), pages_with_rows[1..]);
}

#[test]
fn first_row_with_header_cells_outside_thead_shows_once() {
    let book = BookOnOneThread::laid_out_whole(BOOK_WITH_REPEATED_HEADS);
    let pages = book.laid_out_book.pages_of(BOATS).unwrap();
    assert!(pages_with(&pages, "Slip").len() > 2);
    assert_eq!(pages_with(&pages, "Slipway").len(), 1);
    assert_eq!(pages_that_repeat(&pages, "Slipway"), []);
}

#[test]
fn head_taller_than_page_quarter_shows_once() {
    let book = BookOnOneThread::laid_out_whole(BOOK_WITH_REPEATED_HEADS);
    let pages = book.laid_out_book.pages_of(BOATS).unwrap();
    assert!(pages_with(&pages, "Dock").len() > 2);
    assert_eq!(pages_with(&pages, "Drydock").len(), 1);
    assert_eq!(pages_that_repeat(&pages, "Drydock"), []);
}
