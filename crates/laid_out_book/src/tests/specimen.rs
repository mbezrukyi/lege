use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use layout::pages::Page;
use layout::{FixedWidthMeasurer, Pixels};

use super::{
    BookOnOneThread, LARGER_TEXT_SIZE, NO_WORKER, TEXT_SIZE, resources_with, setup_with, start_of,
    text_in, text_right,
};
use crate::{Resources, Specimen};

const BOOK: &str = "three-chapters";
const WIDEST: Pixels = Pixels(200.0);

fn text_on(page: &Page) -> String {
    let lines: Vec<String> = page.lines.iter().map(text_in).collect();
    lines.join(" ")
}

fn assert_starts_at_top_left(page: &Page) {
    let first_line = &page.lines[0];
    assert_eq!(first_line.top, Pixels::ZERO);
    assert_eq!(first_line.words[0].left, Pixels::ZERO);
}

#[test]
fn specimen_of_book_starts_at_its_place_and_stays_within_its_width() {
    let book = BookOnOneThread::laid_out_whole(BOOK);
    let second_page = book.page_holding(book.last_page_start_of(1));
    let specimen = book
        .laid_out_book
        .specimen_from(second_page.start())
        .unwrap();
    for text_size in [TEXT_SIZE, LARGER_TEXT_SIZE] {
        let page = specimen.laid_out_for(&setup_with(text_size), WIDEST);
        assert_starts_at_top_left(&page);
        let first_word = &second_page.page.lines[0].words[0].text;
        assert!(text_on(&page).starts_with(first_word.as_str()));
        assert!(page.lines.iter().all(|line| text_right(line) <= WIDEST));
        assert!(
            page.lines
                .iter()
                .any(|line| line.words[0].style.size == text_size)
        );
    }
}

#[test]
fn chapter_with_no_text_gives_no_specimen() {
    let book = BookOnOneThread::open("svg-pictures");
    assert!(book.laid_out_book.specimen_from(start_of(0)).is_some());
    assert!(book.laid_out_book.specimen_from(start_of(2)).is_none());
    assert!(book.laid_out_book.specimen_from(start_of(99)).is_none());
}

#[test]
fn built_in_specimen_needs_no_book() {
    let specimen = Specimen::built_in(&resources_with(FixedWidthMeasurer, NO_WORKER));
    let page = specimen.laid_out_for(&setup_with(TEXT_SIZE), WIDEST);
    assert_starts_at_top_left(&page);
    assert!(text_on(&page).starts_with("The keeper climbed"));
}

#[test]
fn specimen_is_empty_after_mistake_in_measurer_and_comes_back() {
    let is_broken = Arc::new(AtomicBool::new(true));
    let is_broken_now = is_broken.clone();
    let specimen = Specimen::built_in(&Resources {
        measurer_maker: Arc::new(move |_, _| {
            assert!(!is_broken_now.load(Ordering::Relaxed), "a broken measurer");
            Box::new(FixedWidthMeasurer)
        }),
        threads: NO_WORKER,
    });
    let setup = setup_with(TEXT_SIZE);
    assert!(specimen.laid_out_for(&setup, WIDEST).lines.is_empty());
    assert_eq!(specimen.text_area_for(&setup), None);
    is_broken.store(false, Ordering::Relaxed);
    assert!(!specimen.laid_out_for(&setup, WIDEST).lines.is_empty());
}

#[test]
fn window_page_fills_text_area_of_window() {
    let specimen = Specimen::built_in(&resources_with(FixedWidthMeasurer, NO_WORKER));
    let setup = setup_with(TEXT_SIZE);
    let page = specimen.window_page_for(&setup);
    let text_area = specimen.text_area_for(&setup).unwrap();
    let last_line = page.lines.last().unwrap();
    assert_eq!(page.lines[0].top, text_area.heights.start);
    assert_eq!(page.lines[0].words[0].left, text_area.sides.start);
    assert!(last_line.top + last_line.height <= text_area.heights.end);
    assert!(
        page.lines
            .iter()
            .all(|line| text_right(line) <= text_area.sides.end)
    );
    let window_width = setup.dimensions.window_width;
    assert_eq!(text_area.sides.start, window_width - text_area.sides.end);
}
