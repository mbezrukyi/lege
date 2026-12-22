use content::ChapterIndex;
use layout::Pixels;
use layout::pages::{Line, Page};

use super::{BookOnOneThread, TEXT_SIZE, assert_near, setup_with};

const BOOK_WITH_SPANNING_CELLS: &str = "spanning-cells";
const WINDS: ChapterIndex = ChapterIndex(0);
const NIGHTS: ChapterIndex = ChapterIndex(1);
const TALL_WINDOW_HEIGHT: Pixels = Pixels(700.0);

fn winds_page() -> Page {
    let mut setup = setup_with(TEXT_SIZE);
    setup.dimensions.window_height = TALL_WINDOW_HEIGHT;
    let book = BookOnOneThread::open(BOOK_WITH_SPANNING_CELLS);
    book.lay_out_whole_for(setup);
    let pages = book.laid_out_book.pages_of(WINDS).unwrap();
    assert_eq!(pages.len(), 1);
    pages[0].clone()
}

fn line_with<'a>(page: &'a Page, word_text: &str) -> &'a Line {
    page.lines
        .iter()
        .find(|line| line.words.iter().any(|word| word.text == word_text))
        .unwrap_or_else(|| panic!("no word {word_text}"))
}

fn middle_of(line: &Line) -> Pixels {
    let (first, last) = (&line.words[0], &line.words[line.words.len() - 1]);
    (first.left + last.left + last.width) / 2.0
}

#[test]
fn title_over_several_table_columns_and_those_below_it_stand_over_their_cells() {
    let page = winds_page();
    let arrow_middles: Vec<Pixels> = page
        .pictures()
        .map(|arrow| arrow.left + arrow.width / 2.0)
        .collect();
    let (dawn, dusk) = (arrow_middles[0], arrow_middles[1]);
    assert_near(middle_of(line_with(&page, "dawn")), dawn);
    assert_near(middle_of(line_with(&page, "dusk")), dusk);
    let wind = middle_of(line_with(&page, "Wind"));
    assert!(dawn < wind && wind < dusk);
    assert_near(wind, middle_of(line_with(&page, "Calm")));
}

#[test]
fn cell_stands_where_book_asks_in_all_rows_it_spans() {
    let page = winds_page();
    for (spanning_word, word_beside) in [("Gull", "One"), ("Auk", "Two"), ("Tern", "Three")] {
        assert_near(
            line_with(&page, spanning_word).top,
            line_with(&page, word_beside).top,
        );
    }
}

#[test]
fn cell_longer_than_page_goes_on_from_page_to_page_beside_its_rows() {
    let book = BookOnOneThread::laid_out_whole(BOOK_WITH_SPANNING_CELLS);
    let pages = book.laid_out_book.pages_of(NIGHTS).unwrap();
    let nights: Vec<&str> = pages
        .iter()
        .flat_map(|page| &page.lines)
        .filter(|line| line.words[0].text == "Night")
        .map(|line| line.words[1].text.as_str())
        .collect();
    let every_night: Vec<String> = (1..=30).map(|night| format!("{night}.")).collect();
    assert_eq!(nights, every_night);
    let after_table = &pages[pages.len() - 1];
    assert!(
        after_table
            .lines
            .iter()
            .any(|line| line.words[0].text == "Nobody")
    );
}
