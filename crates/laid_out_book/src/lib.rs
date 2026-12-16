mod held_chapters;
mod search;
mod text_between;
mod widths_of_words;
mod work;

use std::ops::{Deref, Range};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};

use book::Book;
use content::{AnchorName, ChapterIndex, CharacterCount, Column, Place};
use layout::{Measurer, Page, PageSettings, Pixels, Word};

use held_chapters::{
    ContentForAColumn, HeldChapters, HeldContent, NotLaidOutYet, NumberOfTheSettings,
};
pub use search::{Match, Matches, MatchesSoFar, SearchedText};
use text_between::text_between;
pub use work::{ByHand, PieceOfWork, Threads, Wait, Work, Workers};

const WORDS_FOR_A_CHAPTER_THAT_CANNOT_BE_READ: &str = "this chapter cannot be read";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FontFamiliesOfThePage {
    pub reading: String,
    pub code: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SettingsOfTheLayout {
    pub page: PageSettings,
    pub text_size: Pixels,
    pub column_width_in_characters: usize,
    pub fonts: FontFamiliesOfThePage,
}

pub type MakerOfMeasurers =
    Arc<dyn Fn(&FontFamiliesOfThePage) -> Box<dyn Measurer + Send> + Send + Sync>;

#[derive(Clone)]
pub struct Signal(Arc<dyn Fn() + Send + Sync>);

impl Signal {
    pub fn raising(raise: impl Fn() + Send + Sync + 'static) -> Signal {
        Signal(Arc::new(raise))
    }

    fn raise(&self) {
        (self.0)();
    }
}

#[derive(Clone)]
pub struct WorkOfLaidOutBooks {
    pub measurers: MakerOfMeasurers,
    pub signal: Signal,
    pub workers: Arc<dyn Workers>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Answer<T> {
    Ready(T),
    NotYet,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PageCount(pub usize);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ChapterCount(pub usize);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Direction {
    Forward,
    Back,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EveryChapterIsEmpty;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NoSuchChapter;

#[derive(Clone)]
pub struct SharedPage {
    pages_of_the_chapter: Arc<[Page]>,
    index_in_the_chapter: usize,
}

impl SharedPage {
    pub fn is_the_same_page_as(&self, other: &SharedPage) -> bool {
        Arc::ptr_eq(&self.pages_of_the_chapter, &other.pages_of_the_chapter)
            && self.index_in_the_chapter == other.index_in_the_chapter
    }
}

impl Deref for SharedPage {
    type Target = Page;

    fn deref(&self) -> &Page {
        &self.pages_of_the_chapter[self.index_in_the_chapter]
    }
}

#[derive(Clone)]
pub struct PageOfTheBook {
    pub chapter: ChapterIndex,
    pub characters: Range<CharacterCount>,
    pub page: SharedPage,
}

impl PageOfTheBook {
    pub fn start(&self) -> Place {
        Place {
            chapter: self.chapter,
            characters_from_chapter_start: self.characters.start,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct PointOfAWord {
    pub word: Word,
    pub left: Pixels,
}

pub struct LaidOutBook {
    shared: Arc<Shared>,
}

pub(crate) struct Shared {
    pub(crate) book: Arc<Book>,
    pub(crate) measurers: MakerOfMeasurers,
    pub(crate) signal: Signal,
    held_chapters: Mutex<HeldChapters>,
    pub(crate) has_work_or_is_closed: Condvar,
}

impl Shared {
    pub(crate) fn held_chapters(&self) -> MutexGuard<'_, HeldChapters> {
        self.held_chapters
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }

    pub(crate) fn content_for(
        &self,
        chapter: ChapterIndex,
        number_of_the_settings: NumberOfTheSettings,
        column: Column,
    ) -> Option<Arc<ContentForAColumn>> {
        let held_content =
            self.held_chapters()
                .content_for(chapter, number_of_the_settings, column);
        let HeldContent {
            content,
            content_of_another_column,
        } = held_content?;
        drop(content_of_another_column);
        Some(content)
    }
}

impl LaidOutBook {
    pub fn of(book: Arc<Book>, work: &WorkOfLaidOutBooks) -> LaidOutBook {
        let shared = Arc::new(Shared {
            held_chapters: Mutex::new(HeldChapters::of_chapters(book.chapter_count())),
            book,
            measurers: work.measurers.clone(),
            signal: work.signal.clone(),
            has_work_or_is_closed: Condvar::new(),
        });
        work.workers.start_on(Work::of(shared.clone()));
        LaidOutBook { shared }
    }

    pub fn lay_out_for(&self, settings: SettingsOfTheLayout) {
        self.shared.held_chapters().lay_out_for(settings);
        self.shared.has_work_or_is_closed.notify_all();
    }

    fn answer<T>(&self, ask: impl FnOnce(&HeldChapters) -> Result<T, NotLaidOutYet>) -> Answer<T> {
        let mut held_chapters = self.shared.held_chapters();
        let answer = ask(&held_chapters);
        let answer = held_chapters.answer(answer);
        drop(held_chapters);
        if matches!(answer, Answer::NotYet) {
            self.shared.has_work_or_is_closed.notify_all();
        }
        answer
    }

    pub fn page_holding(&self, place: Place) -> Answer<Result<PageOfTheBook, EveryChapterIsEmpty>> {
        self.answer(|held_chapters| {
            let Some(page) = held_chapters.page_holding(place)? else {
                return Ok(Err(EveryChapterIsEmpty));
            };
            let start_of_the_next_page = page
                .pages_of_the_chapter
                .get(page.index_in_the_chapter + 1)
                .map_or(CharacterCount(usize::MAX), |next_page| next_page.start);
            Ok(Ok(PageOfTheBook {
                chapter: page.chapter,
                characters: page.start()..start_of_the_next_page,
                page: SharedPage {
                    pages_of_the_chapter: page.pages_of_the_chapter,
                    index_in_the_chapter: page.index_in_the_chapter,
                },
            }))
        })
    }

    pub fn place_pages_away(
        &self,
        place: Place,
        pages: PageCount,
        direction: Direction,
    ) -> Answer<Place> {
        self.answer(|held_chapters| held_chapters.place_pages_away(place, pages, direction))
    }

    pub fn place_chapters_away(
        &self,
        place: Place,
        chapters: ChapterCount,
        direction: Direction,
    ) -> Answer<Place> {
        self.answer(|held_chapters| held_chapters.place_chapters_away(place, chapters, direction))
    }

    pub fn place_of_anchor(
        &self,
        chapter: ChapterIndex,
        anchor: &AnchorName,
    ) -> Answer<Option<Place>> {
        self.answer(|held_chapters| held_chapters.place_of_anchor(chapter, anchor))
    }

    pub fn chapter_lengths(&self) -> Answer<Vec<CharacterCount>> {
        match self.shared.held_chapters().chapter_lengths() {
            Some(chapter_lengths) => Answer::Ready(chapter_lengths),
            None => Answer::NotYet,
        }
    }

    pub fn matches_of(&self, text: &SearchedText, from: Place) -> MatchesSoFar {
        let matches_so_far = self.shared.held_chapters().matches_of(text, from);
        if !matches_so_far.is_the_whole_book_searched {
            self.shared.has_work_or_is_closed.notify_all();
        }
        matches_so_far
    }

    pub fn text_between(&self, places: &Range<Place>) -> Answer<String> {
        match self.answer(|held_chapters| held_chapters.contents_between(places)) {
            Answer::Ready(contents) => Answer::Ready(text_between(places, &contents)),
            Answer::NotYet => Answer::NotYet,
        }
    }

    pub fn character_under(&self, point: &PointOfAWord) -> Answer<Option<CharacterCount>> {
        let answer = self.shared.held_chapters().character_under(point);
        if matches!(answer, Answer::NotYet) {
            self.shared.has_work_or_is_closed.notify_all();
        }
        answer
    }

    pub fn pages_of(&self, chapter: ChapterIndex) -> Answer<Result<Arc<[Page]>, NoSuchChapter>> {
        self.answer(|held_chapters| {
            if !held_chapters.has_chapter(chapter) {
                return Ok(Err(NoSuchChapter));
            }
            held_chapters.pages_of(chapter).map(Ok)
        })
    }
}

impl Drop for LaidOutBook {
    fn drop(&mut self) {
        self.shared.held_chapters().close();
        self.shared.has_work_or_is_closed.notify_all();
    }
}

#[cfg(test)]
mod tests;
