use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use content::{ChapterIndex, CharacterCount, Place};
use layout::pages::Page;
use layout::{CharacterWidths, FixedWidthMeasurer, Pixels, Typeface};

use super::{
    BookOnOneThread, LARGER_TEXT_SIZE, NO_WORKER, TEXT_SIZE, resources_with, setup_with, start_of,
    text_in, text_right,
};
use crate::{BookPage, PageSetup, Resources, SharedPage, Specimen};

const BOOK: &str = "three-chapters";
const WIDEST: Pixels = Pixels(200.0);
const BUILT_IN_START: &str = "The keeper climbed";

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
    let specimen = book.laid_out_book.specimen_from(&second_page);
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
fn lines_of_code_stay_whole_at_every_text_size() {
    let book = BookOnOneThread::laid_out_whole(BOOK);
    let specimen = book
        .laid_out_book
        .specimen_from(&page_starting_at(start_of(0)));
    for text_size in [TEXT_SIZE, LARGER_TEXT_SIZE, Pixels(40.0)] {
        let page = specimen.code_laid_out_for(&PageSetup {
            column_width: CharacterWidths(20),
            ..setup_with(text_size)
        });
        assert_starts_at_top_left(&page);
        for (line, end) in page.lines.iter().zip(["{", "10;", "{"]) {
            assert!(text_in(line).ends_with(end), "{}", text_in(line));
        }
        let mut words = page.lines.iter().flat_map(|line| &line.words);
        assert!(words.all(|word| word.style.typeface == Typeface::CODE));
    }
}

fn typeface_of_code_near(book: &BookOnOneThread, chapter: usize) -> Typeface {
    let specimen = book
        .laid_out_book
        .specimen_from(&page_starting_at(start_of(chapter)));
    let page = specimen.code_laid_out_for(&setup_with(TEXT_SIZE));
    page.lines[0].words[0].style.typeface
}

#[test]
fn code_is_in_typeface_that_book_sets_for_code() {
    let book = BookOnOneThread::laid_out_whole("fonts-to-replace");
    let content = book.laid_out_book.shared.read(ChapterIndex(0)).unwrap();
    let usual = content.usual_code_typeface.unwrap();
    assert!(matches!(usual, Typeface::Listed(_)));
    assert_eq!(typeface_of_code_near(&book, 0), usual);
}

#[test]
fn code_is_in_typeface_of_nearest_chapter_with_code_among_those_read() {
    let book = BookOnOneThread::open("code-in-two-chapters");
    let read = |chapter| {
        let content = book.laid_out_book.shared.read(ChapterIndex(chapter));
        content.unwrap().usual_code_typeface
    };
    assert_eq!(read(0), None);
    assert_eq!(typeface_of_code_near(&book, 0), Typeface::CODE);
    let last = read(3).unwrap();
    assert_eq!(typeface_of_code_near(&book, 0), last);
    let second = read(1).unwrap();
    assert_ne!(second, last);
    assert_eq!(typeface_of_code_near(&book, 0), second);
    assert_eq!(typeface_of_code_near(&book, 3), last);
}

#[test]
fn chapter_with_no_text_shows_built_in_text() {
    let book = BookOnOneThread::open("svg-pictures");
    let text_from = |chapter| {
        let specimen = book
            .laid_out_book
            .specimen_from(&page_starting_at(start_of(chapter)));
        text_on(&specimen.laid_out_for(&setup_with(TEXT_SIZE), WIDEST))
    };
    assert!(!text_from(0).starts_with(BUILT_IN_START));
    assert!(text_from(2).starts_with(BUILT_IN_START));
    assert!(text_from(99).starts_with(BUILT_IN_START));
}

fn page_starting_at(place: Place) -> BookPage {
    let characters = place.distance_from_chapter_start..CharacterCount(usize::MAX);
    BookPage {
        chapter: place.chapter,
        next_page_start: characters.end,
        page: SharedPage::from(Page {
            characters: vec![characters],
            ..Page::default()
        }),
    }
}

fn picture_near(book: &BookOnOneThread, place: Place) -> Option<String> {
    let specimen = book.laid_out_book.specimen_from(&page_starting_at(place));
    let file = specimen.picture()?;
    file.href.0.rsplit('/').next().map(str::to_string)
}

fn picture_place(book: &BookOnOneThread, chapter: usize, number_in_chapter: usize) -> Place {
    let content = book.laid_out_book.shared.read(ChapterIndex(chapter));
    Place {
        chapter: ChapterIndex(chapter),
        distance_from_chapter_start: content.unwrap().pictures()[number_in_chapter]
            .distance_from_chapter_start,
    }
}

fn after(place: Place) -> Place {
    Place {
        distance_from_chapter_start: place.distance_from_chapter_start + CharacterCount(1),
        ..place
    }
}

#[test]
fn picture_is_next_one_from_place_and_else_last_one_before_it() {
    let book = BookOnOneThread::open("code-tables-pictures");
    let near = |place| picture_near(&book, place).unwrap();
    let lighthouse = picture_place(&book, 0, 0);
    let harbour = picture_place(&book, 0, 1);
    assert_eq!(near(start_of(0)), "lighthouse.png");
    assert_eq!(near(lighthouse), "lighthouse.png");
    assert_eq!(near(after(lighthouse)), "harbour.jpg");
    assert_eq!(near(after(harbour)), "harbour.jpg");
    assert_eq!(near(start_of(2)), "harbour.jpg");
    assert_eq!(near(start_of(99)), "harbour.jpg");
}

#[test]
fn picture_in_later_chapter_comes_before_one_in_earlier_chapter() {
    let book = BookOnOneThread::open("svg-pictures");
    let tide_table = picture_place(&book, 0, 1);
    assert_eq!(
        picture_near(&book, after(tide_table)),
        Some("buoy.svg".to_string())
    );
    assert_eq!(
        picture_near(&book, start_of(2)),
        Some("signal-flag.svg".to_string())
    );
}

#[test]
fn picture_on_page_comes_first_even_when_its_place_is_before_page_start() {
    let book = BookOnOneThread::laid_out_whole("code-tables-pictures");
    let lighthouse = picture_place(&book, 0, 0);
    let after_lighthouse = page_starting_at(after(lighthouse));
    let page_with_lighthouse = book.page_holding(lighthouse).page;
    let shown = BookPage {
        page: SharedPage::from(Page {
            characters: after_lighthouse.page.characters.clone(),
            ..Page::clone(&page_with_lighthouse)
        }),
        ..after_lighthouse
    };
    let specimen = book.laid_out_book.specimen_from(&shown);
    let first_on_page = page_with_lighthouse.pictures().next().unwrap();
    assert_eq!(
        specimen.picture().map(|file| &file.href),
        first_on_page.href()
    );
}

#[test]
fn small_sign_is_picture_only_when_book_has_no_large_one() {
    let book = BookOnOneThread::open("pictures-in-text");
    assert_eq!(
        picture_near(&book, start_of(0)),
        Some("harbour.png".to_string())
    );
    let book = BookOnOneThread::open("spanning-cells");
    assert!(picture_near(&book, start_of(0)).is_some());
}

#[test]
fn book_with_no_picture_and_built_in_specimen_have_none() {
    let book = BookOnOneThread::open(BOOK);
    assert_eq!(picture_near(&book, start_of(0)), None);
    let built_in = Specimen::built_in(&resources_with(FixedWidthMeasurer, NO_WORKER));
    assert_eq!(built_in.picture(), None);
}

#[test]
fn built_in_specimen_needs_no_book() {
    let specimen = Specimen::built_in(&resources_with(FixedWidthMeasurer, NO_WORKER));
    let page = specimen.laid_out_for(&setup_with(TEXT_SIZE), WIDEST);
    assert_starts_at_top_left(&page);
    assert!(text_on(&page).starts_with(BUILT_IN_START));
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
