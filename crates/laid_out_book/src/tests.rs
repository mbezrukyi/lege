#[path = "../../../tests/test_book.rs"]
mod test_book;

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::thread;
use std::time::{Duration, Instant};

use book::Book;
use content::{AnchorName, Chapter, ChapterIndex, CharacterCount, Column, Place};
use layout::{FixedWidthMeasurer, Measurer, PageSettings, Pixels, TextStyle};

use crate::held_chapters::{
    ChapterToSearch, CharacterFound, HeldChapters, Holding, Piece, SearchedChapter,
};
use crate::search::{Match, MatchesOfTheSearch};
use crate::{
    Answer, ByHand, ChapterCount, Direction, EveryChapterIsEmpty, FontFamiliesOfThePage,
    LaidOutBook, MatchesSoFar, NoSuchChapter, PageCount, PageOfTheBook, PieceOfWork, PointOfAWord,
    SearchedText, SettingsOfTheLayout, Signal, Threads, WORDS_FOR_A_CHAPTER_THAT_CANNOT_BE_READ,
    WorkOfLaidOutBooks,
};

const TEXT_SIZE: Pixels = Pixels(18.0);
const LARGER_TEXT_SIZE: Pixels = Pixels(30.0);
const ONE_PAGE: PageCount = PageCount(1);
const WINDOW_WIDER_THAN_THE_COLUMN: Pixels = Pixels(1000.0);
const WINDOW_HEIGHT: Pixels = Pixels(300.0);
const OTHER_WINDOW_HEIGHT: Pixels = Pixels(700.0);

struct MeasurerThatCounts {
    widths_asked: Arc<AtomicUsize>,
}

impl Measurer for MeasurerThatCounts {
    fn width_of(&self, text: &str, style: TextStyle) -> Pixels {
        self.widths_asked.fetch_add(1, Ordering::Relaxed);
        FixedWidthMeasurer.width_of(text, style)
    }
}

struct BookByHand {
    laid_out_book: LaidOutBook,
    by_hand: Arc<ByHand>,
    raised_signals: Arc<AtomicUsize>,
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

impl BookByHand {
    fn open(test_book_name: &str) -> BookByHand {
        let book = Arc::new(Book::open(&test_book::zipped(test_book_name)).unwrap());
        let by_hand = Arc::new(ByHand::default());
        let raised_signals = Arc::new(AtomicUsize::new(0));
        let raised = raised_signals.clone();
        let widths_asked_of_the_measurer = Arc::new(AtomicUsize::new(0));
        let widths_asked = widths_asked_of_the_measurer.clone();
        let work = WorkOfLaidOutBooks {
            measurers: Arc::new(move |_| {
                Box::new(MeasurerThatCounts {
                    widths_asked: widths_asked.clone(),
                })
            }),
            signal: Signal::raising(move || {
                raised.fetch_add(1, Ordering::Relaxed);
            }),
            workers: by_hand.clone(),
        };
        BookByHand {
            chapter_count: book.chapter_count(),
            laid_out_book: LaidOutBook::of(book, &work),
            by_hand,
            raised_signals,
            widths_asked_of_the_measurer,
        }
    }

    fn laid_out_whole(test_book_name: &str) -> BookByHand {
        let book = BookByHand::open(test_book_name);
        book.laid_out_book.lay_out_for(settings_with(TEXT_SIZE));
        book.do_all_the_work();
        book
    }

    fn do_the_next_piece(&self) -> PieceOfWork {
        self.by_hand.do_the_next_piece_of_work()
    }

    fn do_all_the_work(&self) {
        while self.do_the_next_piece() == PieceOfWork::Done {}
    }

    fn widths_asked_of_the_measurer(&self) -> usize {
        self.widths_asked_of_the_measurer.load(Ordering::Relaxed)
    }

    fn lay_out_whole_for(&self, settings: SettingsOfTheLayout) {
        self.laid_out_book.lay_out_for(settings);
        self.do_all_the_work();
    }

    fn raised_signals(&self) -> usize {
        self.raised_signals.load(Ordering::Relaxed)
    }

    fn page_holding(&self, place: Place) -> PageOfTheBook {
        match self.laid_out_book.page_holding(place) {
            Answer::Ready(Ok(page)) => page,
            Answer::Ready(Err(EveryChapterIsEmpty)) => panic!("every chapter is empty"),
            Answer::NotYet => panic!("the page is not laid out yet"),
        }
    }

    fn is_laid_out(&self, chapter: usize) -> bool {
        matches!(
            self.laid_out_book.pages_of(ChapterIndex(chapter)),
            Answer::Ready(_)
        )
    }

    fn page_count_of(&self, chapter: usize) -> usize {
        match self.laid_out_book.pages_of(ChapterIndex(chapter)) {
            Answer::Ready(Ok(pages)) => pages.len(),
            Answer::Ready(Err(NoSuchChapter)) => panic!("the book has no such chapter"),
            Answer::NotYet => panic!("the chapter is not laid out yet"),
        }
    }

    fn place_one_page(&self, direction: Direction, place: Place) -> Place {
        match self
            .laid_out_book
            .place_pages_away(place, ONE_PAGE, direction)
        {
            Answer::Ready(place) => place,
            Answer::NotYet => panic!("the page is not laid out yet"),
        }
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
}

#[test]
fn a_question_answers_not_yet_until_the_next_piece_of_work_is_done() {
    let book = BookByHand::open("three-chapters");
    assert!(matches!(
        book.laid_out_book.page_holding(start_of(0)),
        Answer::NotYet
    ));
    book.laid_out_book.lay_out_for(settings_with(TEXT_SIZE));
    assert!(matches!(
        book.laid_out_book.page_holding(start_of(0)),
        Answer::NotYet
    ));
    assert_eq!(book.raised_signals(), 0);
    assert_eq!(book.do_the_next_piece(), PieceOfWork::Done);
    assert_eq!(book.raised_signals(), 1);
    let page = book.page_holding(start_of(0));
    assert_eq!(page.chapter, ChapterIndex(0));
    assert_eq!(page.characters.start, CharacterCount(0));
    assert!(!page.page.lines.is_empty());
}

#[test]
fn a_signal_is_raised_for_each_chapter_that_becomes_ready() {
    let book = BookByHand::open("three-chapters");
    book.laid_out_book.lay_out_for(settings_with(TEXT_SIZE));
    book.do_all_the_work();
    assert_eq!(book.raised_signals(), book.chapter_count);
    assert!((0..book.chapter_count).all(|chapter| book.is_laid_out(chapter)));
}

#[test]
fn the_work_starts_with_the_chapter_that_was_asked_for() {
    let book = BookByHand::open("three-chapters");
    book.laid_out_book.lay_out_for(settings_with(TEXT_SIZE));
    assert!(matches!(
        book.laid_out_book.page_holding(start_of(2)),
        Answer::NotYet
    ));
    assert_eq!(book.do_the_next_piece(), PieceOfWork::Done);
    assert!(book.is_laid_out(2));
    assert!(!book.is_laid_out(0));
}

#[test]
fn a_turn_past_the_last_page_of_a_chapter_waits_for_the_next_chapter() {
    let book = BookByHand::open("three-chapters");
    book.laid_out_book.lay_out_for(settings_with(TEXT_SIZE));
    assert!(matches!(
        book.laid_out_book.page_holding(start_of(0)),
        Answer::NotYet
    ));
    assert_eq!(book.do_the_next_piece(), PieceOfWork::Done);
    let last_page_of_the_first_chapter = book.start_of_the_last_page_of(0);
    assert!(matches!(
        book.laid_out_book.place_pages_away(
            last_page_of_the_first_chapter,
            ONE_PAGE,
            Direction::Forward
        ),
        Answer::NotYet
    ));
    assert_eq!(book.do_the_next_piece(), PieceOfWork::Done);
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
    let book = BookByHand::laid_out_whole("empty-chapters");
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
    let book = BookByHand::laid_out_whole("empty-chapters");
    let empty_chapter = book.empty_chapter_between_two_that_show_something();
    let page = book.page_holding(start_of(empty_chapter));
    assert_eq!(page.chapter, ChapterIndex(empty_chapter + 1));
    assert_eq!(page.characters.start, CharacterCount(0));
}

#[test]
fn a_turn_stops_at_the_ends_of_the_book() {
    let book = BookByHand::laid_out_whole("three-chapters");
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
        Answer::Ready(last_page)
    );
}

#[test]
fn a_place_past_the_last_chapter_is_on_the_last_page_of_the_book() {
    let book = BookByHand::laid_out_whole("three-chapters");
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
    let book = BookByHand::laid_out_whole("every-chapter-empty");
    assert!(matches!(
        book.laid_out_book.page_holding(start_of(0)),
        Answer::Ready(Err(EveryChapterIsEmpty))
    ));
}

#[test]
fn a_second_change_of_settings_replaces_the_first() {
    let book = BookByHand::open("three-chapters");
    book.laid_out_book.lay_out_for(settings_with(TEXT_SIZE));
    assert_eq!(book.do_the_next_piece(), PieceOfWork::Done);
    book.laid_out_book
        .lay_out_for(settings_with(LARGER_TEXT_SIZE));
    assert!(matches!(
        book.laid_out_book.page_holding(start_of(0)),
        Answer::NotYet
    ));
    book.do_all_the_work();
    let book_laid_out_once = BookByHand::open("three-chapters");
    book_laid_out_once
        .laid_out_book
        .lay_out_for(settings_with(LARGER_TEXT_SIZE));
    book_laid_out_once.do_all_the_work();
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
    let book_of_the_first_settings = BookByHand::laid_out_whole("three-chapters");
    assert_ne!(
        book.page_holding(start_of(0)).page.lines,
        book_of_the_first_settings
            .page_holding(start_of(0))
            .page
            .lines
    );
}

#[test]
fn a_worker_drops_the_old_pages_once_the_chapter_asked_for_is_given_out() {
    let book = BookByHand::laid_out_whole("three-chapters");
    let Answer::Ready(Ok(pages)) = book.laid_out_book.pages_of(ChapterIndex(0)) else {
        panic!("the chapter is not laid out yet");
    };
    let old_pages = Arc::downgrade(&pages);
    drop(pages);
    book.laid_out_book
        .lay_out_for(settings_with(LARGER_TEXT_SIZE));
    assert!(old_pages.upgrade().is_some());
    assert_eq!(book.do_the_next_piece(), PieceOfWork::Done);
    assert!(book.is_laid_out(0));
    assert!(old_pages.upgrade().is_some());
    assert_eq!(book.do_the_next_piece(), PieceOfWork::Done);
    assert!(old_pages.upgrade().is_none());
}

#[test]
fn no_work_is_left_for_a_closed_book() {
    let book = BookByHand::open("three-chapters");
    book.laid_out_book.lay_out_for(settings_with(TEXT_SIZE));
    let by_hand = book.by_hand.clone();
    drop(book);
    assert_eq!(by_hand.do_the_next_piece_of_work(), PieceOfWork::NoneToDo);
}

#[test]
fn a_chapter_past_the_end_of_the_book_is_no_chapter() {
    let book = BookByHand::laid_out_whole("three-chapters");
    assert!(matches!(
        book.laid_out_book
            .pages_of(ChapterIndex(book.chapter_count)),
        Answer::Ready(Err(NoSuchChapter))
    ));
}

#[test]
fn a_change_of_the_window_asks_the_measurer_for_no_width() {
    let book = BookByHand::open("three-chapters");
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
    let book = BookByHand::open("three-chapters");
    book.lay_out_whole_for(settings_in_a_wide_window(WINDOW_HEIGHT, TEXT_SIZE));
    let widths_asked_before = book.widths_asked_of_the_measurer();
    book.lay_out_whole_for(settings_in_a_wide_window(WINDOW_HEIGHT, LARGER_TEXT_SIZE));
    assert!(book.widths_asked_of_the_measurer() > widths_asked_before);
}

#[test]
fn the_widths_of_a_text_size_are_forgotten_when_it_changes() {
    let book = BookByHand::open("three-chapters");
    book.lay_out_whole_for(settings_in_a_wide_window(WINDOW_HEIGHT, TEXT_SIZE));
    book.lay_out_whole_for(settings_in_a_wide_window(WINDOW_HEIGHT, LARGER_TEXT_SIZE));
    let widths_asked_before = book.widths_asked_of_the_measurer();
    book.lay_out_whole_for(settings_in_a_wide_window(WINDOW_HEIGHT, TEXT_SIZE));
    assert!(book.widths_asked_of_the_measurer() > widths_asked_before);
}

#[test]
fn a_change_of_the_fonts_asks_the_measurer_for_widths() {
    let book = BookByHand::open("three-chapters");
    let settings = settings_in_a_wide_window(WINDOW_HEIGHT, TEXT_SIZE);
    book.lay_out_whole_for(settings.clone());
    let widths_asked_before = book.widths_asked_of_the_measurer();
    let mut settings_with_another_font = settings;
    settings_with_another_font.fonts.reading = "Another Reading Font".to_string();
    book.lay_out_whole_for(settings_with_another_font);
    assert!(book.widths_asked_of_the_measurer() > widths_asked_before);
}

#[test]
fn no_other_chapter_is_given_out_while_the_chapter_asked_for_is_in_work() {
    let chapter_count = 3;
    let mut held_chapters = HeldChapters::of_chapters(chapter_count);
    held_chapters.lay_out_for(settings_with(TEXT_SIZE));
    let asked_for = held_chapters.pages_of(ChapterIndex(1));
    assert_eq!(held_chapters.answer(asked_for), Answer::NotYet);
    let Some(Piece::LayOut(given_out)) = held_chapters.take_the_next_piece_of_work() else {
        panic!("the chapter asked for is not given out");
    };
    assert_eq!(given_out.chapter, ChapterIndex(1));
    assert!(held_chapters.take_the_next_piece_of_work().is_none());
    assert!(!held_chapters.has_a_piece_of_work());
}

const PATIENCE_FOR_A_WORKER: Duration = Duration::from_secs(5);
const TIME_BETWEEN_TWO_LOOKS: Duration = Duration::from_millis(1);

struct MeasurerThatWaitsAtAGate {
    is_the_gate_open: Arc<AtomicBool>,
    workers_at_the_gate: Arc<AtomicUsize>,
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

fn do_workers_reach_the_gate(workers_at_the_gate: &AtomicUsize, worker_count: usize) -> bool {
    let asked_at = Instant::now();
    while asked_at.elapsed() < PATIENCE_FOR_A_WORKER {
        if workers_at_the_gate.load(Ordering::SeqCst) == worker_count {
            return true;
        }
        thread::sleep(TIME_BETWEEN_TWO_LOOKS);
    }
    false
}

#[test]
fn a_chapter_asked_for_while_another_is_in_work_starts_at_once() {
    let book = Arc::new(Book::open(&test_book::zipped("three-chapters")).unwrap());
    let is_the_gate_open = Arc::new(AtomicBool::new(false));
    let workers_at_the_gate = Arc::new(AtomicUsize::new(0));
    let gate = is_the_gate_open.clone();
    let at_the_gate = workers_at_the_gate.clone();
    let work = WorkOfLaidOutBooks {
        measurers: Arc::new(move |_| {
            Box::new(MeasurerThatWaitsAtAGate {
                is_the_gate_open: gate.clone(),
                workers_at_the_gate: at_the_gate.clone(),
            })
        }),
        signal: Signal::raising(|| {}),
        workers: Arc::new(Threads),
    };
    let laid_out_book = LaidOutBook::of(book, &work);
    laid_out_book.lay_out_for(settings_with(TEXT_SIZE));
    let is_the_first_chapter_in_work = do_workers_reach_the_gate(&workers_at_the_gate, 1);
    let answer = laid_out_book.pages_of(ChapterIndex(2));
    let is_the_chapter_asked_for_in_work = do_workers_reach_the_gate(&workers_at_the_gate, 2);
    is_the_gate_open.store(true, Ordering::SeqCst);
    assert!(is_the_first_chapter_in_work);
    assert!(matches!(answer, Answer::NotYet));
    assert!(is_the_chapter_asked_for_in_work);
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
    let book = Arc::new(Book::open(&test_book::zipped("three-chapters")).unwrap());
    let chapter_count = book.chapter_count();
    let by_hand = Arc::new(ByHand::default());
    let widths_asked = Arc::new(AtomicUsize::new(0));
    let work = WorkOfLaidOutBooks {
        measurers: Arc::new(move |_| {
            Box::new(MeasurerThatPanicsOnce {
                widths_asked: widths_asked.clone(),
            })
        }),
        signal: Signal::raising(|| {}),
        workers: by_hand.clone(),
    };
    let laid_out_book = LaidOutBook::of(book, &work);
    laid_out_book.lay_out_for(settings_with(TEXT_SIZE));
    while by_hand.do_the_next_piece_of_work() == PieceOfWork::Done {}
    let Answer::Ready(Ok(pages_of_the_first_chapter)) = laid_out_book.pages_of(ChapterIndex(0))
    else {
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
        let Answer::Ready(Ok(pages)) = laid_out_book.pages_of(ChapterIndex(chapter)) else {
            panic!("a later chapter is not laid out");
        };
        assert!(!pages.is_empty());
    }
}

impl BookByHand {
    fn place_chapters_away(&self, place: Place, chapters: usize, direction: Direction) -> Place {
        match self
            .laid_out_book
            .place_chapters_away(place, ChapterCount(chapters), direction)
        {
            Answer::Ready(place) => place,
            Answer::NotYet => panic!("the chapters are not laid out yet"),
        }
    }

    fn place_of_anchor(&self, chapter: usize, name: &str) -> Answer<Option<Place>> {
        self.laid_out_book
            .place_of_anchor(ChapterIndex(chapter), &AnchorName(name.to_string()))
    }
}

#[test]
fn the_place_some_chapters_away_is_the_start_of_that_chapter() {
    let book = BookByHand::laid_out_whole("three-chapters");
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
    let book = BookByHand::laid_out_whole("empty-chapters");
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
    let book = BookByHand::laid_out_whole("three-chapters");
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
fn the_place_some_chapters_away_waits_for_every_chapter_on_the_way() {
    let book = BookByHand::open("three-chapters");
    book.laid_out_book.lay_out_for(settings_with(TEXT_SIZE));
    let two_chapters_on = || {
        book.laid_out_book
            .place_chapters_away(start_of(0), ChapterCount(2), Direction::Forward)
    };
    assert_eq!(two_chapters_on(), Answer::NotYet);
    assert_eq!(book.do_the_next_piece(), PieceOfWork::Done);
    assert!(book.is_laid_out(1));
    assert_eq!(two_chapters_on(), Answer::NotYet);
    assert_eq!(book.do_the_next_piece(), PieceOfWork::Done);
    assert_eq!(two_chapters_on(), Answer::Ready(start_of(2)));
}

#[test]
fn an_anchor_has_its_place_once_its_chapter_is_laid_out() {
    let book = BookByHand::open("links");
    book.laid_out_book.lay_out_for(settings_with(TEXT_SIZE));
    assert_eq!(book.place_of_anchor(1, "lighthouse"), Answer::NotYet);
    assert_eq!(book.do_the_next_piece(), PieceOfWork::Done);
    let Answer::Ready(Some(place)) = book.place_of_anchor(1, "lighthouse") else {
        panic!("the anchor has no place");
    };
    assert_eq!(place.chapter, ChapterIndex(1));
    assert!(place.characters_from_chapter_start > CharacterCount(0));
}

#[test]
fn an_anchor_that_its_chapter_does_not_hold_has_no_place() {
    let book = BookByHand::laid_out_whole("links");
    assert_eq!(book.place_of_anchor(1, "torn-note"), Answer::Ready(None));
}

#[test]
fn the_chapter_lengths_come_when_the_whole_book_is_laid_out() {
    let book = BookByHand::open("empty-chapters");
    book.laid_out_book.lay_out_for(settings_with(TEXT_SIZE));
    for _ in 1..book.chapter_count {
        assert_eq!(book.do_the_next_piece(), PieceOfWork::Done);
        assert_eq!(book.laid_out_book.chapter_lengths(), Answer::NotYet);
    }
    assert_eq!(book.do_the_next_piece(), PieceOfWork::Done);
    let Answer::Ready(chapter_lengths) = book.laid_out_book.chapter_lengths() else {
        panic!("the book is not laid out whole yet");
    };
    assert_eq!(chapter_lengths.len(), book.chapter_count);
    let empty_chapter = book.empty_chapter_between_two_that_show_something();
    assert_eq!(chapter_lengths[empty_chapter], CharacterCount(0));
    assert!(chapter_lengths[empty_chapter + 1] > CharacterCount(0));
}

#[test]
fn asking_for_the_chapter_lengths_does_not_change_which_chapter_is_laid_out_first() {
    let book = BookByHand::open("three-chapters");
    book.laid_out_book.lay_out_for(settings_with(TEXT_SIZE));
    assert!(matches!(
        book.laid_out_book.page_holding(start_of(2)),
        Answer::NotYet
    ));
    assert_eq!(book.laid_out_book.chapter_lengths(), Answer::NotYet);
    assert_eq!(book.do_the_next_piece(), PieceOfWork::Done);
    assert!(book.is_laid_out(2));
    assert!(!book.is_laid_out(0));
}

fn place_in(chapter: usize, characters_from_chapter_start: usize) -> Place {
    Place {
        chapter: ChapterIndex(chapter),
        characters_from_chapter_start: CharacterCount(characters_from_chapter_start),
    }
}

#[test]
fn the_text_between_two_places_waits_for_every_chapter_it_runs_through() {
    let book = BookByHand::open("three-chapters");
    book.laid_out_book.lay_out_for(settings_with(TEXT_SIZE));
    let from_the_harbour_to_the_island = place_in(0, "The ".len())..place_in(2, "The".len());
    for _ in 0..book.chapter_count {
        assert_eq!(
            book.laid_out_book
                .text_between(&from_the_harbour_to_the_island),
            Answer::NotYet
        );
        assert_eq!(book.do_the_next_piece(), PieceOfWork::Done);
    }
    let Answer::Ready(text) = book
        .laid_out_book
        .text_between(&from_the_harbour_to_the_island)
    else {
        panic!("the chapters are not laid out yet");
    };
    assert!(text.starts_with("Harbour\nParagraph 1 of the harbour."));
    assert!(text.contains(".\nThe Crossing\n"));
    assert!(text.ends_with(".\nThe"));
}

#[test]
fn the_text_between_two_places_in_one_chapter_waits_for_that_chapter_alone() {
    let book = BookByHand::open("three-chapters");
    book.laid_out_book.lay_out_for(settings_with(TEXT_SIZE));
    let crossing = place_in(1, "The ".len())..place_in(1, "The Crossing".len());
    assert_eq!(book.laid_out_book.text_between(&crossing), Answer::NotYet);
    assert_eq!(book.do_the_next_piece(), PieceOfWork::Done);
    assert_eq!(
        book.laid_out_book.text_between(&crossing),
        Answer::Ready("Crossing".to_string())
    );
}

fn first_word_of(book: &BookByHand) -> PointOfAWord {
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
fn the_character_under_a_point_is_looked_for_before_any_other_work() {
    let book = BookByHand::open("three-chapters");
    book.laid_out_book.lay_out_for(settings_with(TEXT_SIZE));
    assert_eq!(book.do_the_next_piece(), PieceOfWork::Done);
    let signals_before = book.raised_signals();
    let start_of_the_word = first_word_of(&book);
    assert_eq!(
        book.laid_out_book.character_under(&start_of_the_word),
        Answer::NotYet
    );
    assert_eq!(book.do_the_next_piece(), PieceOfWork::Done);
    assert_eq!(book.raised_signals(), signals_before + 1);
    assert_eq!(
        book.laid_out_book.character_under(&start_of_the_word),
        Answer::Ready(Some(CharacterCount(0)))
    );
    assert!(!book.is_laid_out(1));
}

#[test]
fn another_point_replaces_the_one_asked_for() {
    let book = BookByHand::laid_out_whole("three-chapters");
    let start_of_the_word = first_word_of(&book);
    let end_of_the_word = end_of(&start_of_the_word);
    book.laid_out_book.character_under(&start_of_the_word);
    book.laid_out_book.character_under(&end_of_the_word);
    assert_eq!(book.do_the_next_piece(), PieceOfWork::Done);
    assert_eq!(book.do_the_next_piece(), PieceOfWork::NoneToDo);
    let last_character = CharacterCount(start_of_the_word.word.text.chars().count() - 1);
    assert_eq!(
        book.laid_out_book.character_under(&end_of_the_word),
        Answer::Ready(Some(last_character))
    );
}

#[test]
fn a_character_found_for_older_settings_is_dropped() {
    let book = BookByHand::laid_out_whole("three-chapters");
    let point = first_word_of(&book);
    let mut held_chapters = HeldChapters::of_chapters(1);
    held_chapters.lay_out_for(settings_with(TEXT_SIZE));
    held_chapters.character_under(&point);
    let Some(Piece::LookUnderAPoint(to_look_under)) = held_chapters.take_the_next_piece_of_work()
    else {
        panic!("the point is not given out");
    };
    held_chapters.lay_out_for(settings_with(LARGER_TEXT_SIZE));
    assert_eq!(held_chapters.character_under(&point), Answer::NotYet);
    let holding = held_chapters.hold_character(CharacterFound {
        point: to_look_under.point,
        number_of_the_settings: to_look_under.number_of_the_settings,
        character: Some(CharacterCount(0)),
    });
    assert_eq!(holding, Holding::DroppedAsOutOfDate);
    assert_eq!(held_chapters.character_under(&point), Answer::NotYet);
    assert!(matches!(
        held_chapters.take_the_next_piece_of_work(),
        Some(Piece::LookUnderAPoint(_))
    ));
}

fn searched(text: &str) -> SearchedText {
    SearchedText::of(text).unwrap()
}

fn every_match(so_far: &MatchesSoFar) -> Vec<Match> {
    (0..so_far.matches.count())
        .map(|index| so_far.matches.at(index).unwrap().clone())
        .collect()
}

fn chapters_with_a_match(so_far: &MatchesSoFar) -> Vec<usize> {
    let mut chapters: Vec<usize> = every_match(so_far)
        .iter()
        .map(|found| found.chapter.0)
        .collect();
    chapters.dedup();
    chapters
}

#[test]
fn the_matches_of_a_search_grow_with_each_piece_of_work_from_the_place_first() {
    let book = BookByHand::laid_out_whole("three-chapters");
    let signals_of_the_layout = book.raised_signals();
    let from = start_of(1);
    let none_yet = book.laid_out_book.matches_of(&searched("the"), from);
    assert_eq!(none_yet.matches.count(), 0);
    assert!(!none_yet.is_the_whole_book_searched);

    assert_eq!(book.do_the_next_piece(), PieceOfWork::Done);
    let of_the_chapter_of_the_place = book.laid_out_book.matches_of(&searched("the"), from);
    assert_eq!(chapters_with_a_match(&of_the_chapter_of_the_place), [1]);
    assert!(!of_the_chapter_of_the_place.is_the_whole_book_searched);

    assert_eq!(book.do_the_next_piece(), PieceOfWork::Done);
    let to_the_end_of_the_book = book.laid_out_book.matches_of(&searched("the"), from);
    assert_eq!(chapters_with_a_match(&to_the_end_of_the_book), [1, 2]);
    assert!(!to_the_end_of_the_book.is_the_whole_book_searched);

    assert_eq!(book.do_the_next_piece(), PieceOfWork::Done);
    let of_the_whole_book = book.laid_out_book.matches_of(&searched("the"), from);
    assert_eq!(chapters_with_a_match(&of_the_whole_book), [0, 1, 2]);
    assert!(to_the_end_of_the_book.matches.count() < of_the_whole_book.matches.count());
    assert!(of_the_whole_book.is_the_whole_book_searched);
    assert!(every_match(&of_the_whole_book).is_sorted_by_key(Match::place));

    assert_eq!(book.raised_signals() - signals_of_the_layout, 3);
    assert_eq!(book.do_the_next_piece(), PieceOfWork::NoneToDo);
}

#[test]
fn a_text_that_the_book_does_not_hold_has_no_match_once_the_whole_book_is_searched() {
    let book = BookByHand::laid_out_whole("three-chapters");
    book.laid_out_book
        .matches_of(&searched("Jabberwock"), start_of(0));
    book.do_all_the_work();
    let so_far = book
        .laid_out_book
        .matches_of(&searched("Jabberwock"), start_of(0));
    assert_eq!(so_far.matches.count(), 0);
    assert!(so_far.is_the_whole_book_searched);
}

#[test]
fn a_search_for_another_text_replaces_the_one_in_work() {
    let book = BookByHand::laid_out_whole("three-chapters");
    book.laid_out_book
        .matches_of(&searched("quay"), start_of(0));
    assert_eq!(book.do_the_next_piece(), PieceOfWork::Done);
    let none_yet = book
        .laid_out_book
        .matches_of(&searched("island"), start_of(0));
    assert_eq!(none_yet.matches.count(), 0);
    assert!(!none_yet.is_the_whole_book_searched);
    book.do_all_the_work();
    let of_the_whole_book = book
        .laid_out_book
        .matches_of(&searched("island"), start_of(0));
    assert_eq!(chapters_with_a_match(&of_the_whole_book), [2]);
    assert_eq!(of_the_whole_book.matches.count(), 2);
}

#[test]
fn a_search_reads_a_chapter_that_is_not_laid_out_after_the_chapter_asked_for_is() {
    let book = BookByHand::open("three-chapters");
    book.laid_out_book.lay_out_for(settings_with(TEXT_SIZE));
    assert!(matches!(
        book.laid_out_book.page_holding(start_of(0)),
        Answer::NotYet
    ));
    book.laid_out_book
        .matches_of(&searched("island"), start_of(2));
    assert_eq!(book.do_the_next_piece(), PieceOfWork::Done);
    assert!(book.is_laid_out(0));
    assert_eq!(
        book.laid_out_book
            .matches_of(&searched("island"), start_of(2))
            .matches
            .count(),
        0
    );
    assert_eq!(book.do_the_next_piece(), PieceOfWork::Done);
    assert_eq!(
        book.laid_out_book
            .matches_of(&searched("island"), start_of(2))
            .matches
            .count(),
        2
    );
    assert!(!book.is_laid_out(2));
}

#[test]
fn a_search_waits_for_the_settings_of_the_layout() {
    let book = BookByHand::open("three-chapters");
    let so_far = book
        .laid_out_book
        .matches_of(&searched("quay"), start_of(0));
    assert!(!so_far.is_the_whole_book_searched);
    assert_eq!(book.do_the_next_piece(), PieceOfWork::NoneToDo);
    book.lay_out_whole_for(settings_with(TEXT_SIZE));
    let of_the_whole_book = book
        .laid_out_book
        .matches_of(&searched("quay"), start_of(0));
    assert_eq!(of_the_whole_book.matches.count(), 16);
    assert!(of_the_whole_book.is_the_whole_book_searched);
}

const SEARCHED_TEXT: &str = "quay";

fn match_in(chapter: usize) -> Match {
    Match {
        chapter: ChapterIndex(chapter),
        characters: CharacterCount(0)..CharacterCount(SEARCHED_TEXT.len()),
    }
}

fn chapters_with_work_started_on_the_first(chapter_count: usize) -> HeldChapters {
    let mut held_chapters = HeldChapters::of_chapters(chapter_count);
    held_chapters.lay_out_for(settings_with(TEXT_SIZE));
    assert!(matches!(
        held_chapters.take_the_next_piece_of_work(),
        Some(Piece::LayOut(_))
    ));
    held_chapters
}

fn chapter_given_out_to_search(held_chapters: &mut HeldChapters) -> ChapterToSearch {
    match held_chapters.take_the_next_piece_of_work() {
        Some(Piece::Search(to_search)) => to_search,
        Some(Piece::LayOut(_) | Piece::LookUnderAPoint(_) | Piece::Drop(_)) | None => {
            panic!("no chapter is given out to search")
        }
    }
}

fn searched_with_one_match(to_search: &ChapterToSearch) -> SearchedChapter {
    SearchedChapter {
        chapter: to_search.chapter,
        number_of_the_search: to_search.number_of_the_search,
        matches: Arc::from([match_in(to_search.chapter.0)]),
    }
}

#[test]
fn the_matches_of_a_chapter_wait_for_every_chapter_between_it_and_the_place() {
    let mut held_chapters = chapters_with_work_started_on_the_first(3);
    held_chapters.matches_of(&searched(SEARCHED_TEXT), start_of(0));
    let chapter_of_the_place = chapter_given_out_to_search(&mut held_chapters);
    let chapter_after_it = chapter_given_out_to_search(&mut held_chapters);
    assert_eq!(chapter_of_the_place.chapter, ChapterIndex(0));
    assert_eq!(chapter_after_it.chapter, ChapterIndex(1));

    let after_the_later_chapter =
        held_chapters.hold_searched(searched_with_one_match(&chapter_after_it));
    assert_eq!(
        after_the_later_chapter,
        MatchesOfTheSearch::StayedAsTheyWere
    );
    assert_eq!(
        held_chapters
            .matches_of(&searched(SEARCHED_TEXT), start_of(0))
            .matches
            .count(),
        0
    );

    let after_the_chapter_of_the_place =
        held_chapters.hold_searched(searched_with_one_match(&chapter_of_the_place));
    assert_eq!(after_the_chapter_of_the_place, MatchesOfTheSearch::Grew);
    assert_eq!(
        chapters_with_a_match(&held_chapters.matches_of(&searched(SEARCHED_TEXT), start_of(0))),
        [0, 1]
    );
}

#[test]
fn a_chapter_searched_for_an_older_search_adds_no_match() {
    let mut held_chapters = chapters_with_work_started_on_the_first(3);
    held_chapters.matches_of(&searched(SEARCHED_TEXT), start_of(0));
    let chapter_of_the_older_search = chapter_given_out_to_search(&mut held_chapters);
    held_chapters.matches_of(&searched("island"), start_of(0));
    let after_the_older_search =
        held_chapters.hold_searched(searched_with_one_match(&chapter_of_the_older_search));
    assert_eq!(after_the_older_search, MatchesOfTheSearch::StayedAsTheyWere);
    assert_eq!(
        held_chapters
            .matches_of(&searched("island"), start_of(0))
            .matches
            .count(),
        0
    );
    assert_eq!(
        chapter_given_out_to_search(&mut held_chapters).chapter,
        ChapterIndex(0)
    );
}

const COLUMN: Column = Column {
    width: Pixels(400.0),
    text_size: TEXT_SIZE,
};
const OTHER_COLUMN: Column = Column {
    width: Pixels(200.0),
    text_size: TEXT_SIZE,
};

#[test]
fn a_layout_and_a_search_of_a_chapter_share_the_content_that_the_first_of_them_reads() {
    let mut held_chapters = HeldChapters::of_chapters(1);
    held_chapters.lay_out_for(settings_with(TEXT_SIZE));
    held_chapters.matches_of(&searched(SEARCHED_TEXT), start_of(0));
    let Some(Piece::LayOut(to_lay_out)) = held_chapters.take_the_next_piece_of_work() else {
        panic!("the chapter asked for is not given out");
    };
    let to_search = chapter_given_out_to_search(&mut held_chapters);
    let for_the_layout = held_chapters
        .content_for(
            to_lay_out.chapter,
            to_lay_out.number_of_the_settings,
            COLUMN,
        )
        .unwrap()
        .content;
    let for_the_search = held_chapters
        .content_for(to_search.chapter, to_search.number_of_the_settings, COLUMN)
        .unwrap()
        .content;
    let times_read = AtomicUsize::new(0);
    let read = || {
        times_read.fetch_add(1, Ordering::Relaxed);
        thread::sleep(TIME_BETWEEN_TWO_LOOKS);
        Some(Chapter::default())
    };
    let (chapter_of_the_layout, chapter_of_the_search) = thread::scope(|scope| {
        let layout = scope.spawn(|| for_the_layout.read_once_with(read).unwrap());
        let search = scope.spawn(|| for_the_search.read_once_with(read).unwrap());
        (layout.join().unwrap(), search.join().unwrap())
    });
    assert_eq!(times_read.load(Ordering::Relaxed), 1);
    assert!(Arc::ptr_eq(&chapter_of_the_layout, &chapter_of_the_search));
}

#[test]
fn content_is_kept_for_the_same_column_and_read_again_for_another() {
    let mut held_chapters = HeldChapters::of_chapters(1);
    let mut content_after_a_change_to = |text_size, column| {
        held_chapters.lay_out_for(settings_with(text_size));
        let Some(Piece::LayOut(to_lay_out)) = held_chapters.take_the_next_piece_of_work() else {
            panic!("the chapter asked for is not given out");
        };
        held_chapters
            .content_for(
                to_lay_out.chapter,
                to_lay_out.number_of_the_settings,
                column,
            )
            .unwrap()
    };
    let first = content_after_a_change_to(TEXT_SIZE, COLUMN);
    let of_the_same_column = content_after_a_change_to(LARGER_TEXT_SIZE, COLUMN);
    let of_another_column = content_after_a_change_to(TEXT_SIZE, OTHER_COLUMN);
    assert!(Arc::ptr_eq(&first.content, &of_the_same_column.content));
    assert!(of_the_same_column.content_of_another_column.is_none());
    assert!(!Arc::ptr_eq(&first.content, &of_another_column.content));
    let handed_back = of_another_column.content_of_another_column.unwrap();
    assert!(Arc::ptr_eq(&first.content, &handed_back));
}

#[test]
fn work_started_for_older_settings_gets_no_content() {
    let mut held_chapters = chapters_with_work_started_on_the_first(1);
    held_chapters.matches_of(&searched(SEARCHED_TEXT), start_of(0));
    let to_search = chapter_given_out_to_search(&mut held_chapters);
    held_chapters.lay_out_for(settings_with(LARGER_TEXT_SIZE));
    let content =
        held_chapters.content_for(to_search.chapter, to_search.number_of_the_settings, COLUMN);
    assert!(content.is_none());
}

#[test]
fn the_first_match_is_answered_before_the_whole_book_is_searched_when_it_lies_before_the_place() {
    let book = BookByHand::laid_out_whole("three-chapters");
    let text = searched("Paragraph 1 of the harbour");
    let so_far = || book.laid_out_book.matches_of(&text, start_of(2));
    assert_eq!(so_far().first_from_the_place, None);
    assert_eq!(book.do_the_next_piece(), PieceOfWork::Done);
    assert_eq!(so_far().first_from_the_place, None);
    assert_eq!(book.do_the_next_piece(), PieceOfWork::Done);
    let first_match = so_far().first_from_the_place.unwrap();
    assert_eq!(first_match.chapter, ChapterIndex(0));
    assert!(!so_far().is_the_whole_book_searched);
}

#[test]
fn a_match_before_the_place_in_its_chapter_is_the_first_only_when_no_other_chapter_has_one() {
    let book = BookByHand::laid_out_whole("three-chapters");
    let text = searched("island");
    let end_of_the_last_chapter = Place {
        chapter: ChapterIndex(2),
        characters_from_chapter_start: CharacterCount(usize::MAX),
    };
    let so_far = || {
        book.laid_out_book
            .matches_of(&text, end_of_the_last_chapter)
    };
    so_far();
    assert_eq!(book.do_the_next_piece(), PieceOfWork::Done);
    assert_eq!(so_far().matches.count(), 2);
    assert_eq!(so_far().first_from_the_place, None);
    book.do_all_the_work();
    assert_eq!(
        so_far().first_from_the_place.as_ref(),
        so_far().matches.at(0)
    );
}

#[test]
fn a_change_of_settings_starts_the_search_again_for_the_new_column() {
    let book = BookByHand::laid_out_whole("css-short-list");
    let pilot = searched("pilot");
    let so_far = || book.laid_out_book.matches_of(&pilot, start_of(0));
    so_far();
    book.do_all_the_work();
    let of_the_wide_column = every_match(&so_far());
    assert_eq!(of_the_wide_column.len(), 1);

    let mut settings_of_a_narrow_window = settings_with(TEXT_SIZE);
    settings_of_a_narrow_window.page.window_width = Pixels(300.0);
    book.laid_out_book
        .lay_out_for(settings_of_a_narrow_window.clone());
    assert_eq!(so_far().matches.count(), 0);
    assert!(!so_far().is_the_whole_book_searched);
    book.do_all_the_work();
    let of_the_narrow_column = every_match(&so_far());
    assert_eq!(of_the_narrow_column.len(), 1);
    assert_ne!(of_the_narrow_column, of_the_wide_column);

    book.laid_out_book.lay_out_for(settings_of_a_narrow_window);
    assert!(so_far().is_the_whole_book_searched);
}

#[test]
fn a_match_is_found_by_its_index_and_its_index_by_its_place() {
    let book = BookByHand::laid_out_whole("three-chapters");
    let text = searched(SEARCHED_TEXT);
    book.laid_out_book.matches_of(&text, start_of(0));
    book.do_all_the_work();
    let so_far = book.laid_out_book.matches_of(&text, start_of(0));
    for (index, found) in every_match(&so_far).iter().enumerate() {
        assert_eq!(so_far.matches.index_of(found), Some(index));
        assert_eq!(so_far.matches.count_before(found.place()), index);
    }
    assert_eq!(so_far.matches.at(so_far.matches.count()), None);
    assert_eq!(so_far.matches.index_of(&match_in(0)), None);
    let after_the_book = start_of(book.chapter_count);
    assert_eq!(
        so_far.matches.count_before(after_the_book),
        so_far.matches.count()
    );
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
fn a_search_wakes_the_workers_of_a_book_that_is_laid_out_whole() {
    let book = Arc::new(Book::open(&test_book::zipped("three-chapters")).unwrap());
    let work = WorkOfLaidOutBooks {
        measurers: Arc::new(|_| Box::new(FixedWidthMeasurer)),
        signal: Signal::raising(|| {}),
        workers: Arc::new(Threads),
    };
    let laid_out_book = LaidOutBook::of(book, &work);
    laid_out_book.lay_out_for(settings_with(TEXT_SIZE));
    assert!(does_it_come_true(|| matches!(
        laid_out_book.chapter_lengths(),
        Answer::Ready(_)
    )));
    assert!(does_it_come_true(|| {
        laid_out_book
            .matches_of(&searched(SEARCHED_TEXT), start_of(0))
            .is_the_whole_book_searched
    }));
}
