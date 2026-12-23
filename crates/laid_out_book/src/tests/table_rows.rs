use content::ChapterIndex;
use layout::pages::{Line, Page};

use super::{BookOnOneThread, TEXT_SIZE, assert_near, setup_with};

const BOOK_WITH_TABLE_ROWS: &str = "table-rows";
const PLACES: ChapterIndex = ChapterIndex(0);
const BOARD: ChapterIndex = ChapterIndex(1);

fn page_and_line<'a>(pages: &'a [Page], word_text: &str) -> (usize, &'a Line) {
    pages
        .iter()
        .enumerate()
        .flat_map(|(index, page)| page.lines.iter().map(move |line| (index, line)))
        .find(|(_, line)| line.words.iter().any(|word| word.text == word_text))
        .unwrap_or_else(|| panic!("no word {word_text}"))
}

#[test]
fn each_cell_stands_where_stylesheet_or_valign_attribute_asks() {
    let book = BookOnOneThread::laid_out_whole(BOOK_WITH_TABLE_ROWS);
    let pages = book.laid_out_book.pages_of(PLACES).unwrap();
    let line_height = TEXT_SIZE * setup_with(TEXT_SIZE).dimensions.line_spacing;
    let row_top = page_and_line(&pages, "One").1.top;
    for (word_text, lines_above) in [("Gull", 0.0), ("Auk", 1.5), ("Tern", 3.0), ("Skua", 3.0)] {
        let (_, line) = page_and_line(&pages, word_text);
        assert_near(line.top, row_top + line_height * lines_above);
    }
    let (_, large_line) = page_and_line(&pages, "Rope");
    let (_, line_beside) = page_and_line(&pages, "Sail");
    assert!(line_beside.top > large_line.top);
    assert_near(line_beside.baseline, large_line.baseline);
}

#[test]
fn row_goes_to_next_page_with_its_tall_picture() {
    let book = BookOnOneThread::laid_out_whole(BOOK_WITH_TABLE_ROWS);
    let pages = book.laid_out_book.pages_of(BOARD).unwrap();
    assert_eq!(page_and_line(&pages, "Five").0, 0);
    assert_eq!(pages[0].pictures().count(), 0);
    assert_eq!(pages[1].pictures().count(), 1);
    assert_eq!(page_and_line(&pages, "Read").0, 1);
}
