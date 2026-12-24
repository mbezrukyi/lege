#[path = "../../../tests/test_book.rs"]
mod test_book;

mod added_text;
mod alignment;
mod block_styles;
mod borders_and_grounds;
mod floated_pictures;
mod floated_text;
mod inline_pictures;
mod line_spacing;
mod list_markers;
mod painted_pictures;
mod picture_sizes;
mod pictures_that_cannot_be_shown;
mod repeated_heads;
mod spanning_cells;
mod specimen;
mod table_cells;
mod table_rows;
mod text_direction;

use std::ops::Range;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::thread;
use std::time::{Duration, Instant};

use book::Book;
use content::{AnchorName, Chapter, ChapterIndex, CharacterCount, Place};
use layout::pages::{Column, Line, Page, WordPoint, window_column};
use layout::{
    CharacterWidths, FixedWidthMeasurer, FontMetrics, LineHeights, LineSpacing, LongWords,
    Measurer, Pixels, TextStyle, pages,
};

use crate::chapters::{
    AskedChapter, ChapterToLayOut, ChapterToSearch, Chapters, LaidOutChapter, NotLaidOutYet, Work,
};
use crate::search::{Match, Matches, SearchedText};
use crate::{
    BookPage, ChapterCount, ChosenFont, Direction, EveryChapterIsEmpty, FontFamilies, LaidOutBook,
    NoSuchChapter, PageCount, PageSetup, Resources, ThreadCount, UNREADABLE_CHAPTER_NOTICE,
};

const TEXT_SIZE: Pixels = Pixels(18.0);
const LARGER_TEXT_SIZE: Pixels = Pixels(30.0);
const TALL_WINDOW_HEIGHT: Pixels = Pixels(3000.0);
const ONE_PAGE: PageCount = PageCount(1);
const NO_WORKER: ThreadCount = ThreadCount(0);
const ONE_WORKER: ThreadCount = ThreadCount(1);
const FOUR_WORKERS: ThreadCount = ThreadCount(4);
const ROUNDING_ERROR: Pixels = Pixels(0.01);

struct BookOnOneThread {
    laid_out_book: LaidOutBook,
    chapter_count: usize,
}

fn setup_with(text_size: Pixels) -> PageSetup {
    PageSetup {
        dimensions: pages::Dimensions {
            window_width: Pixels(500.0),
            window_height: Pixels(300.0),
            line_spacing: LineSpacing::WhereBookSetsNone(1.5),
            picked_alignment: None,
            long_words: LongWords::Split,
            vertical_margin: LineHeights(2.0),
        },
        text_size,
        column_width: CharacterWidths(66),
        font_families: FontFamilies {
            reading: ChosenFont {
                picked: None,
                where_book_sets_none: "A Reading Font".to_string(),
            },
            code: ChosenFont {
                picked: None,
                where_book_sets_none: "A Code Font".to_string(),
            },
        },
    }
}

fn column() -> Column {
    let setup = setup_with(TEXT_SIZE);
    window_column(
        setup.dimensions.window_width,
        TEXT_SIZE,
        setup.column_width,
        &FixedWidthMeasurer,
    )
}

fn column_left() -> Pixels {
    (setup_with(TEXT_SIZE).dimensions.window_width - column().width) / 2.0
}

fn column_right() -> Pixels {
    column_left() + column().width
}

fn assert_near(one: Pixels, other: Pixels) {
    assert!(
        (one - other).0.abs() <= ROUNDING_ERROR.0,
        "{one:?} is not {other:?}"
    );
}

fn text_in(line: &Line) -> String {
    let words: Vec<&str> = line.words.iter().map(|word| word.text.as_str()).collect();
    words.join(" ")
}

fn line_with<'a>(page: &'a Page, text: &str) -> &'a Line {
    page.lines
        .iter()
        .find(|line| text_in(line).contains(text))
        .unwrap_or_else(|| panic!("no line holds {text}"))
}

fn lines_beside<'a>(page: &'a Page, heights: &Range<Pixels>) -> Vec<&'a Line> {
    page.lines
        .iter()
        .filter(|line| !line.words.is_empty())
        .filter(|line| line.top < heights.end && heights.start < line.top + line.height)
        .collect()
}

fn text_left(line: &Line) -> Pixels {
    line.words[0].left
}

fn text_right(line: &Line) -> Pixels {
    line.words
        .last()
        .map(|word| word.left + word.width)
        .unwrap_or_default()
}

fn start_of(chapter: usize) -> Place {
    Place {
        chapter: ChapterIndex(chapter),
        distance_from_chapter_start: CharacterCount(0),
    }
}

fn opened(test_book_name: &str) -> Arc<Book> {
    Arc::new(Book::open(&test_book::zipped(test_book_name)).unwrap())
}

fn resources_with(
    measurer: impl Measurer + Clone + Send + Sync + 'static,
    threads: ThreadCount,
) -> Resources {
    Resources {
        measurer_maker: Arc::new(move |_, _| Box::new(measurer.clone())),
        threads,
    }
}

impl BookOnOneThread {
    fn open(test_book_name: &str) -> BookOnOneThread {
        let book = opened(test_book_name);
        BookOnOneThread {
            chapter_count: book.chapter_count(),
            laid_out_book: LaidOutBook::of(book, &resources_with(FixedWidthMeasurer, NO_WORKER)),
        }
    }

    fn laid_out_whole(test_book_name: &str) -> BookOnOneThread {
        let book = BookOnOneThread::open(test_book_name);
        book.lay_out_whole_for(setup_with(TEXT_SIZE));
        book
    }

    fn lay_out_whole_for(&self, setup: PageSetup) {
        self.laid_out_book.lay_out_for(setup);
        for chapter in 0..self.chapter_count {
            self.page_count_of(chapter);
        }
    }

    fn only_page_in_tall_window(&self, text_size: Pixels, chapter: ChapterIndex) -> Page {
        let mut setup = setup_with(text_size);
        setup.dimensions.window_height = TALL_WINDOW_HEIGHT;
        self.laid_out_book.lay_out_for(setup);
        let pages = self.laid_out_book.pages_of(chapter).unwrap();
        assert_eq!(pages.len(), 1);
        pages[0].clone()
    }

    fn page_holding(&self, place: Place) -> BookPage {
        match self.laid_out_book.page_holding(place) {
            Ok(page) => page,
            Err(EveryChapterIsEmpty) => panic!("every chapter is empty"),
        }
    }

    fn is_laid_out(&self, chapter: usize) -> bool {
        self.laid_out_book
            .shared
            .chapters()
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

    fn last_page_start_of(&self, chapter: usize) -> Place {
        let chapter_end = Place {
            chapter: ChapterIndex(chapter),
            distance_from_chapter_start: CharacterCount(usize::MAX),
        };
        self.page_holding(chapter_end).start()
    }

    fn empty_chapter_between_non_empty_ones(&self) -> usize {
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

    fn anchor_place(&self, chapter: usize, name: &str) -> Option<Place> {
        self.laid_out_book
            .anchor_place(ChapterIndex(chapter), &AnchorName(name.to_string()))
    }
}

#[test]
fn page_holding_place_is_laid_out_on_calling_thread() {
    let book = BookOnOneThread::open("three-chapters");
    book.laid_out_book.lay_out_for(setup_with(TEXT_SIZE));
    let page = book.page_holding(start_of(0));
    assert_eq!(page.chapter, ChapterIndex(0));
    assert_eq!(page.page.start(), CharacterCount(0));
    assert!(!page.page.lines.is_empty());
}

#[test]
fn answer_lays_out_only_chapter_it_needs() {
    let book = BookOnOneThread::open("three-chapters");
    book.laid_out_book.lay_out_for(setup_with(TEXT_SIZE));
    assert_eq!(book.page_holding(start_of(2)).chapter, ChapterIndex(2));
    assert!(book.is_laid_out(2));
    assert!(!book.is_laid_out(0));
    assert!(!book.is_laid_out(1));
}

#[test]
fn turn_past_chapter_end_lays_out_next_chapter() {
    let book = BookOnOneThread::open("three-chapters");
    book.laid_out_book.lay_out_for(setup_with(TEXT_SIZE));
    let last_page_in_first_chapter = book.last_page_start_of(0);
    assert!(!book.is_laid_out(1));
    assert_eq!(
        book.place_one_page(Direction::Forward, last_page_in_first_chapter),
        start_of(1)
    );
    assert_eq!(
        book.place_one_page(Direction::Back, start_of(1)),
        last_page_in_first_chapter
    );
}

#[test]
fn turn_passes_empty_chapter() {
    let book = BookOnOneThread::laid_out_whole("empty-chapters");
    let empty_chapter = book.empty_chapter_between_non_empty_ones();
    let last_page_before = book.last_page_start_of(empty_chapter - 1);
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
fn place_in_empty_chapter_is_on_first_page_in_next_non_empty_chapter() {
    let book = BookOnOneThread::laid_out_whole("empty-chapters");
    let empty_chapter = book.empty_chapter_between_non_empty_ones();
    let page = book.page_holding(start_of(empty_chapter));
    assert_eq!(page.chapter, ChapterIndex(empty_chapter + 1));
    assert_eq!(page.page.start(), CharacterCount(0));
}

#[test]
fn turn_stops_at_both_book_ends() {
    let book = BookOnOneThread::laid_out_whole("three-chapters");
    let book_start = book.page_holding(start_of(0)).start();
    assert_eq!(book.place_one_page(Direction::Back, book_start), book_start);
    let last_page = book.last_page_start_of(book.chapter_count - 1);
    assert_eq!(
        book.place_one_page(Direction::Forward, last_page),
        last_page
    );
    let far_more_pages_than_book_has = PageCount(10_000);
    assert_eq!(
        book.laid_out_book.place_pages_away(
            book_start,
            far_more_pages_than_book_has,
            Direction::Forward
        ),
        last_page
    );
}

#[test]
fn place_past_last_chapter_is_on_last_page_in_book() {
    let book = BookOnOneThread::laid_out_whole("three-chapters");
    let last_page = book.last_page_start_of(book.chapter_count - 1);
    let page = book.page_holding(start_of(book.chapter_count + 5));
    assert_eq!(page.start(), last_page);
}

#[test]
fn book_where_every_chapter_is_empty_has_no_page() {
    let book = BookOnOneThread::laid_out_whole("every-chapter-empty");
    assert!(matches!(
        book.laid_out_book.page_holding(start_of(0)),
        Err(EveryChapterIsEmpty)
    ));
}

#[test]
fn second_page_setup_replaces_first() {
    let book = BookOnOneThread::open("three-chapters");
    book.laid_out_book.lay_out_for(setup_with(TEXT_SIZE));
    book.page_holding(start_of(0));
    book.lay_out_whole_for(setup_with(LARGER_TEXT_SIZE));
    let book_laid_out_once = BookOnOneThread::open("three-chapters");
    book_laid_out_once.lay_out_whole_for(setup_with(LARGER_TEXT_SIZE));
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
    let book_with_first_setup = BookOnOneThread::laid_out_whole("three-chapters");
    assert_ne!(
        book.page_holding(start_of(0)).page.lines,
        book_with_first_setup.page_holding(start_of(0)).page.lines
    );
}

fn laid_out_by_hand(chapters: &mut Chapters) -> ChapterIndex {
    let Some(Work::LayOut(to_lay_out)) = chapters.take_next_work() else {
        panic!("no chapter is given out to lay out");
    };
    let chapter = to_lay_out.chapter;
    let held = chapters.hold(LaidOutChapter {
        chapter,
        setup_number: to_lay_out.setup_number,
        pages: Vec::new(),
    });
    assert!(held.is_ok());
    chapter
}

#[test]
fn worker_drops_old_pages_once_chapter_asked_for_is_given_out() {
    let mut chapters = Chapters::new(3);
    chapters.lay_out_for(setup_with(TEXT_SIZE));
    assert_eq!(laid_out_by_hand(&mut chapters), ChapterIndex(0));
    chapters.lay_out_for(setup_with(LARGER_TEXT_SIZE));
    assert!(matches!(
        chapters.take_next_work(),
        Some(Work::LayOut(ChapterToLayOut {
            chapter: ChapterIndex(0),
            ..
        }))
    ));
    assert!(matches!(chapters.take_next_work(), Some(Work::Drop(_))));
}

fn does_it_come_true(mut is_it_true: impl FnMut() -> bool) -> bool {
    let asked_at = Instant::now();
    while asked_at.elapsed() < PATIENCE_FOR_WORKER {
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
        &resources_with(FixedWidthMeasurer, FOUR_WORKERS),
    );
    laid_out_book.lay_out_for(setup_with(TEXT_SIZE));
    let shared = Arc::downgrade(&laid_out_book.shared);
    drop(laid_out_book);
    assert!(does_it_come_true(|| shared.upgrade().is_none()));
}

#[test]
fn chapter_past_book_end_is_no_chapter() {
    let book = BookOnOneThread::laid_out_whole("three-chapters");
    assert!(matches!(
        book.laid_out_book
            .pages_of(ChapterIndex(book.chapter_count)),
        Err(NoSuchChapter)
    ));
}

fn asked_for(chapter: usize) -> NotLaidOutYet {
    NotLaidOutYet {
        chapter: ChapterIndex(chapter),
    }
}

#[test]
fn no_other_chapter_is_given_out_to_lay_out_while_chapter_asked_for_is_in_work() {
    let chapter_count = 3;
    let mut chapters = Chapters::new(chapter_count);
    chapters.lay_out_for(setup_with(TEXT_SIZE));
    let AskedChapter::ToLayOut(given_out) = chapters.take_chapter_asked_for(asked_for(1)) else {
        panic!("the chapter asked for is not given out");
    };
    assert_eq!(given_out.chapter, ChapterIndex(1));
    while let Some(work) = chapters.take_next_work() {
        assert!(!matches!(work, Work::LayOut(_)));
    }
}

#[test]
fn chapter_asked_for_while_in_work_is_awaited() {
    let mut chapters = Chapters::new(3);
    chapters.lay_out_for(setup_with(TEXT_SIZE));
    assert!(matches!(
        chapters.take_chapter_asked_for(asked_for(1)),
        AskedChapter::ToLayOut(_)
    ));
    assert!(matches!(
        chapters.take_chapter_asked_for(asked_for(1)),
        AskedChapter::InWork
    ));
}

#[test]
#[should_panic(expected = "before it is laid out for any page setup")]
fn pages_asked_for_before_any_page_setup_are_caller_mistake() {
    let book = BookOnOneThread::open("three-chapters");
    book.page_holding(start_of(0));
}

const PATIENCE_FOR_WORKER: Duration = Duration::from_secs(5);
const TIME_BETWEEN_TWO_LOOKS: Duration = Duration::from_millis(1);
const TIME_WAITING_CALLER_IS_WATCHED: Duration = Duration::from_millis(50);

#[derive(Clone)]
struct GatedMeasurer {
    is_gate_open: Arc<AtomicBool>,
    threads_at_gate: Arc<AtomicUsize>,
}

impl GatedMeasurer {
    fn closed() -> GatedMeasurer {
        GatedMeasurer {
            is_gate_open: Arc::new(AtomicBool::new(false)),
            threads_at_gate: Arc::new(AtomicUsize::new(0)),
        }
    }

    fn open(&self) {
        self.is_gate_open.store(true, Ordering::SeqCst);
    }

    fn do_threads_reach_it(&self, thread_count: usize) -> bool {
        does_it_come_true(|| self.threads_at_gate.load(Ordering::SeqCst) == thread_count)
    }
}

impl Measurer for GatedMeasurer {
    fn width_of(&self, text: &str, style: TextStyle) -> Pixels {
        self.threads_at_gate.fetch_add(1, Ordering::SeqCst);
        while !self.is_gate_open.load(Ordering::SeqCst) {
            thread::sleep(TIME_BETWEEN_TWO_LOOKS);
        }
        self.threads_at_gate.fetch_sub(1, Ordering::SeqCst);
        FixedWidthMeasurer.width_of(text, style)
    }

    fn font_metrics(&self, style: TextStyle) -> FontMetrics {
        FixedWidthMeasurer.font_metrics(style)
    }
}

#[test]
fn chapter_asked_for_while_worker_lays_out_another_is_laid_out_on_calling_thread() {
    let gate = GatedMeasurer::closed();
    let laid_out_book = LaidOutBook::of(
        opened("three-chapters"),
        &resources_with(gate.clone(), ONE_WORKER),
    );
    laid_out_book.lay_out_for(setup_with(TEXT_SIZE));
    let is_first_chapter_in_work = gate.do_threads_reach_it(1);
    let (pages, is_chapter_asked_for_in_work) = thread::scope(|scope| {
        let asked = scope.spawn(|| laid_out_book.pages_of(ChapterIndex(2)));
        let is_in_work = gate.do_threads_reach_it(2);
        gate.open();
        (asked.join().unwrap(), is_in_work)
    });
    assert!(is_first_chapter_in_work);
    assert!(is_chapter_asked_for_in_work);
    assert!(!pages.unwrap().is_empty());
}

#[test]
fn answer_waits_for_worker_that_lays_out_its_chapter() {
    let gate = GatedMeasurer::closed();
    let laid_out_book = LaidOutBook::of(
        opened("three-chapters"),
        &resources_with(gate.clone(), ONE_WORKER),
    );
    laid_out_book.lay_out_for(setup_with(TEXT_SIZE));
    let is_first_chapter_in_work = gate.do_threads_reach_it(1);
    let (pages, gate_while_caller_waits) = thread::scope(|scope| {
        let asked = scope.spawn(|| laid_out_book.pages_of(ChapterIndex(0)));
        thread::sleep(TIME_WAITING_CALLER_IS_WATCHED);
        let threads_at_gate = gate.threads_at_gate.load(Ordering::SeqCst);
        let is_still_waiting = !asked.is_finished();
        gate.open();
        (asked.join().unwrap(), (threads_at_gate, is_still_waiting))
    });
    assert!(is_first_chapter_in_work);
    assert_eq!(gate_while_caller_waits, (1, true));
    assert!(!pages.unwrap().is_empty());
}

const WIDTHS_ASKED_BEFORE_CHAPTER_LAYOUT: usize = 1;

struct MeasurerThatPanicsOnce {
    widths_asked: Arc<AtomicUsize>,
}

impl Measurer for MeasurerThatPanicsOnce {
    fn width_of(&self, text: &str, style: TextStyle) -> Pixels {
        let widths_asked_before = self.widths_asked.fetch_add(1, Ordering::Relaxed);
        assert_ne!(
            widths_asked_before, WIDTHS_ASKED_BEFORE_CHAPTER_LAYOUT,
            "the measurer of a test panics once"
        );
        FixedWidthMeasurer.width_of(text, style)
    }

    fn font_metrics(&self, style: TextStyle) -> FontMetrics {
        FixedWidthMeasurer.font_metrics(style)
    }
}

#[test]
fn chapter_whose_layout_panics_shows_unreadable_chapter_notice_and_work_goes_on() {
    let book = opened("three-chapters");
    let chapter_count = book.chapter_count();
    let widths_asked = Arc::new(AtomicUsize::new(0));
    let resources = Resources {
        measurer_maker: Arc::new(move |_, _| {
            Box::new(MeasurerThatPanicsOnce {
                widths_asked: widths_asked.clone(),
            })
        }),
        threads: NO_WORKER,
    };
    let laid_out_book = LaidOutBook::of(book, &resources);
    laid_out_book.lay_out_for(setup_with(TEXT_SIZE));
    let Ok(first_chapter_pages) = laid_out_book.pages_of(ChapterIndex(0)) else {
        panic!("the first chapter is not laid out");
    };
    let first_chapter_words: Vec<&str> = first_chapter_pages
        .iter()
        .flat_map(|page| &page.lines)
        .flat_map(|line| &line.words)
        .map(|word| word.text.as_str())
        .collect();
    assert_eq!(first_chapter_words.join(" "), UNREADABLE_CHAPTER_NOTICE);
    for chapter in 1..chapter_count {
        let Ok(pages) = laid_out_book.pages_of(ChapterIndex(chapter)) else {
            panic!("a later chapter is not laid out");
        };
        assert!(!pages.is_empty());
    }
}

#[test]
fn place_some_chapters_away_is_chapter_start() {
    let book = BookOnOneThread::laid_out_whole("three-chapters");
    let last_page_in_first_chapter = book.last_page_start_of(0);
    assert_eq!(
        book.place_chapters_away(last_page_in_first_chapter, 2, Direction::Forward),
        start_of(2)
    );
    let last_page_in_last_chapter = book.last_page_start_of(2);
    assert_eq!(
        book.place_chapters_away(last_page_in_last_chapter, 1, Direction::Back),
        start_of(1)
    );
}

#[test]
fn chapters_away_count_only_non_empty_chapters() {
    let book = BookOnOneThread::laid_out_whole("empty-chapters");
    let empty_chapter = book.empty_chapter_between_non_empty_ones();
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
fn chapters_away_stop_at_both_book_ends() {
    let book = BookOnOneThread::laid_out_whole("three-chapters");
    let more_chapters_than_book_has = 9;
    assert_eq!(
        book.place_chapters_away(start_of(0), more_chapters_than_book_has, Direction::Forward),
        start_of(2)
    );
    let place_in_last_chapter = book.last_page_start_of(2);
    assert_eq!(
        book.place_chapters_away(place_in_last_chapter, 1, Direction::Forward),
        place_in_last_chapter
    );
    assert_eq!(
        book.place_chapters_away(start_of(0), 1, Direction::Back),
        start_of(0)
    );
}

#[test]
fn anchor_has_its_place_before_any_layout() {
    let book = BookOnOneThread::open("links");
    let Some(place) = book.anchor_place(1, "lighthouse") else {
        panic!("the anchor has no place");
    };
    assert_eq!(place.chapter, ChapterIndex(1));
    assert!(place.distance_from_chapter_start > CharacterCount(0));
}

#[test]
fn anchor_that_its_chapter_does_not_hold_has_no_place() {
    let book = BookOnOneThread::laid_out_whole("links");
    assert_eq!(book.anchor_place(1, "torn-note"), None);
}

#[test]
fn chapter_lengths_come_before_any_layout() {
    let book = BookOnOneThread::open("empty-chapters");
    let chapter_lengths = book.laid_out_book.chapter_lengths();
    assert_eq!(chapter_lengths.len(), book.chapter_count);
    book.lay_out_whole_for(setup_with(TEXT_SIZE));
    let empty_chapter = book.empty_chapter_between_non_empty_ones();
    assert_eq!(chapter_lengths[empty_chapter], CharacterCount(0));
    assert!(chapter_lengths[empty_chapter + 1] > CharacterCount(0));
}

#[test]
fn chapter_lengths_lay_out_no_chapter() {
    let book = BookOnOneThread::open("three-chapters");
    book.laid_out_book.lay_out_for(setup_with(TEXT_SIZE));
    book.laid_out_book.chapter_lengths();
    assert!((0..book.chapter_count).all(|chapter| !book.is_laid_out(chapter)));
}

fn place_in(chapter: usize, distance_from_chapter_start: usize) -> Place {
    Place {
        chapter: ChapterIndex(chapter),
        distance_from_chapter_start: CharacterCount(distance_from_chapter_start),
    }
}

#[test]
fn text_between_places_in_several_chapters_needs_no_layout() {
    let book = BookOnOneThread::open("three-chapters");
    let from_harbour_to_island = place_in(0, "The ".len())..place_in(2, "The".len());
    let text = book.laid_out_book.text_between(&from_harbour_to_island);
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

fn first_word_of(book: &BookOnOneThread) -> WordPoint {
    let word = book.page_holding(start_of(0)).page.lines[0].words[0].clone();
    WordPoint {
        left: word.left,
        word,
    }
}

fn end_of(point: &WordPoint) -> WordPoint {
    WordPoint {
        left: point.word.left + point.word.width,
        word: point.word.clone(),
    }
}

#[test]
fn character_under_point_is_measured_on_calling_thread() {
    let book = BookOnOneThread::open("three-chapters");
    book.laid_out_book.lay_out_for(setup_with(TEXT_SIZE));
    let word_start = first_word_of(&book);
    assert_eq!(
        book.laid_out_book.character_under(&word_start),
        Some(CharacterCount(0))
    );
    assert!(!book.is_laid_out(1));
}

#[test]
fn character_under_word_end_is_its_last_character() {
    let book = BookOnOneThread::laid_out_whole("three-chapters");
    let word_start = first_word_of(&book);
    let word_end = end_of(&word_start);
    let last_character = CharacterCount(word_start.word.text.chars().count() - 1);
    assert_eq!(
        book.laid_out_book.character_under(&word_end),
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
fn search_finds_every_match_in_book_before_any_layout() {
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
const SEARCHED_TEXT_MATCH_COUNT: usize = 16;

fn match_in(chapter: usize) -> Match {
    Match {
        chapter: ChapterIndex(chapter),
        characters: CharacterCount(0)..CharacterCount(SEARCHED_TEXT.len()),
    }
}

fn chapter_given_out_to_search(chapters: &mut Chapters) -> ChapterToSearch {
    match chapters.take_next_work() {
        Some(Work::Search(to_search)) => to_search,
        Some(Work::LayOut(_) | Work::Drop(_) | Work::Read(_)) | None => {
            panic!("no chapter is given out to search")
        }
    }
}

#[test]
fn worker_searches_chapters_and_then_reads_them_before_any_page_setup() {
    let mut chapters = Chapters::new(2);
    chapters.start_search(searched(SEARCHED_TEXT));
    for chapter in 0..2 {
        assert_eq!(
            chapter_given_out_to_search(&mut chapters).chapter,
            ChapterIndex(chapter)
        );
    }
    for chapter in 0..2 {
        assert!(matches!(
            chapters.take_next_work(),
            Some(Work::Read(read)) if read == ChapterIndex(chapter)
        ));
    }
    assert!(chapters.take_next_work().is_none());
}

#[test]
fn workers_read_every_chapter_before_they_lay_out_rest() {
    let mut chapters = Chapters::new(3);
    chapters.lay_out_for(setup_with(TEXT_SIZE));
    assert_eq!(laid_out_by_hand(&mut chapters), ChapterIndex(0));
    for chapter in 1..3 {
        assert!(matches!(
            chapters.take_next_work(),
            Some(Work::Read(read)) if read == ChapterIndex(chapter)
        ));
    }
    assert!(matches!(chapters.take_next_work(), Some(Work::LayOut(_))));
}

const NARROW_WINDOW_WIDTH: Pixels = Pixels(300.0);

fn narrow_window_setup() -> PageSetup {
    let mut setup = setup_with(TEXT_SIZE);
    setup.dimensions.window_width = NARROW_WINDOW_WIDTH;
    setup
}

#[test]
fn layout_and_search_share_content_that_first_one_reads() {
    let mut chapters = Chapters::new(1);
    chapters.lay_out_for(setup_with(TEXT_SIZE));
    chapters.start_search(searched(SEARCHED_TEXT));
    let Some(Work::LayOut(to_lay_out)) = chapters.take_next_work() else {
        panic!("the chapter asked for is not given out");
    };
    let to_search = chapter_given_out_to_search(&mut chapters);
    let layout_content = chapters.content_of(to_lay_out.chapter).unwrap();
    let search_content = chapters.content_of(to_search.chapter).unwrap();
    let times_read = AtomicUsize::new(0);
    let read = || {
        times_read.fetch_add(1, Ordering::Relaxed);
        thread::sleep(TIME_BETWEEN_TWO_LOOKS);
        Some(Arc::new(Chapter::default()))
    };
    let (laid_out_chapter, searched_chapter) = thread::scope(|scope| {
        let layout = scope.spawn(|| layout_content.get_or_init(read).clone().unwrap());
        let search = scope.spawn(|| search_content.get_or_init(read).clone().unwrap());
        (layout.join().unwrap(), search.join().unwrap())
    });
    assert_eq!(times_read.load(Ordering::Relaxed), 1);
    assert!(Arc::ptr_eq(&laid_out_chapter, &searched_chapter));
}

#[test]
fn content_is_kept_through_every_new_page_setup() {
    let mut chapters = Chapters::new(1);
    chapters.lay_out_for(setup_with(TEXT_SIZE));
    let read = Arc::new(Chapter::default());
    chapters
        .content_of(ChapterIndex(0))
        .unwrap()
        .get_or_init(|| Some(read.clone()));
    let kept = |chapters: &Chapters| {
        chapters
            .content_of(ChapterIndex(0))
            .unwrap()
            .get()
            .cloned()
            .flatten()
            .is_some_and(|content| Arc::ptr_eq(&content, &read))
    };
    chapters.lay_out_for(setup_with(LARGER_TEXT_SIZE));
    assert!(kept(&chapters));
    chapters.lay_out_for(narrow_window_setup());
    assert!(kept(&chapters));
}

#[test]
fn place_shows_same_text_after_new_text_size_and_in_narrow_window() {
    let book = BookOnOneThread::laid_out_whole("css-short-list");
    let around_hidden_paragraph = place_in(0, 100)..place_in(0, 200);
    let text = || book.laid_out_book.text_between(&around_hidden_paragraph);
    let first_text = text();
    assert!(first_text.contains("A wide column shows"));
    book.lay_out_whole_for(setup_with(LARGER_TEXT_SIZE));
    assert_eq!(text(), first_text);
    book.lay_out_whole_for(narrow_window_setup());
    assert_eq!(text(), first_text);
}

#[test]
fn search_finds_same_matches_after_new_page_setup() {
    let book = BookOnOneThread::laid_out_whole("css-short-list");
    let pilot = searched("pilot");
    let first_matches = every_match(&book.laid_out_book.matches_of(&pilot));
    assert_eq!(first_matches.len(), 1);
    book.laid_out_book.lay_out_for(narrow_window_setup());
    assert_eq!(
        every_match(&book.laid_out_book.matches_of(&pilot)),
        first_matches
    );
}

#[test]
fn match_is_found_by_index_and_index_by_place() {
    let book = BookOnOneThread::laid_out_whole("three-chapters");
    let matches = book.laid_out_book.matches_of(&searched(SEARCHED_TEXT));
    assert_eq!(matches.count(), SEARCHED_TEXT_MATCH_COUNT);
    for (index, found) in every_match(&matches).iter().enumerate() {
        assert_eq!(matches.index_of(found), Some(index));
        assert_eq!(matches.count_before(found.place()), index);
    }
    assert_eq!(matches.at(matches.count()), None);
    assert_eq!(matches.index_of(&match_in(0)), None);
    let after_book = start_of(book.chapter_count);
    assert_eq!(matches.count_before(after_book), matches.count());
}

#[test]
fn first_match_from_place_after_every_match_is_first_in_book() {
    let book = BookOnOneThread::laid_out_whole("three-chapters");
    let matches = book.laid_out_book.matches_of(&searched("island"));
    let last_chapter_end = Place {
        chapter: ChapterIndex(2),
        distance_from_chapter_start: CharacterCount(usize::MAX),
    };
    assert_eq!(matches.count(), 2);
    assert_eq!(matches.first_from(last_chapter_end), matches.at(0));
}

#[test]
fn search_on_worker_threads_finds_every_match_during_and_after_layout() {
    let laid_out_book = LaidOutBook::of(
        opened("three-chapters"),
        &resources_with(FixedWidthMeasurer, FOUR_WORKERS),
    );
    let text = searched(SEARCHED_TEXT);
    laid_out_book.lay_out_for(setup_with(TEXT_SIZE));
    assert_eq!(
        laid_out_book.matches_of(&text).count(),
        SEARCHED_TEXT_MATCH_COUNT
    );
    for chapter in 0..3 {
        assert!(laid_out_book.pages_of(ChapterIndex(chapter)).is_ok());
    }
    assert_eq!(
        laid_out_book.matches_of(&text).count(),
        SEARCHED_TEXT_MATCH_COUNT
    );
}

#[test]
fn every_answer_comes_with_worker_threads() {
    let on_workers = LaidOutBook::of(
        opened("links"),
        &resources_with(FixedWidthMeasurer, FOUR_WORKERS),
    );
    let on_one_thread = LaidOutBook::of(
        opened("links"),
        &resources_with(FixedWidthMeasurer, NO_WORKER),
    );
    let lighthouse = AnchorName("lighthouse".to_string());
    for book in [&on_workers, &on_one_thread] {
        book.lay_out_for(setup_with(TEXT_SIZE));
    }
    let answers = |book: &LaidOutBook| {
        let page = book.page_holding(start_of(1)).ok().map(|page| page.start());
        let turned = book.place_pages_away(start_of(0), PageCount(3), Direction::Forward);
        let chapters_away =
            book.place_chapters_away(start_of(0), ChapterCount(1), Direction::Forward);
        let anchor = book.anchor_place(ChapterIndex(1), &lighthouse);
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
