use std::mem;
use std::sync::{Arc, OnceLock};

use content::{Chapter, ChapterIndex, CharacterCount, Place, Typeface};
use layout::pages::{self, Page};

use crate::search::{BookSearch, SearchedText};
use crate::{ChapterCount, Direction, FontFamilies, PageCount, PageSetup};

pub(crate) struct NotLaidOutYet {
    pub(crate) chapter: ChapterIndex,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct SetupNumber(u64);

pub(crate) type ContentIfItCanBeRead = OnceLock<Option<Arc<Chapter>>>;

enum Pages {
    NotLaidOut,
    InWork,
    LaidOut(Arc<[Page]>),
}

struct ChapterState {
    content: Arc<ContentIfItCanBeRead>,
    is_reading_given_out: bool,
    pages: Pages,
}

pub(crate) struct ChapterPage {
    pub(crate) chapter: ChapterIndex,
    pub(crate) pages: Arc<[Page]>,
    pub(crate) index: usize,
}

impl ChapterPage {
    pub(crate) fn start(&self) -> CharacterCount {
        self.pages
            .get(self.index)
            .map_or(CharacterCount(0), Page::start)
    }

    fn last_index(&self) -> usize {
        self.pages.len().saturating_sub(1)
    }
}

pub(crate) struct ChapterToLayOut {
    pub(crate) chapter: ChapterIndex,
    pub(crate) setup: PageSetup,
    pub(crate) setup_number: SetupNumber,
}

pub(crate) struct ChapterToSearch {
    pub(crate) search: Arc<BookSearch>,
    pub(crate) chapter: ChapterIndex,
}

#[derive(Default)]
pub(crate) struct Outdated {
    chapter_pages: Vec<Pages>,
}

impl Outdated {
    fn is_empty(&self) -> bool {
        self.chapter_pages.is_empty()
    }
}

pub(crate) enum Work {
    LayOut(ChapterToLayOut),
    Search(ChapterToSearch),
    Drop(Outdated),
    Read(ChapterIndex),
}

pub(crate) enum AskedChapter {
    ToLayOut(ChapterToLayOut),
    InWork,
    WithNoSetup,
}

pub(crate) struct LaidOutChapter {
    pub(crate) chapter: ChapterIndex,
    pub(crate) setup_number: SetupNumber,
    pub(crate) pages: Vec<Page>,
}

pub(crate) struct Chapters {
    setup: Option<PageSetup>,
    setup_number: SetupNumber,
    chapters: Vec<ChapterState>,
    outdated: Outdated,
    chapter_asked_for: ChapterIndex,
    search: Option<Arc<BookSearch>>,
    is_closed: bool,
}

impl Chapters {
    pub(crate) fn new(chapter_count: usize) -> Chapters {
        Chapters {
            setup: None,
            setup_number: SetupNumber(0),
            chapters: (0..chapter_count)
                .map(|_| ChapterState {
                    content: Arc::new(OnceLock::new()),
                    is_reading_given_out: false,
                    pages: Pages::NotLaidOut,
                })
                .collect(),
            outdated: Outdated::default(),
            chapter_asked_for: ChapterIndex(0),
            search: None,
            is_closed: false,
        }
    }

    pub(crate) fn lay_out_for(&mut self, setup: PageSetup) {
        if self.setup.as_ref() == Some(&setup) {
            return;
        }
        self.setup = Some(setup);
        self.setup_number = SetupNumber(self.setup_number.0 + 1);
        let pages_before = self
            .chapters
            .iter_mut()
            .map(|chapter| mem::replace(&mut chapter.pages, Pages::NotLaidOut))
            .filter(|pages| matches!(pages, Pages::LaidOut(_)));
        self.outdated.chapter_pages.extend(pages_before);
    }

    pub(crate) fn font_families(&self) -> Option<FontFamilies> {
        Some(self.setup.as_ref()?.font_families.clone())
    }

    pub(crate) fn start_search(&mut self, text: SearchedText) -> Arc<BookSearch> {
        let search = Arc::new(BookSearch::of(text, ChapterCount(self.chapters.len())));
        self.search = Some(search.clone());
        search
    }

    pub(crate) fn end_search(&mut self, search: &Arc<BookSearch>) {
        if self
            .search
            .as_ref()
            .is_some_and(|started| Arc::ptr_eq(started, search))
        {
            self.search = None;
        }
    }

    pub(crate) fn content_of(&self, chapter: ChapterIndex) -> Option<Arc<ContentIfItCanBeRead>> {
        Some(self.chapters.get(chapter.0)?.content.clone())
    }

    pub(crate) fn close(&mut self) {
        self.is_closed = true;
    }

    pub(crate) fn is_closed(&self) -> bool {
        self.is_closed
    }

    fn next_chapter_to_lay_out(&self) -> Option<usize> {
        self.setup.as_ref()?;
        let asked_for = self.chapter_asked_for.0;
        match self.chapters.get(asked_for).map(|chapter| &chapter.pages) {
            Some(Pages::NotLaidOut) => return Some(asked_for),
            Some(Pages::InWork) => return None,
            Some(Pages::LaidOut(_)) | None => {}
        }
        self.nearest_first(asked_for)
            .find(|(_, chapter)| matches!(chapter.pages, Pages::NotLaidOut))
            .map(|(index, _)| index)
    }

    fn nearest_first(&self, middle: usize) -> impl Iterator<Item = (usize, &ChapterState)> {
        (0..self.chapters.len())
            .flat_map(move |distance| [middle.checked_add(distance), middle.checked_sub(distance)])
            .flatten()
            .filter_map(|index| Some((index, self.chapters.get(index)?)))
    }

    pub(crate) fn code_typeface_nearest_to(
        &self,
        ChapterIndex(chapter): ChapterIndex,
    ) -> Option<Typeface> {
        self.nearest_first(chapter)
            .filter_map(|(_, state)| state.content.get()?.as_ref())
            .find_map(|content| content.usual_code_typeface)
    }

    pub(crate) fn take_next_work(&mut self) -> Option<Work> {
        let does_chapter_asked_for_wait =
            self.next_chapter_to_lay_out() == Some(self.chapter_asked_for.0);
        if !does_chapter_asked_for_wait {
            if let Some(to_search) = self.take_next_chapter_to_search() {
                return Some(Work::Search(to_search));
            }
            if !self.outdated.is_empty() {
                return Some(Work::Drop(mem::take(&mut self.outdated)));
            }
            if let Some(to_read) = self.take_chapter_to_read() {
                return Some(Work::Read(to_read));
            }
        }
        let chapter = self.next_chapter_to_lay_out()?;
        self.take_chapter_to_lay_out(chapter).map(Work::LayOut)
    }

    fn take_next_chapter_to_search(&mut self) -> Option<ChapterToSearch> {
        let search = self.search.as_ref()?;
        let chapter = search.take_chapter_to_search()?;
        Some(ChapterToSearch {
            search: search.clone(),
            chapter,
        })
    }

    pub(crate) fn take_chapter_to_read(&mut self) -> Option<ChapterIndex> {
        let (index, state) = self
            .chapters
            .iter_mut()
            .enumerate()
            .find(|(_, state)| !state.is_reading_given_out && state.content.get().is_none())?;
        state.is_reading_given_out = true;
        Some(ChapterIndex(index))
    }

    fn take_chapter_to_lay_out(&mut self, chapter: usize) -> Option<ChapterToLayOut> {
        let setup = self.setup.clone()?;
        let state = self.chapters.get_mut(chapter)?;
        if !matches!(state.pages, Pages::NotLaidOut) {
            return None;
        }
        state.pages = Pages::InWork;
        state.is_reading_given_out = true;
        Some(ChapterToLayOut {
            chapter: ChapterIndex(chapter),
            setup,
            setup_number: self.setup_number,
        })
    }

    pub(crate) fn take_chapter_asked_for(
        &mut self,
        NotLaidOutYet { chapter }: NotLaidOutYet,
    ) -> AskedChapter {
        if self.setup.is_none() {
            return AskedChapter::WithNoSetup;
        }
        self.chapter_asked_for = chapter;
        match self.take_chapter_to_lay_out(chapter.0) {
            Some(to_lay_out) => AskedChapter::ToLayOut(to_lay_out),
            None => AskedChapter::InWork,
        }
    }

    pub(crate) fn hold(&mut self, laid_out: LaidOutChapter) -> Result<(), LaidOutChapter> {
        if laid_out.setup_number != self.setup_number {
            return Err(laid_out);
        }
        let Some(state) = self.chapters.get_mut(laid_out.chapter.0) else {
            return Err(laid_out);
        };
        state.pages = Pages::LaidOut(laid_out.pages.into());
        Ok(())
    }

    pub(crate) fn has_chapter(&self, chapter: ChapterIndex) -> bool {
        chapter.0 < self.chapters.len()
    }

    #[cfg(test)]
    pub(crate) fn is_laid_out(&self, chapter: ChapterIndex) -> bool {
        self.chapters
            .get(chapter.0)
            .is_some_and(|state| matches!(state.pages, Pages::LaidOut(_)))
    }

    pub(crate) fn pages_of(&self, chapter: ChapterIndex) -> Result<Arc<[Page]>, NotLaidOutYet> {
        match self.chapters.get(chapter.0).map(|state| &state.pages) {
            Some(Pages::LaidOut(pages)) => Ok(pages.clone()),
            Some(Pages::NotLaidOut | Pages::InWork) => Err(NotLaidOutYet { chapter }),
            None => Ok(Arc::from([])),
        }
    }

    fn page_in_next_non_empty_chapter(
        &self,
        chapter: ChapterIndex,
        direction: Direction,
    ) -> Result<Option<ChapterPage>, NotLaidOutYet> {
        let chapters_in_direction: Box<dyn Iterator<Item = usize>> = match direction {
            Direction::Forward => Box::new(chapter.0 + 1..self.chapters.len()),
            Direction::Back => Box::new((0..chapter.0.min(self.chapters.len())).rev()),
        };
        for index in chapters_in_direction {
            let chapter = ChapterIndex(index);
            let chapter_pages = self.pages_of(chapter)?;
            if chapter_pages.is_empty() {
                continue;
            }
            let mut page = ChapterPage {
                chapter,
                pages: chapter_pages,
                index: 0,
            };
            if direction == Direction::Back {
                page.index = page.last_index();
            }
            return Ok(Some(page));
        }
        Ok(None)
    }

    pub(crate) fn page_holding(&self, place: Place) -> Result<Option<ChapterPage>, NotLaidOutYet> {
        let after_last_chapter = ChapterIndex(self.chapters.len());
        if place.chapter >= after_last_chapter {
            return self.page_in_next_non_empty_chapter(after_last_chapter, Direction::Back);
        }
        let chapter_pages = self.pages_of(place.chapter)?;
        if !chapter_pages.is_empty() {
            return Ok(Some(ChapterPage {
                chapter: place.chapter,
                index: pages::page_holding(&chapter_pages, place.distance_from_chapter_start),
                pages: chapter_pages,
            }));
        }
        match self.page_in_next_non_empty_chapter(place.chapter, Direction::Forward)? {
            Some(page) => Ok(Some(page)),
            None => self.page_in_next_non_empty_chapter(place.chapter, Direction::Back),
        }
    }

    pub(crate) fn place_pages_away(
        &self,
        place: Place,
        PageCount(pages): PageCount,
        direction: Direction,
    ) -> Result<Place, NotLaidOutYet> {
        let Some(mut page) = self.page_holding(place)? else {
            return Ok(place);
        };
        let mut pages_left = pages;
        loop {
            let pages_left_in_chapter = match direction {
                Direction::Forward => page.last_index() - page.index,
                Direction::Back => page.index,
            };
            if pages_left <= pages_left_in_chapter {
                match direction {
                    Direction::Forward => page.index += pages_left,
                    Direction::Back => page.index -= pages_left,
                }
                break;
            }
            match self.page_in_next_non_empty_chapter(page.chapter, direction)? {
                Some(page_in_next_chapter) => {
                    pages_left -= pages_left_in_chapter + 1;
                    page = page_in_next_chapter;
                }
                None => {
                    page.index = match direction {
                        Direction::Forward => page.last_index(),
                        Direction::Back => 0,
                    };
                    break;
                }
            }
        }
        Ok(Place {
            chapter: page.chapter,
            distance_from_chapter_start: page.start(),
        })
    }

    pub(crate) fn place_chapters_away(
        &self,
        place: Place,
        ChapterCount(chapters): ChapterCount,
        direction: Direction,
    ) -> Result<Place, NotLaidOutYet> {
        let mut reached_page = None;
        let mut chapter = place.chapter;
        for _ in 0..chapters {
            let Some(mut page) = self.page_in_next_non_empty_chapter(chapter, direction)? else {
                break;
            };
            page.index = 0;
            chapter = page.chapter;
            reached_page = Some(page);
        }
        Ok(reached_page.map_or(place, |page| Place {
            chapter: page.chapter,
            distance_from_chapter_start: page.start(),
        }))
    }
}
