mod book_picture;
mod chapters;
pub mod search;
mod specimen;
mod text_between;
mod thread_measurer;
mod workers;

use std::ops::{Deref, Range};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, OnceLock, PoisonError};

use book::Book;
use content::{AnchorName, Chapter, ChapterIndex, CharacterCount, FontSetting, Place};
use layout::pages::{self, Page, WordPoint};
use layout::{CharacterWidths, Measurer, Pixels};

use chapters::{AskedChapter, ChapterToLayOut, Chapters, LaidOutChapter, NotLaidOutYet};
use search::{BookSearch, Matches, SearchedText};
use text_between::{ChapterContent, text_between};
use thread_measurer::{MeasurerSource, ThreadMeasurer};

pub use specimen::Specimen;

const UNREADABLE_CHAPTER_NOTICE: &str = "this chapter cannot be read";
const PAGES_ASKED_FOR_BEFORE_ANY_SETUP: &str =
    "a laid-out book is asked for pages before it is laid out for any page setup";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FontFamilies {
    pub reading: ChosenFont,
    pub code: ChosenFont,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChosenFont {
    pub picked: Option<String>,
    pub where_book_sets_none: String,
}

impl FontFamilies {
    pub fn chosen_for(&self, setting: FontSetting) -> &ChosenFont {
        match setting {
            FontSetting::Reading => &self.reading,
            FontSetting::Code => &self.code,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct PageSetup {
    pub dimensions: pages::Dimensions,
    pub text_size: Pixels,
    pub column_width: CharacterWidths,
    pub font_families: FontFamilies,
}

pub type MeasurerMaker =
    Arc<dyn Fn(Option<&Arc<Book>>, &FontFamilies) -> Box<dyn Measurer + Send> + Send + Sync>;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ThreadCount(pub usize);

#[derive(Clone)]
pub struct Resources {
    pub measurer_maker: MeasurerMaker,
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

#[derive(Debug, Clone)]
pub struct SharedPage {
    pages: Arc<[Page]>,
    index: usize,
}

impl From<Page> for SharedPage {
    fn from(page: Page) -> SharedPage {
        SharedPage {
            pages: Arc::from([page]),
            index: 0,
        }
    }
}

impl PartialEq for SharedPage {
    fn eq(&self, other: &SharedPage) -> bool {
        Arc::ptr_eq(&self.pages, &other.pages) && self.index == other.index
    }
}

impl Deref for SharedPage {
    type Target = Page;

    fn deref(&self) -> &Page {
        &self.pages[self.index]
    }
}

#[derive(Clone)]
pub struct BookPage {
    pub chapter: ChapterIndex,
    pub next_page_start: CharacterCount,
    pub page: SharedPage,
}

impl BookPage {
    pub fn start(&self) -> Place {
        Place {
            chapter: self.chapter,
            distance_from_chapter_start: self.page.start(),
        }
    }

    pub fn holds(&self, place: Place) -> bool {
        place.chapter == self.chapter && self.page.holds(place.distance_from_chapter_start)
    }
}

pub struct LaidOutBook {
    shared: Arc<Shared>,
    calling_thread_measurer: Arc<Mutex<Option<ThreadMeasurer>>>,
    chapter_lengths: OnceLock<Vec<CharacterCount>>,
}

pub(crate) struct Shared {
    book: Arc<Book>,
    measurer_source: MeasurerSource,
    chapters: Mutex<Chapters>,
    has_work_or_is_closed: Condvar,
    has_new_pages: Condvar,
}

impl Shared {
    pub(crate) fn chapters(&self) -> MutexGuard<'_, Chapters> {
        self.chapters.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub(crate) fn wait_for_work<'a>(
        &'a self,
        chapters: MutexGuard<'a, Chapters>,
    ) -> MutexGuard<'a, Chapters> {
        self.has_work_or_is_closed
            .wait(chapters)
            .unwrap_or_else(PoisonError::into_inner)
    }

    pub(crate) fn read(&self, chapter: ChapterIndex) -> Option<Arc<Chapter>> {
        let content = self.chapters().content_of(chapter)?;
        content
            .get_or_init(|| {
                catch_unwind(AssertUnwindSafe(|| match self.book.chapter(chapter) {
                    Ok(content) => Some(Arc::new(content)),
                    Err(error) => {
                        eprintln!("lege: chapter {} cannot be read: {error}", chapter.0);
                        None
                    }
                }))
                .ok()
                .flatten()
            })
            .clone()
    }

    pub(crate) fn search_chapter(&self, search: &BookSearch, chapter: ChapterIndex) {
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
        thread_measurer: &mut Option<ThreadMeasurer>,
    ) {
        let laid_out = catch_unwind(AssertUnwindSafe(|| {
            self.pages_of(&to_lay_out, thread_measurer)
        }));
        let pages = laid_out.unwrap_or_else(|_| {
            *thread_measurer = None;
            Vec::new()
        });
        let outdated = self
            .chapters()
            .hold(LaidOutChapter {
                chapter: to_lay_out.chapter,
                setup_number: to_lay_out.setup_number,
                pages,
            })
            .err();
        self.has_work_or_is_closed.notify_all();
        self.has_new_pages.notify_all();
        drop(outdated);
    }

    fn pages_of(
        &self,
        to_lay_out: &ChapterToLayOut,
        thread_measurer: &mut Option<ThreadMeasurer>,
    ) -> Vec<Page> {
        let setup = &to_lay_out.setup;
        let measurer = self
            .measurer_source
            .measurer_for(&setup.font_families, thread_measurer);
        let column = pages::window_column(
            setup.dimensions.window_width,
            setup.text_size,
            setup.column_width,
            measurer,
        );
        let notice_pages = || {
            pages::lay_out_notice(
                UNREADABLE_CHAPTER_NOTICE,
                column,
                &setup.dimensions,
                measurer,
            )
        };
        let laid_out = catch_unwind(AssertUnwindSafe(|| match self.read(to_lay_out.chapter) {
            Some(chapter) => pages::lay_out(&chapter, column, &setup.dimensions, measurer),
            None => notice_pages(),
        }));
        let did_layout_panic = laid_out.is_err();
        let pages = laid_out.unwrap_or_else(|_| notice_pages());
        if did_layout_panic {
            *thread_measurer = None;
        }
        pages
    }
}

impl LaidOutBook {
    pub fn of(book: Arc<Book>, resources: &Resources) -> LaidOutBook {
        let shared = Arc::new(Shared {
            chapters: Mutex::new(Chapters::new(book.chapter_count())),
            measurer_source: MeasurerSource {
                maker: resources.measurer_maker.clone(),
                book: Some(book.clone()),
            },
            book,
            has_work_or_is_closed: Condvar::new(),
            has_new_pages: Condvar::new(),
        });
        workers::start(&shared, resources.threads);
        LaidOutBook {
            shared,
            calling_thread_measurer: Arc::default(),
            chapter_lengths: OnceLock::new(),
        }
    }

    pub fn lay_out_for(&self, setup: PageSetup) {
        self.shared.chapters().lay_out_for(setup);
        self.shared.has_work_or_is_closed.notify_all();
        self.shared.has_new_pages.notify_all();
    }

    fn answer<T>(&self, ask: impl Fn(&Chapters) -> Result<T, NotLaidOutYet>) -> T {
        let mut chapters = self.shared.chapters();
        loop {
            let not_laid_out_yet = match ask(&chapters) {
                Ok(answer) => return answer,
                Err(not_laid_out_yet) => not_laid_out_yet,
            };
            match chapters.take_chapter_asked_for(not_laid_out_yet) {
                AskedChapter::ToLayOut(to_lay_out) => {
                    drop(chapters);
                    let mut thread_measurer = self
                        .calling_thread_measurer
                        .lock()
                        .unwrap_or_else(PoisonError::into_inner);
                    self.shared.lay_out(to_lay_out, &mut thread_measurer);
                    drop(thread_measurer);
                    chapters = self.shared.chapters();
                }
                AskedChapter::InWork => {
                    chapters = self
                        .shared
                        .has_new_pages
                        .wait(chapters)
                        .unwrap_or_else(PoisonError::into_inner);
                }
                AskedChapter::WithNoSetup => panic!("{PAGES_ASKED_FOR_BEFORE_ANY_SETUP}"),
            }
        }
    }

    pub fn page_holding(&self, place: Place) -> Result<BookPage, EveryChapterIsEmpty> {
        self.answer(|chapters| {
            let Some(page) = chapters.page_holding(place)? else {
                return Ok(Err(EveryChapterIsEmpty));
            };
            let next_page_start = page
                .pages
                .get(page.index + 1)
                .map_or(CharacterCount(usize::MAX), Page::start);
            Ok(Ok(BookPage {
                chapter: page.chapter,
                next_page_start,
                page: SharedPage {
                    pages: page.pages,
                    index: page.index,
                },
            }))
        })
    }

    pub fn place_pages_away(
        &self,
        place: Place,
        page_count: PageCount,
        direction: Direction,
    ) -> Place {
        self.answer(|chapters| chapters.place_pages_away(place, page_count, direction))
    }

    pub fn place_chapters_away(
        &self,
        place: Place,
        chapter_count: ChapterCount,
        direction: Direction,
    ) -> Place {
        self.answer(|chapters| chapters.place_chapters_away(place, chapter_count, direction))
    }

    pub fn pages_of(&self, chapter: ChapterIndex) -> Result<Arc<[Page]>, NoSuchChapter> {
        self.answer(|chapters| {
            if !chapters.has_chapter(chapter) {
                return Ok(Err(NoSuchChapter));
            }
            chapters.pages_of(chapter).map(Ok)
        })
    }

    pub fn anchor_place(&self, chapter: ChapterIndex, name: &AnchorName) -> Option<Place> {
        let chapter_start = Place {
            chapter,
            distance_from_chapter_start: CharacterCount(0),
        };
        let Some(content) = self.shared.read(chapter) else {
            return Some(chapter_start);
        };
        content
            .anchors
            .iter()
            .find(|anchor| anchor.name == *name)
            .map(|anchor| Place {
                chapter,
                distance_from_chapter_start: anchor.distance_from_chapter_start,
            })
    }

    fn read_every_chapter(&self) {
        loop {
            let chapter = self.shared.chapters().take_chapter_to_read();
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
        let search = self.shared.chapters().start_search(text.clone());
        self.shared.has_work_or_is_closed.notify_all();
        while let Some(chapter) = search.take_chapter_to_search() {
            self.shared.search_chapter(&search, chapter);
        }
        let matches = search.wait_for_every_chapter();
        self.shared.chapters().end_search(&search);
        matches
    }

    pub fn text_between(&self, places: &Range<Place>) -> String {
        let contents: Vec<ChapterContent> = (0..self.shared.book.chapter_count())
            .take(places.end.chapter.0.saturating_add(1))
            .skip(places.start.chapter.0)
            .filter_map(|index| {
                let chapter = ChapterIndex(index);
                Some(ChapterContent {
                    chapter,
                    content: self.shared.read(chapter)?,
                })
            })
            .collect();
        text_between(places, &contents)
    }

    pub fn specimen_from(&self, shown: &BookPage) -> Specimen {
        Specimen::of_book(
            self.shared.clone(),
            shown,
            self.calling_thread_measurer.clone(),
        )
    }

    pub fn character_under(&self, point: &WordPoint) -> Option<CharacterCount> {
        let font_families = self.shared.chapters().font_families()?;
        let mut thread_measurer = self
            .calling_thread_measurer
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        let measurer = self
            .shared
            .measurer_source
            .measurer_for(&font_families, &mut thread_measurer);
        point.word.character_at(point.left, measurer)
    }
}

impl Drop for LaidOutBook {
    fn drop(&mut self) {
        self.shared.chapters().close();
        self.shared.has_work_or_is_closed.notify_all();
    }
}

#[cfg(test)]
mod tests;
