mod held_chapters;
mod search;
mod text_between;
mod widths_of_words;
mod workers;

use std::ops::{Deref, Range};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, OnceLock, PoisonError};

use book::Book;
use content::{AnchorName, Chapter, ChapterIndex, CharacterCount, Place};
use layout::{
    Measurer, Page, PageSettings, Pixels, Word, character_at, column_of_window, lay_out,
    lay_out_notice,
};

use held_chapters::{AskedChapter, ChapterToLayOut, HeldChapters, LaidOutChapter, NotLaidOutYet};
use search::SearchOfTheBook;
pub use search::{Match, Matches, SearchedText};
use text_between::{ContentOfAChapter, text_between};

const WORDS_FOR_A_CHAPTER_THAT_CANNOT_BE_READ: &str = "this chapter cannot be read";
const PAGES_ASKED_FOR_BEFORE_ANY_SETTINGS: &str =
    "a laid-out book is asked for pages before it is laid out for any settings";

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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ThreadCount(pub usize);

#[derive(Clone)]
pub struct WorkOfLaidOutBooks {
    pub measurers: MakerOfMeasurers,
    pub threads: ThreadCount,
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

pub(crate) struct MeasurerOfFonts {
    fonts: FontFamiliesOfThePage,
    measurer: Box<dyn Measurer + Send>,
}

fn measurer_of<'a>(
    fonts: &FontFamiliesOfThePage,
    held_measurer: &'a mut Option<MeasurerOfFonts>,
    measurers: &MakerOfMeasurers,
) -> &'a (dyn Measurer + Send) {
    let is_measurer_of_these_fonts = held_measurer
        .as_ref()
        .is_some_and(|of_fonts| of_fonts.fonts == *fonts);
    if !is_measurer_of_these_fonts {
        *held_measurer = None;
    }
    &*held_measurer
        .get_or_insert_with(|| MeasurerOfFonts {
            fonts: fonts.clone(),
            measurer: measurers(fonts),
        })
        .measurer
}

pub struct LaidOutBook {
    shared: Arc<Shared>,
    measurer_of_the_calling_thread: Mutex<Option<MeasurerOfFonts>>,
    chapter_lengths: OnceLock<Vec<CharacterCount>>,
}

pub(crate) struct Shared {
    book: Arc<Book>,
    measurers: MakerOfMeasurers,
    held_chapters: Mutex<HeldChapters>,
    has_work_or_is_closed: Condvar,
    has_new_pages: Condvar,
}

impl Shared {
    pub(crate) fn held_chapters(&self) -> MutexGuard<'_, HeldChapters> {
        self.held_chapters
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }

    pub(crate) fn wait_for_work<'a>(
        &'a self,
        held_chapters: MutexGuard<'a, HeldChapters>,
    ) -> MutexGuard<'a, HeldChapters> {
        self.has_work_or_is_closed
            .wait(held_chapters)
            .unwrap_or_else(PoisonError::into_inner)
    }

    pub(crate) fn read(&self, chapter: ChapterIndex) -> Option<Arc<Chapter>> {
        let content = self.held_chapters().content_of(chapter)?;
        content
            .get_or_init(|| {
                catch_unwind(AssertUnwindSafe(|| {
                    self.book.chapter(chapter).ok().map(Arc::new)
                }))
                .ok()
                .flatten()
            })
            .clone()
    }

    pub(crate) fn search_chapter(&self, search: &SearchOfTheBook, chapter: ChapterIndex) {
        let matches = catch_unwind(AssertUnwindSafe(|| {
            self.read(chapter).map_or_else(Vec::new, |content| {
                search.text().matches_in(chapter, &content.block_texts())
            })
        }))
        .unwrap_or_default();
        search.hold(chapter, matches.into());
    }

    pub(crate) fn lay_out(
        &self,
        to_lay_out: ChapterToLayOut,
        held_measurer: &mut Option<MeasurerOfFonts>,
    ) {
        let laid_out = catch_unwind(AssertUnwindSafe(|| {
            self.pages_of(&to_lay_out, held_measurer)
        }));
        let pages = laid_out.unwrap_or_else(|_| {
            *held_measurer = None;
            Vec::new()
        });
        let out_of_date = self
            .held_chapters()
            .hold(LaidOutChapter {
                chapter: to_lay_out.chapter,
                number_of_the_settings: to_lay_out.number_of_the_settings,
                pages,
            })
            .err();
        self.has_work_or_is_closed.notify_all();
        self.has_new_pages.notify_all();
        drop(out_of_date);
    }

    fn pages_of(
        &self,
        to_lay_out: &ChapterToLayOut,
        held_measurer: &mut Option<MeasurerOfFonts>,
    ) -> Vec<Page> {
        let settings = &to_lay_out.settings;
        let measurer_of_the_fonts = measurer_of(&settings.fonts, held_measurer, &self.measurers);
        let measurer = &to_lay_out
            .widths_of_words
            .remembering(measurer_of_the_fonts);
        let column = column_of_window(
            settings.page.window_width,
            settings.text_size,
            settings.column_width_in_characters,
            measurer,
        );
        let pages_of_the_notice = || {
            lay_out_notice(
                WORDS_FOR_A_CHAPTER_THAT_CANNOT_BE_READ,
                column,
                &settings.page,
                measurer,
            )
        };
        let laid_out = catch_unwind(AssertUnwindSafe(|| match self.read(to_lay_out.chapter) {
            Some(chapter) => lay_out(&chapter, column, &settings.page, measurer),
            None => pages_of_the_notice(),
        }));
        let did_the_layout_panic = laid_out.is_err();
        let pages = laid_out.unwrap_or_else(|_| pages_of_the_notice());
        if did_the_layout_panic {
            *held_measurer = None;
        }
        pages
    }
}

impl LaidOutBook {
    pub fn of(book: Arc<Book>, work: &WorkOfLaidOutBooks) -> LaidOutBook {
        let shared = Arc::new(Shared {
            held_chapters: Mutex::new(HeldChapters::of_chapters(book.chapter_count())),
            book,
            measurers: work.measurers.clone(),
            has_work_or_is_closed: Condvar::new(),
            has_new_pages: Condvar::new(),
        });
        workers::start(&shared, work.threads);
        LaidOutBook {
            shared,
            measurer_of_the_calling_thread: Mutex::new(None),
            chapter_lengths: OnceLock::new(),
        }
    }

    pub fn lay_out_for(&self, settings: SettingsOfTheLayout) {
        self.shared.held_chapters().lay_out_for(settings);
        self.shared.has_work_or_is_closed.notify_all();
        self.shared.has_new_pages.notify_all();
    }

    fn answer<T>(&self, ask: impl Fn(&HeldChapters) -> Result<T, NotLaidOutYet>) -> T {
        let mut held_chapters = self.shared.held_chapters();
        loop {
            let not_laid_out_yet = match ask(&held_chapters) {
                Ok(answer) => return answer,
                Err(not_laid_out_yet) => not_laid_out_yet,
            };
            match held_chapters.take_chapter_asked_for(not_laid_out_yet) {
                AskedChapter::ToLayOut(to_lay_out) => {
                    drop(held_chapters);
                    let mut held_measurer = self
                        .measurer_of_the_calling_thread
                        .lock()
                        .unwrap_or_else(PoisonError::into_inner);
                    self.shared.lay_out(to_lay_out, &mut held_measurer);
                    drop(held_measurer);
                    held_chapters = self.shared.held_chapters();
                }
                AskedChapter::InWork => {
                    held_chapters = self
                        .shared
                        .has_new_pages
                        .wait(held_chapters)
                        .unwrap_or_else(PoisonError::into_inner);
                }
                AskedChapter::WithNoSettings => panic!("{PAGES_ASKED_FOR_BEFORE_ANY_SETTINGS}"),
            }
        }
    }

    pub fn page_holding(&self, place: Place) -> Result<PageOfTheBook, EveryChapterIsEmpty> {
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

    pub fn place_pages_away(&self, place: Place, pages: PageCount, direction: Direction) -> Place {
        self.answer(|held_chapters| held_chapters.place_pages_away(place, pages, direction))
    }

    pub fn place_chapters_away(
        &self,
        place: Place,
        chapters: ChapterCount,
        direction: Direction,
    ) -> Place {
        self.answer(|held_chapters| held_chapters.place_chapters_away(place, chapters, direction))
    }

    pub fn pages_of(&self, chapter: ChapterIndex) -> Result<Arc<[Page]>, NoSuchChapter> {
        self.answer(|held_chapters| {
            if !held_chapters.has_chapter(chapter) {
                return Ok(Err(NoSuchChapter));
            }
            held_chapters.pages_of(chapter).map(Ok)
        })
    }

    pub fn place_of_anchor(&self, chapter: ChapterIndex, anchor: &AnchorName) -> Option<Place> {
        let start_of_the_chapter = Place {
            chapter,
            characters_from_chapter_start: CharacterCount(0),
        };
        let Some(content) = self.shared.read(chapter) else {
            return Some(start_of_the_chapter);
        };
        content
            .anchors
            .iter()
            .find(|anchor_of_the_chapter| anchor_of_the_chapter.name == *anchor)
            .map(|anchor_of_the_chapter| Place {
                chapter,
                characters_from_chapter_start: anchor_of_the_chapter.characters_from_chapter_start,
            })
    }

    fn read_every_chapter(&self) {
        loop {
            let chapter = self.shared.held_chapters().take_chapter_to_read();
            let Some(chapter) = chapter else {
                return;
            };
            self.shared.read(chapter);
        }
    }

    pub fn chapter_lengths(&self) -> Vec<CharacterCount> {
        self.chapter_lengths
            .get_or_init(|| {
                self.read_every_chapter();
                (0..self.shared.book.chapter_count())
                    .map(|chapter| {
                        self.shared
                            .read(ChapterIndex(chapter))
                            .map_or(CharacterCount(0), |content| content.length())
                    })
                    .collect()
            })
            .clone()
    }

    pub fn matches_of(&self, text: &SearchedText) -> Matches {
        let search = self.shared.held_chapters().start_search(text.clone());
        self.shared.has_work_or_is_closed.notify_all();
        while let Some(chapter) = search.take_chapter_to_search() {
            self.shared.search_chapter(&search, chapter);
        }
        let matches = search.wait_for_every_chapter();
        self.shared.held_chapters().end_search(&search);
        matches
    }

    pub fn text_between(&self, places: &Range<Place>) -> String {
        let contents: Vec<ContentOfAChapter> = (0..self.shared.book.chapter_count())
            .take(places.end.chapter.0.saturating_add(1))
            .skip(places.start.chapter.0)
            .filter_map(|index| {
                let chapter = ChapterIndex(index);
                Some(ContentOfAChapter {
                    chapter,
                    content: self.shared.read(chapter)?,
                })
            })
            .collect();
        text_between(places, &contents)
    }

    pub fn character_under(&self, point: &PointOfAWord) -> Option<CharacterCount> {
        let fonts = self.shared.held_chapters().fonts()?;
        let mut held_measurer = self
            .measurer_of_the_calling_thread
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        let measurer = measurer_of(&fonts, &mut held_measurer, &self.shared.measurers);
        character_at(&point.word, point.left, measurer)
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
