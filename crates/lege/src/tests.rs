#[path = "../../../tests/test_book.rs"]
mod test_book;

use std::sync::Arc;

use book::Book;
use content::ChapterIndex;
use laid_out_book::{FontFamiliesOfThePage, LaidOutBook, SettingsOfTheLayout, ThreadCount};
use layout::{CharacterWidths, LineHeights, PageSettings, Pixels};

use crate::gpui_measurer::WordWidths;
use crate::work_sharing;

const TEXT_SIZE: Pixels = Pixels(18.0);
const LARGER_TEXT_SIZE: Pixels = Pixels(30.0);
const WINDOW_HEIGHT: Pixels = Pixels(300.0);
const OTHER_WINDOW_HEIGHT: Pixels = Pixels(700.0);
const WINDOW_WIDER_THAN_COLUMN: Pixels = Pixels(1000.0);
const NO_WORKER: ThreadCount = ThreadCount(0);
const FOUR_WORKERS: ThreadCount = ThreadCount(4);

fn settings_with(window_height: Pixels, text_size: Pixels) -> SettingsOfTheLayout {
    SettingsOfTheLayout {
        page: PageSettings {
            window_width: WINDOW_WIDER_THAN_COLUMN,
            window_height,
            line_spacing: 1.5,
            vertical_margin: LineHeights(2.0),
        },
        text_size,
        column_width: CharacterWidths(66),
        fonts: FontFamiliesOfThePage {
            reading: "Literata".to_string(),
            code: "JetBrains Mono".to_string(),
        },
    }
}

fn opened_sharing(widths: &Arc<WordWidths>) -> LaidOutBook {
    let book = Book::open(&test_book::zipped("three-chapters")).unwrap();
    LaidOutBook::of(Arc::new(book), &work_sharing(widths.clone(), NO_WORKER))
}

fn lay_out_whole(book: &LaidOutBook, settings: SettingsOfTheLayout) {
    book.lay_out_for(settings);
    for chapter in 0..book.chapter_lengths().len() {
        book.pages_of(ChapterIndex(chapter)).unwrap();
    }
}

fn first_chapter_page_count(book: &LaidOutBook) -> usize {
    book.pages_of(ChapterIndex(0)).unwrap().len()
}

#[test]
fn window_change_measures_no_word_again() {
    let widths = Arc::new(WordWidths::default());
    let book = opened_sharing(&widths);
    lay_out_whole(&book, settings_with(WINDOW_HEIGHT, TEXT_SIZE));
    let page_count_before = first_chapter_page_count(&book);
    let width_count_before = widths.count();
    assert!(width_count_before > 0);
    lay_out_whole(&book, settings_with(OTHER_WINDOW_HEIGHT, TEXT_SIZE));
    assert_ne!(first_chapter_page_count(&book), page_count_before);
    assert_eq!(widths.count(), width_count_before);
}

#[test]
fn text_size_change_measures_words() {
    let widths = Arc::new(WordWidths::default());
    let book = opened_sharing(&widths);
    lay_out_whole(&book, settings_with(WINDOW_HEIGHT, TEXT_SIZE));
    let width_count_before = widths.count();
    lay_out_whole(&book, settings_with(WINDOW_HEIGHT, LARGER_TEXT_SIZE));
    assert!(widths.count() > width_count_before);
}

#[test]
fn each_font_measures_its_words_once() {
    let widths = Arc::new(WordWidths::default());
    let book = opened_sharing(&widths);
    let settings = settings_with(WINDOW_HEIGHT, TEXT_SIZE);
    lay_out_whole(&book, settings.clone());
    let first_font_width_count = widths.count();
    let mut settings_with_other_font = settings.clone();
    settings_with_other_font.fonts.reading = "IBM Plex Sans".to_string();
    lay_out_whole(&book, settings_with_other_font);
    let both_fonts_width_count = widths.count();
    assert!(both_fonts_width_count > first_font_width_count);
    lay_out_whole(&book, settings);
    assert_eq!(widths.count(), both_fonts_width_count);
}

#[test]
fn workers_share_widths_with_calling_thread() {
    let widths = Arc::new(WordWidths::default());
    let book = opened_sharing(&widths);
    lay_out_whole(&book, settings_with(WINDOW_HEIGHT, TEXT_SIZE));
    let width_count_before = widths.count();
    let book_with_workers = Book::open(&test_book::zipped("three-chapters")).unwrap();
    let book_with_workers = LaidOutBook::of(
        Arc::new(book_with_workers),
        &work_sharing(widths.clone(), FOUR_WORKERS),
    );
    lay_out_whole(&book_with_workers, settings_with(WINDOW_HEIGHT, TEXT_SIZE));
    assert_eq!(widths.count(), width_count_before);
}
