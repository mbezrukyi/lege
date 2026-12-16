#[path = "../../../tests/test_book.rs"]
mod test_book;

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::thread;
use std::time::{Duration, Instant};

use book::Book;
use content::{AnchorName, Chapter, ChapterIndex, CharacterCount, Place};
use layout::{FixedWidthMeasurer, Measurer, PageSettings, Pixels, TextStyle};

use crate::held_chapters::{
    AskedChapter, ChapterToLayOut, ChapterToSearch, HeldChapters, LaidOutChapter, NotLaidOutYet,
    Piece,
};
use crate::search::Match;
use crate::{
    ChapterCount, Direction, EveryChapterIsEmpty, FontFamiliesOfThePage, LaidOutBook, Matches,
    NoSuchChapter, PageCount, PageOfTheBook, PointOfAWord, SearchedText, SettingsOfTheLayout,
    ThreadCount, WORDS_FOR_A_CHAPTER_THAT_CANNOT_BE_READ, WorkOfLaidOutBooks,
};

const TEXT_SIZE: Pixels = Pixels(18.0);
const LARGER_TEXT_SIZE: Pixels = Pixels(30.0);
const ONE_PAGE: PageCount = PageCount(1);
const WINDOW_WIDER_THAN_THE_COLUMN: Pixels = Pixels(1000.0);
const WINDOW_HEIGHT: Pixels = Pixels(300.0);
const OTHER_WINDOW_HEIGHT: Pixels = Pixels(700.0);
const NO_WORKER: ThreadCount = ThreadCount(0);
const ONE_WORKER: ThreadCount = ThreadCount(1);
const FOUR_WORKERS: ThreadCount = ThreadCount(4);

struct MeasurerThatCounts {
    widths_asked: Arc<AtomicUsize>,
}

impl Measurer for MeasurerThatCounts {
    fn width_of(&self, text: &str, style: TextStyle) -> Pixels {
        self.widths_asked.fetch_add(1, Ordering::Relaxed);
        FixedWidthMeasurer.width_of(text, style)
    }
}

struct BookOnOneThread {
    laid_out_book: LaidOutBook,
    widths_asked_of_the_measurer: Arc<AtomicUsize>,
    chapter_count: usize,
}

fn settings_in_a_wide_window(window_height: Pixels, text_size: Pixels) -> SettingsOfTheLayout {
    let mut settings = settings_with(text_size);
    settings.page.window_width = WINDOW_WIDER_THAN_THE_COLUMN;
    settings.page.window_height = window_height;
    settings
}

fn settings_with(text_size: Pixels) -> SettingsOfTheLayout {
    SettingsOfTheLayout {
        page: PageSettings {
            window_width: Pixels(500.0),
            window_height: Pixels(300.0),
            line_spacing: 1.5,
            vertical_margin_in_lines: 2.0,
        },
        text_size,
        column_width_in_characters: 66,
        fonts: FontFamiliesOfThePage {
            reading: "A Reading Font".to_string(),
            code: "A Code Font".to_string(),
        },
    }
}

fn start_of(chapter: usize) -> Place {
    Place {
        chapter: ChapterIndex(chapter),
        characters_from_chapter_start: CharacterCount(0),
    }
}

fn opened(test_book_name: &str) -> Arc<Book> {
    Arc::new(Book::open(&test_book::zipped(test_book_name)).unwrap())
}

fn work_with(
    measurer: impl Measurer + Clone + Send + Sync + 'static,
    threads: ThreadCount,
) -> WorkOfLaidOutBooks {
    WorkOfLaidOutBooks {
        measurers: Arc::new(move |_| Box::new(measurer.clone())),
        threads,
    }
}

impl BookOnOneThread {
    fn open(test_book_name: &str) -> BookOnOneThread {
        let book = opened(test_book_name);
        let widths_asked_of_the_measurer = Arc::new(AtomicUsize::new(0));
        let widths_asked = widths_asked_of_the_measurer.clone();
        let work = WorkOfLaidOutBooks {
            measurers: Arc::new(move |_| {
                Box::new(MeasurerThatCounts {
                    widths_asked: widths_asked.clone(),
                })
            }),
            threads: NO_WORKER,
        };
        BookOnOneThread {
            chapter_count: book.chapter_count(),
            laid_out_book: LaidOutBook::of(book, &work),
            widths_asked_of_the_measurer,
        }
    }

    fn laid_out_whole(test_book_name: &str) -> BookOnOneThread {
        let book = BookOnOneThread::open(test_book_name);
        book.lay_out_whole_for(settings_with(TEXT_SIZE));
        book
    }

    fn lay_out_whole_for(&self, settings: SettingsOfTheLayout) {
        self.laid_out_book.lay_out_for(settings);
        for chapter in 0..self.chapter_count {
            self.page_count_of(chapter);
        }
    }

    fn widths_asked_of_the_measurer(&self) -> usize {
        self.widths_asked_of_the_measurer.load(Ordering::Relaxed)
    }

    fn page_holding(&self, place: Place) -> PageOfTheBook {
        match self.laid_out_book.page_holding(place) {
            Ok(page) => page,
            Err(EveryChapterIsEmpty) => panic!("every chapter is empty"),
        }
    }

    fn is_laid_out(&self, chapter: usize) -> bool {
        self.laid_out_book
            .shared
            .held_chapters()
            .is_laid_out(ChapterIndex(chapter))
    }

    fn page_count_of(&self, chapter: usize) -> usize {
        match self.laid_out_book.pages_of(ChapterIndex(chapter)) {
            Ok(pages) => pages.len(),
            Err(NoSuchChapter) => panic!("the book has no such chapter"),
        }
    }

    fn place_one_page(&self, direction: Direction, place: Place) -> Place {
        self.laid_out_book
            .place_pages_away(place, ONE_PAGE, direction)
    }

    fn start_of_the_last_page_of(&self, chapter: usize) -> Place {
        let end_of_the_chapter = Place {
            chapter: ChapterIndex(chapter),
            characters_from_chapter_start: CharacterCount(usize::MAX),
        };
        let last_page = self.page_holding(end_of_the_chapter);
        Place {
            chapter: last_page.chapter,
            characters_from_chapter_start: last_page.characters.start,
        }
    }

    fn empty_chapter_between_two_that_show_something(&self) -> usize {
        (1..self.chapter_count - 1)
            .find(|chapter| {
                self.page_count_of(*chapter) == 0
                    && self.page_count_of(chapter - 1) > 0
                    && self.page_count_of(chapter + 1) > 0
            })
            .unwrap()
    }

    fn place_chapters_away(&self, place: Place, chapters: usize, direction: Direction) -> Place {
        self.laid_out_book
            .place_chapters_away(place, ChapterCount(chapters), direction)
    }

    fn place_of_anchor(&self, chapter: usize, name: &str) -> Option<Place> {
        self.laid_out_book
            .place_of_anchor(ChapterIndex(chapter), &AnchorName(name.to_string()))
    }
}

#[test]
fn page_of_place_is_laid_out_on_calling_thread() {
    let book = BookOnOneThread::open("three-chapters");
    book.laid_out_book.lay_out_for(settings_with(TEXT_SIZE));
    let page = book.page_holding(start_of(0));
    assert_eq!(page.chapter, ChapterIndex(0));
    assert_eq!(page.characters.start, CharacterCount(0));
    assert!(!page.page.lines.is_empty());
}

#[test]
fn answer_lays_out_only_chapter_it_needs() {
    let book = BookOnOneThread::open("three-chapters");
    book.laid_out_book.lay_out_for(settings_with(TEXT_SIZE));
    assert_eq!(book.page_holding(start_of(2)).chapter, ChapterIndex(2));
    assert!(book.is_laid_out(2));
    assert!(!book.is_laid_out(0));
    assert!(!book.is_laid_out(1));
}

#[test]
fn turn_past_last_page_of_chapter_lays_out_next_chapter() {
    let book = BookOnOneThread::open("three-chapters");
    book.laid_out_book.lay_out_for(settings_with(TEXT_SIZE));
    let last_page_of_the_first_chapter = book.start_of_the_last_page_of(0);
    assert!(!book.is_laid_out(1));
    assert_eq!(
        book.place_one_page(Direction::Forward, last_page_of_the_first_chapter),
        start_of(1)
    );
    assert_eq!(
        book.place_one_page(Direction::Back, start_of(1)),
        last_page_of_the_first_chapter
    );
}

#[test]
fn a_turn_passes_an_empty_chapter() {
    let book = BookOnOneThread::laid_out_whole("empty-chapters");
    let empty_chapter = book.empty_chapter_between_two_that_show_something();
    let last_page_before = book.start_of_the_last_page_of(empty_chapter - 1);
    assert_eq!(
        book.place_one_page(Direction::Forward, last_page_before),
        start_of(empty_chapter + 1)
    );
    assert_eq!(
        book.place_one_page(Direction::Back, start_of(empty_chapter + 1)),
        last_page_before
    );
}

#[test]
fn a_place_in_an_empty_chapter_is_on_the_first_page_of_the_next_chapter_that_shows_something() {
    let book = BookOnOneThread::laid_out_whole("empty-chapters");
    let empty_chapter = book.empty_chapter_between_two_that_show_something();
    let page = book.page_holding(start_of(empty_chapter));
    assert_eq!(page.chapter, ChapterIndex(empty_chapter + 1));
    assert_eq!(page.characters.start, CharacterCount(0));
}

#[test]
fn a_turn_stops_at_the_ends_of_the_book() {
    let book = BookOnOneThread::laid_out_whole("three-chapters");
    let first_page = book.page_holding(start_of(0));
    let start_of_the_book = Place {
        chapter: first_page.chapter,
        characters_from_chapter_start: first_page.characters.start,
    };
    assert_eq!(
        book.place_one_page(Direction::Back, start_of_the_book),
        start_of_the_book
    );
    let last_page = book.start_of_the_last_page_of(book.chapter_count - 1);
    assert_eq!(
        book.place_one_page(Direction::Forward, last_page),
        last_page
    );
    let far_more_pages_than_the_book_has = PageCount(10_000);
    assert_eq!(
        book.laid_out_book.place_pages_away(
            start_of_the_book,
            far_more_pages_than_the_book_has,
            Direction::Forward
        ),
        last_page
    );
}

#[test]
fn a_place_past_the_last_chapter_is_on_the_last_page_of_the_book() {
    let book = BookOnOneThread::laid_out_whole("three-chapters");
    let last_page = book.start_of_the_last_page_of(book.chapter_count - 1);
    let page = book.page_holding(start_of(book.chapter_count + 5));
    assert_eq!(page.chapter, last_page.chapter);
    assert_eq!(
        page.characters.start,
        last_page.characters_from_chapter_start
    );
}

#[test]
fn a_book_where_every_chapter_is_empty_has_no_page() {
    let book = BookOnOneThread::laid_out_whole("every-chapter-empty");
    assert!(matches!(
        book.laid_out_book.page_holding(start_of(0)),
        Err(EveryChapterIsEmpty)
    ));
}

#[test]
fn a_second_change_of_settings_replaces_the_first() {
    let book = BookOnOneThread::open("three-chapters");
    book.laid_out_book.lay_out_for(settings_with(TEXT_SIZE));
    book.page_holding(start_of(0));
    book.lay_out_whole_for(settings_with(LARGER_TEXT_SIZE));
    let book_laid_out_once = BookOnOneThread::open("three-chapters");
    book_laid_out_once.lay_out_whole_for(settings_with(LARGER_TEXT_SIZE));
    for chapter in 0..book.chapter_count {
        assert_eq!(
            book.page_count_of(chapter),
            book_laid_out_once.page_count_of(chapter)
        );
    }
    assert_eq!(
        book.page_holding(start_of(0)).page.lines,
        book_laid_out_once.page_holding(start_of(0)).page.lines
    );
    let book_of_the_first_settings = BookOnOneThread::laid_out_whole("three-chapters");
    assert_ne!(
        book.page_holding(start_of(0)).page.lines,
        book_of_the_first_settings
            .page_holding(start_of(0))
            .page
            .lines
    );
}

fn laid_out_by_hand(held_chapters: &mut HeldChapters) -> ChapterIndex {
    let Some(Piece::LayOut(to_lay_out)) = held_chapters.take_the_next_piece_of_work() else {
        panic!("no chapter is given out to lay out");
    };
    let chapter = to_lay_out.chapter;
    let held = held_chapters.hold(LaidOutChapter {
        chapter,
        number_of_the_settings: to_lay_out.number_of_the_settings,
        pages: Vec::new(),
    });
    assert!(held.is_ok());
    chapter
}

#[test]
fn worker_drops_old_pages_once_chapter_asked_for_is_given_out() {
    let mut held_chapters = HeldChapters::of_chapters(3);
    held_chapters.lay_out_for(settings_with(TEXT_SIZE));
    assert_eq!(laid_out_by_hand(&mut held_chapters), ChapterIndex(0));
    held_chapters.lay_out_for(settings_with(LARGER_TEXT_SIZE));
    assert!(matches!(
        held_chapters.take_the_next_piece_of_work(),
        Some(Piece::LayOut(ChapterToLayOut {
            chapter: ChapterIndex(0),
            ..
        }))
    ));
    assert!(matches!(
        held_chapters.take_the_next_piece_of_work(),
        Some(Piece::Drop(_))
    ));
}

fn does_it_come_true(mut is_it_true: impl FnMut() -> bool) -> bool {
    let asked_at = Instant::now();
    while asked_at.elapsed() < PATIENCE_FOR_A_WORKER {
        if is_it_true() {
            return true;
        }
        thread::sleep(TIME_BETWEEN_TWO_LOOKS);
    }
    false
}

#[test]
fn workers_end_when_book_is_dropped() {
    let laid_out_book = LaidOutBook::of(
        opened("three-chapters"),
        &work_with(FixedWidthMeasurer, FOUR_WORKERS),
    );
    laid_out_book.lay_out_for(settings_with(TEXT_SIZE));
    let shared = Arc::downgrade(&laid_out_book.shared);
    drop(laid_out_book);
    assert!(does_it_come_true(|| shared.upgrade().is_none()));
}

#[test]
fn a_chapter_past_the_end_of_the_book_is_no_chapter() {
    let book = BookOnOneThread::laid_out_whole("three-chapters");
    assert!(matches!(
        book.laid_out_book
            .pages_of(ChapterIndex(book.chapter_count)),
        Err(NoSuchChapter)
    ));
}

#[test]
fn a_change_of_the_window_asks_the_measurer_for_no_width() {
    let book = BookOnOneThread::open("three-chapters");
    book.lay_out_whole_for(settings_in_a_wide_window(WINDOW_HEIGHT, TEXT_SIZE));
    let page_count_before = book.page_count_of(0);
    let widths_asked_before = book.widths_asked_of_the_measurer();
    assert!(widths_asked_before > 0);
    book.lay_out_whole_for(settings_in_a_wide_window(OTHER_WINDOW_HEIGHT, TEXT_SIZE));
    assert_ne!(book.page_count_of(0), page_count_before);
    assert_eq!(book.widths_asked_of_the_measurer(), widths_asked_before);
}

#[test]
fn a_change_of_the_text_size_asks_the_measurer_for_widths() {
    let book = BookOnOneThread::open("three-chapters");
    book.lay_out_whole_for(settings_in_a_wide_window(WINDOW_HEIGHT, TEXT_SIZE));
    let widths_asked_before = book.widths_asked_of_the_measurer();
    book.lay_out_whole_for(settings_in_a_wide_window(WINDOW_HEIGHT, LARGER_TEXT_SIZE));
    assert!(book.widths_asked_of_the_measurer() > widths_asked_before);
}

#[test]
fn the_widths_of_a_text_size_are_forgotten_when_it_changes() {
    let book = BookOnOneThread::open("three-chapters");
    book.lay_out_whole_for(settings_in_a_wide_window(WINDOW_HEIGHT, TEXT_SIZE));
    book.lay_out_whole_for(settings_in_a_wide_window(WINDOW_HEIGHT, LARGER_TEXT_SIZE));
    let widths_asked_before = book.widths_asked_of_the_measurer();
    book.lay_out_whole_for(settings_in_a_wide_window(WINDOW_HEIGHT, TEXT_SIZE));
    assert!(book.widths_asked_of_the_measurer() > widths_asked_before);
}

#[test]
fn a_change_of_the_fonts_asks_the_measurer_for_widths() {
    let book = BookOnOneThread::open("three-chapters");
    let settings = settings_in_a_wide_window(WINDOW_HEIGHT, TEXT_SIZE);
    book.lay_out_whole_for(settings.clone());
    let widths_asked_before = book.widths_asked_of_the_measurer();
    let mut settings_with_another_font = settings;
    settings_with_another_font.fonts.reading = "Another Reading Font".to_string();
    book.lay_out_whole_for(settings_with_another_font);
    assert!(book.widths_asked_of_the_measurer() > widths_asked_before);
}

fn asked_for(chapter: usize) -> NotLaidOutYet {
    NotLaidOutYet {
        chapter: ChapterIndex(chapter),
    }
}

#[test]
fn no_other_chapter_is_given_out_to_lay_out_while_chapter_asked_for_is_in_work() {
    let chapter_count = 3;
    let mut held_chapters = HeldChapters::of_chapters(chapter_count);
    held_chapters.lay_out_for(settings_with(TEXT_SIZE));
    let AskedChapter::ToLayOut(given_out) = held_chapters.take_chapter_asked_for(asked_for(1))
    else {
        panic!("the chapter asked for is not given out");
    };
    assert_eq!(given_out.chapter, ChapterIndex(1));
    while let Some(piece) = held_chapters.take_the_next_piece_of_work() {
        assert!(!matches!(piece, Piece::LayOut(_)));
    }
}

#[test]
fn chapter_asked_for_while_in_work_is_awaited() {
    let mut held_chapters = HeldChapters::of_chapters(3);
    held_chapters.lay_out_for(settings_with(TEXT_SIZE));
    assert!(matches!(
        held_chapters.take_chapter_asked_for(asked_for(1)),
        AskedChapter::ToLayOut(_)
    ));
    assert!(matches!(
        held_chapters.take_chapter_asked_for(asked_for(1)),
        AskedChapter::InWork
    ));
}

#[test]
#[should_panic(expected = "before it is laid out for any settings")]
fn pages_asked_for_before_any_settings_are_a_mistake_of_the_caller() {
    let book = BookOnOneThread::open("three-chapters");
    book.page_holding(start_of(0));
}

const PATIENCE_FOR_A_WORKER: Duration = Duration::from_secs(5);
const TIME_BETWEEN_TWO_LOOKS: Duration = Duration::from_millis(1);
const TIME_A_WAITING_CALLER_IS_WATCHED: Duration = Duration::from_millis(50);

#[derive(Clone)]
struct MeasurerThatWaitsAtAGate {
    is_the_gate_open: Arc<AtomicBool>,
    workers_at_the_gate: Arc<AtomicUsize>,
}

impl MeasurerThatWaitsAtAGate {
    fn closed() -> MeasurerThatWaitsAtAGate {
        MeasurerThatWaitsAtAGate {
            is_the_gate_open: Arc::new(AtomicBool::new(false)),
            workers_at_the_gate: Arc::new(AtomicUsize::new(0)),
        }
    }

    fn open(&self) {
        self.is_the_gate_open.store(true, Ordering::SeqCst);
    }

    fn do_threads_reach_it(&self, thread_count: usize) -> bool {
        does_it_come_true(|| self.workers_at_the_gate.load(Ordering::SeqCst) == thread_count)
    }
}

impl Measurer for MeasurerThatWaitsAtAGate {
    fn width_of(&self, text: &str, style: TextStyle) -> Pixels {
        self.workers_at_the_gate.fetch_add(1, Ordering::SeqCst);
        while !self.is_the_gate_open.load(Ordering::SeqCst) {
            thread::sleep(TIME_BETWEEN_TWO_LOOKS);
        }
        self.workers_at_the_gate.fetch_sub(1, Ordering::SeqCst);
        FixedWidthMeasurer.width_of(text, style)
    }
}

#[test]
fn chapter_asked_for_while_worker_lays_out_another_is_laid_out_on_calling_thread() {
    let gate = MeasurerThatWaitsAtAGate::closed();
    let laid_out_book = LaidOutBook::of(
        opened("three-chapters"),
        &work_with(gate.clone(), ONE_WORKER),
    );
    laid_out_book.lay_out_for(settings_with(TEXT_SIZE));
    let is_the_first_chapter_in_work = gate.do_threads_reach_it(1);
    let (pages, is_the_chapter_asked_for_in_work) = thread::scope(|scope| {
        let asked = scope.spawn(|| laid_out_book.pages_of(ChapterIndex(2)));
        let is_in_work = gate.do_threads_reach_it(2);
        gate.open();
        (asked.join().unwrap(), is_in_work)
    });
    assert!(is_the_first_chapter_in_work);
    assert!(is_the_chapter_asked_for_in_work);
    assert!(!pages.unwrap().is_empty());
}

#[test]
fn answer_waits_for_worker_that_lays_out_its_chapter() {
    let gate = MeasurerThatWaitsAtAGate::closed();
    let laid_out_book = LaidOutBook::of(
        opened("three-chapters"),
        &work_with(gate.clone(), ONE_WORKER),
    );
    laid_out_book.lay_out_for(settings_with(TEXT_SIZE));
    let is_the_first_chapter_in_work = gate.do_threads_reach_it(1);
    let (pages, threads_at_the_gate_while_it_waits) = thread::scope(|scope| {
        let asked = scope.spawn(|| laid_out_book.pages_of(ChapterIndex(0)));
        thread::sleep(TIME_A_WAITING_CALLER_IS_WATCHED);
        let at_the_gate = gate.workers_at_the_gate.load(Ordering::SeqCst);
        let is_still_waiting = !asked.is_finished();
        gate.open();
        (asked.join().unwrap(), (at_the_gate, is_still_waiting))
    });
    assert!(is_the_first_chapter_in_work);
    assert_eq!(threads_at_the_gate_while_it_waits, (1, true));
    assert!(!pages.unwrap().is_empty());
}

const WIDTHS_ASKED_BEFORE_THE_LAYOUT_OF_A_CHAPTER: usize = 1;

struct MeasurerThatPanicsOnce {
    widths_asked: Arc<AtomicUsize>,
}

impl Measurer for MeasurerThatPanicsOnce {
    fn width_of(&self, text: &str, style: TextStyle) -> Pixels {
        let widths_asked_before = self.widths_asked.fetch_add(1, Ordering::Relaxed);
        assert_ne!(
            widths_asked_before, WIDTHS_ASKED_BEFORE_THE_LAYOUT_OF_A_CHAPTER,
            "the measurer of a test panics once"
        );
        FixedWidthMeasurer.width_of(text, style)
    }
}

#[test]
fn a_chapter_whose_layout_panics_shows_that_it_cannot_be_read_and_the_work_goes_on() {
    let book = opened("three-chapters");
    let chapter_count = book.chapter_count();
    let widths_asked = Arc::new(AtomicUsize::new(0));
    let work = WorkOfLaidOutBooks {
        measurers: Arc::new(move |_| {
            Box::new(MeasurerThatPanicsOnce {
                widths_asked: widths_asked.clone(),
            })
        }),
        threads: NO_WORKER,
    };
    let laid_out_book = LaidOutBook::of(book, &work);
    laid_out_book.lay_out_for(settings_with(TEXT_SIZE));
    let Ok(pages_of_the_first_chapter) = laid_out_book.pages_of(ChapterIndex(0)) else {
        panic!("the first chapter is not laid out");
    };
    let words_of_the_first_chapter: Vec<&str> = pages_of_the_first_chapter
        .iter()
        .flat_map(|page| &page.lines)
        .flat_map(|line| &line.words)
        .map(|word| word.text.as_str())
        .collect();
    assert_eq!(
        words_of_the_first_chapter.join(" "),
        WORDS_FOR_A_CHAPTER_THAT_CANNOT_BE_READ
    );
    for chapter in 1..chapter_count {
        let Ok(pages) = laid_out_book.pages_of(ChapterIndex(chapter)) else {
            panic!("a later chapter is not laid out");
        };
        assert!(!pages.is_empty());
    }
}

#[test]
fn the_place_some_chapters_away_is_the_start_of_that_chapter() {
    let book = BookOnOneThread::laid_out_whole("three-chapters");
    let last_page_of_the_first_chapter = book.start_of_the_last_page_of(0);
    assert_eq!(
        book.place_chapters_away(last_page_of_the_first_chapter, 2, Direction::Forward),
        start_of(2)
    );
    let last_page_of_the_last_chapter = book.start_of_the_last_page_of(2);
    assert_eq!(
        book.place_chapters_away(last_page_of_the_last_chapter, 1, Direction::Back),
        start_of(1)
    );
}

#[test]
fn chapters_away_count_only_the_chapters_that_show_something() {
    let book = BookOnOneThread::laid_out_whole("empty-chapters");
    let empty_chapter = book.empty_chapter_between_two_that_show_something();
    assert_eq!(
        book.place_chapters_away(start_of(empty_chapter - 1), 1, Direction::Forward),
        start_of(empty_chapter + 1)
    );
    assert_eq!(
        book.place_chapters_away(start_of(empty_chapter + 1), 1, Direction::Back),
        start_of(empty_chapter - 1)
    );
}

#[test]
fn chapters_away_stop_at_the_ends_of_the_book() {
    let book = BookOnOneThread::laid_out_whole("three-chapters");
    let more_chapters_than_the_book_has = 9;
    assert_eq!(
        book.place_chapters_away(
            start_of(0),
            more_chapters_than_the_book_has,
            Direction::Forward
        ),
        start_of(2)
    );
    let place_in_the_last_chapter = book.start_of_the_last_page_of(2);
    assert_eq!(
        book.place_chapters_away(place_in_the_last_chapter, 1, Direction::Forward),
        place_in_the_last_chapter
    );
    assert_eq!(
        book.place_chapters_away(start_of(0), 1, Direction::Back),
        start_of(0)
    );
}

#[test]
fn anchor_has_its_place_before_any_layout() {
    let book = BookOnOneThread::open("links");
    let Some(place) = book.place_of_anchor(1, "lighthouse") else {
        panic!("the anchor has no place");
    };
    assert_eq!(place.chapter, ChapterIndex(1));
    assert!(place.characters_from_chapter_start > CharacterCount(0));
}

#[test]
fn an_anchor_that_its_chapter_does_not_hold_has_no_place() {
    let book = BookOnOneThread::laid_out_whole("links");
    assert_eq!(book.place_of_anchor(1, "torn-note"), None);
}

#[test]
fn chapter_lengths_come_before_any_layout() {
    let book = BookOnOneThread::open("empty-chapters");
    let chapter_lengths = book.laid_out_book.chapter_lengths();
    assert_eq!(chapter_lengths.len(), book.chapter_count);
    book.lay_out_whole_for(settings_with(TEXT_SIZE));
    let empty_chapter = book.empty_chapter_between_two_that_show_something();
    assert_eq!(chapter_lengths[empty_chapter], CharacterCount(0));
    assert!(chapter_lengths[empty_chapter + 1] > CharacterCount(0));
}

#[test]
fn chapter_lengths_lay_out_no_chapter() {
    let book = BookOnOneThread::open("three-chapters");
    book.laid_out_book.lay_out_for(settings_with(TEXT_SIZE));
    book.laid_out_book.chapter_lengths();
    assert!((0..book.chapter_count).all(|chapter| !book.is_laid_out(chapter)));
}

fn place_in(chapter: usize, characters_from_chapter_start: usize) -> Place {
    Place {
        chapter: ChapterIndex(chapter),
        characters_from_chapter_start: CharacterCount(characters_from_chapter_start),
    }
}

#[test]
fn text_between_places_in_several_chapters_needs_no_layout() {
    let book = BookOnOneThread::open("three-chapters");
    let from_the_harbour_to_the_island = place_in(0, "The ".len())..place_in(2, "The".len());
    let text = book
        .laid_out_book
        .text_between(&from_the_harbour_to_the_island);
    assert!(text.starts_with("Harbour\nParagraph 1 of the harbour."));
    assert!(text.contains(".\nThe Crossing\n"));
    assert!(text.ends_with(".\nThe"));
}

#[test]
fn text_between_places_in_one_chapter() {
    let book = BookOnOneThread::open("three-chapters");
    let crossing = place_in(1, "The ".len())..place_in(1, "The Crossing".len());
    assert_eq!(book.laid_out_book.text_between(&crossing), "Crossing");
}

fn first_word_of(book: &BookOnOneThread) -> PointOfAWord {
    let word = book.page_holding(start_of(0)).page.lines[0].words[0].clone();
    PointOfAWord {
        left: word.left,
        word,
    }
}

fn end_of(point: &PointOfAWord) -> PointOfAWord {
    PointOfAWord {
        left: point.word.left + point.word.width,
        word: point.word.clone(),
    }
}

#[test]
fn character_under_point_is_measured_on_calling_thread() {
    let book = BookOnOneThread::open("three-chapters");
    book.laid_out_book.lay_out_for(settings_with(TEXT_SIZE));
    let start_of_the_word = first_word_of(&book);
    assert_eq!(
        book.laid_out_book.character_under(&start_of_the_word),
        Some(CharacterCount(0))
    );
    assert!(!book.is_laid_out(1));
}

#[test]
fn character_under_end_of_word_is_its_last_character() {
    let book = BookOnOneThread::laid_out_whole("three-chapters");
    let start_of_the_word = first_word_of(&book);
    let end_of_the_word = end_of(&start_of_the_word);
    let last_character = CharacterCount(start_of_the_word.word.text.chars().count() - 1);
    assert_eq!(
        book.laid_out_book.character_under(&end_of_the_word),
        Some(last_character)
    );
}

fn searched(text: &str) -> SearchedText {
    SearchedText::of(text).unwrap()
}

fn every_match(matches: &Matches) -> Vec<Match> {
    (0..matches.count())
        .map(|index| matches.at(index).unwrap().clone())
        .collect()
}

fn chapters_with_match(matches: &Matches) -> Vec<usize> {
    let mut chapters: Vec<usize> = every_match(matches)
        .iter()
        .map(|found| found.chapter.0)
        .collect();
    chapters.dedup();
    chapters
}

#[test]
fn search_finds_every_match_of_book_before_any_layout() {
    let book = BookOnOneThread::open("three-chapters");
    let matches = book.laid_out_book.matches_of(&searched("the"));
    assert_eq!(chapters_with_match(&matches), [0, 1, 2]);
    assert!(every_match(&matches).is_sorted_by_key(Match::place));
}

#[test]
fn text_that_book_does_not_hold_has_no_match() {
    let book = BookOnOneThread::laid_out_whole("three-chapters");
    let matches = book.laid_out_book.matches_of(&searched("Jabberwock"));
    assert_eq!(matches.count(), 0);
    assert_eq!(matches.first_from(start_of(0)), None);
}

const SEARCHED_TEXT: &str = "quay";
const MATCH_COUNT_OF_SEARCHED_TEXT: usize = 16;

fn match_in(chapter: usize) -> Match {
    Match {
        chapter: ChapterIndex(chapter),
        characters: CharacterCount(0)..CharacterCount(SEARCHED_TEXT.len()),
    }
}

fn chapter_given_out_to_search(held_chapters: &mut HeldChapters) -> ChapterToSearch {
    match held_chapters.take_the_next_piece_of_work() {
        Some(Piece::Search(to_search)) => to_search,
        Some(Piece::LayOut(_) | Piece::Drop(_) | Piece::Read(_)) | None => {
            panic!("no chapter is given out to search")
        }
    }
}

#[test]
fn worker_searches_chapters_and_then_reads_them_before_any_settings() {
    let mut held_chapters = HeldChapters::of_chapters(2);
    held_chapters.start_search(searched(SEARCHED_TEXT));
    for chapter in 0..2 {
        assert_eq!(
            chapter_given_out_to_search(&mut held_chapters).chapter,
            ChapterIndex(chapter)
        );
    }
    for chapter in 0..2 {
        assert!(matches!(
            held_chapters.take_the_next_piece_of_work(),
            Some(Piece::Read(read)) if read == ChapterIndex(chapter)
        ));
    }
    assert!(held_chapters.take_the_next_piece_of_work().is_none());
}

#[test]
fn workers_read_every_chapter_before_they_lay_out_rest() {
    let mut held_chapters = HeldChapters::of_chapters(3);
    held_chapters.lay_out_for(settings_with(TEXT_SIZE));
    assert_eq!(laid_out_by_hand(&mut held_chapters), ChapterIndex(0));
    for chapter in 1..3 {
        assert!(matches!(
            held_chapters.take_the_next_piece_of_work(),
            Some(Piece::Read(read)) if read == ChapterIndex(chapter)
        ));
    }
    assert!(matches!(
        held_chapters.take_the_next_piece_of_work(),
        Some(Piece::LayOut(_))
    ));
}

const NARROW_WINDOW_WIDTH: Pixels = Pixels(300.0);

fn settings_in_a_narrow_window() -> SettingsOfTheLayout {
    let mut settings = settings_with(TEXT_SIZE);
    settings.page.window_width = NARROW_WINDOW_WIDTH;
    settings
}

#[test]
fn a_layout_and_a_search_of_a_chapter_share_the_content_that_the_first_of_them_reads() {
    let mut held_chapters = HeldChapters::of_chapters(1);
    held_chapters.lay_out_for(settings_with(TEXT_SIZE));
    held_chapters.start_search(searched(SEARCHED_TEXT));
    let Some(Piece::LayOut(to_lay_out)) = held_chapters.take_the_next_piece_of_work() else {
        panic!("the chapter asked for is not given out");
    };
    let to_search = chapter_given_out_to_search(&mut held_chapters);
    let for_the_layout = held_chapters.content_of(to_lay_out.chapter).unwrap();
    let for_the_search = held_chapters.content_of(to_search.chapter).unwrap();
    let times_read = AtomicUsize::new(0);
    let read = || {
        times_read.fetch_add(1, Ordering::Relaxed);
        thread::sleep(TIME_BETWEEN_TWO_LOOKS);
        Some(Arc::new(Chapter::default()))
    };
    let (chapter_of_the_layout, chapter_of_the_search) = thread::scope(|scope| {
        let layout = scope.spawn(|| for_the_layout.get_or_init(read).clone().unwrap());
        let search = scope.spawn(|| for_the_search.get_or_init(read).clone().unwrap());
        (layout.join().unwrap(), search.join().unwrap())
    });
    assert_eq!(times_read.load(Ordering::Relaxed), 1);
    assert!(Arc::ptr_eq(&chapter_of_the_layout, &chapter_of_the_search));
}

#[test]
fn content_is_kept_through_every_change_of_settings() {
    let mut held_chapters = HeldChapters::of_chapters(1);
    held_chapters.lay_out_for(settings_with(TEXT_SIZE));
    let read = Arc::new(Chapter::default());
    held_chapters
        .content_of(ChapterIndex(0))
        .unwrap()
        .get_or_init(|| Some(read.clone()));
    let kept = |held_chapters: &HeldChapters| {
        held_chapters
            .content_of(ChapterIndex(0))
            .unwrap()
            .get()
            .cloned()
            .flatten()
            .is_some_and(|content| Arc::ptr_eq(&content, &read))
    };
    held_chapters.lay_out_for(settings_with(LARGER_TEXT_SIZE));
    assert!(kept(&held_chapters));
    held_chapters.lay_out_for(settings_in_a_narrow_window());
    assert!(kept(&held_chapters));
}

#[test]
fn a_place_shows_the_same_text_after_a_new_text_size_and_in_a_narrow_window() {
    let book = BookOnOneThread::laid_out_whole("css-short-list");
    let around_the_hidden_paragraph = place_in(0, 100)..place_in(0, 200);
    let text = || {
        book.laid_out_book
            .text_between(&around_the_hidden_paragraph)
    };
    let first_text = text();
    assert!(first_text.contains("A wide column shows"));
    book.lay_out_whole_for(settings_with(LARGER_TEXT_SIZE));
    assert_eq!(text(), first_text);
    book.lay_out_whole_for(settings_in_a_narrow_window());
    assert_eq!(text(), first_text);
}

#[test]
fn search_finds_same_matches_after_new_settings() {
    let book = BookOnOneThread::laid_out_whole("css-short-list");
    let pilot = searched("pilot");
    let first_matches = every_match(&book.laid_out_book.matches_of(&pilot));
    assert_eq!(first_matches.len(), 1);
    book.laid_out_book
        .lay_out_for(settings_in_a_narrow_window());
    assert_eq!(
        every_match(&book.laid_out_book.matches_of(&pilot)),
        first_matches
    );
}

#[test]
fn match_is_found_by_index_and_index_by_place() {
    let book = BookOnOneThread::laid_out_whole("three-chapters");
    let matches = book.laid_out_book.matches_of(&searched(SEARCHED_TEXT));
    assert_eq!(matches.count(), MATCH_COUNT_OF_SEARCHED_TEXT);
    for (index, found) in every_match(&matches).iter().enumerate() {
        assert_eq!(matches.index_of(found), Some(index));
        assert_eq!(matches.count_before(found.place()), index);
    }
    assert_eq!(matches.at(matches.count()), None);
    assert_eq!(matches.index_of(&match_in(0)), None);
    let after_the_book = start_of(book.chapter_count);
    assert_eq!(matches.count_before(after_the_book), matches.count());
}

#[test]
fn first_match_from_place_after_every_match_is_first_of_book() {
    let book = BookOnOneThread::laid_out_whole("three-chapters");
    let matches = book.laid_out_book.matches_of(&searched("island"));
    let end_of_last_chapter = Place {
        chapter: ChapterIndex(2),
        characters_from_chapter_start: CharacterCount(usize::MAX),
    };
    assert_eq!(matches.count(), 2);
    assert_eq!(matches.first_from(end_of_last_chapter), matches.at(0));
}

#[test]
fn search_on_worker_threads_finds_every_match_during_and_after_layout() {
    let laid_out_book = LaidOutBook::of(
        opened("three-chapters"),
        &work_with(FixedWidthMeasurer, FOUR_WORKERS),
    );
    let text = searched(SEARCHED_TEXT);
    laid_out_book.lay_out_for(settings_with(TEXT_SIZE));
    assert_eq!(
        laid_out_book.matches_of(&text).count(),
        MATCH_COUNT_OF_SEARCHED_TEXT
    );
    for chapter in 0..3 {
        assert!(laid_out_book.pages_of(ChapterIndex(chapter)).is_ok());
    }
    assert_eq!(
        laid_out_book.matches_of(&text).count(),
        MATCH_COUNT_OF_SEARCHED_TEXT
    );
}

#[test]
fn every_answer_comes_with_worker_threads() {
    let on_workers = LaidOutBook::of(
        opened("links"),
        &work_with(FixedWidthMeasurer, FOUR_WORKERS),
    );
    let on_one_thread = LaidOutBook::of(opened("links"), &work_with(FixedWidthMeasurer, NO_WORKER));
    let lighthouse = AnchorName("lighthouse".to_string());
    for book in [&on_workers, &on_one_thread] {
        book.lay_out_for(settings_with(TEXT_SIZE));
    }
    let answers = |book: &LaidOutBook| {
        let page = book.page_holding(start_of(1)).ok().map(|page| page.start());
        let turned = book.place_pages_away(start_of(0), PageCount(3), Direction::Forward);
        let chapters_away =
            book.place_chapters_away(start_of(0), ChapterCount(1), Direction::Forward);
        let anchor = book.place_of_anchor(ChapterIndex(1), &lighthouse);
        let text = book.text_between(&(place_in(0, 0)..place_in(1, 40)));
        (
            page,
            turned,
            chapters_away,
            anchor,
            text,
            book.chapter_lengths(),
        )
    };
    assert_eq!(answers(&on_workers), answers(&on_one_thread));
}
