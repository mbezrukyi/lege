use std::mem;
use std::sync::{Arc, OnceLock};

use content::{Chapter, ChapterIndex, CharacterCount, Place};
use layout::{Page, page_holding};

use crate::search::{SearchOfTheBook, SearchedText};
use crate::widths_of_words::WidthsOfWords;
use crate::{ChapterCount, Direction, FontFamiliesOfThePage, PageCount, SettingsOfTheLayout};

pub(crate) struct NotLaidOutYet {
    pub(crate) chapter: ChapterIndex,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct NumberOfTheSettings(u64);

pub(crate) type ContentIfItCanBeRead = OnceLock<Option<Arc<Chapter>>>;

enum Pages {
    NotLaidOut,
    InWork,
    LaidOut(Arc<[Page]>),
}

struct HeldChapter {
    content: Arc<ContentIfItCanBeRead>,
    is_reading_given_out: bool,
    pages: Pages,
}

pub(crate) struct PageInItsChapter {
    pub(crate) chapter: ChapterIndex,
    pub(crate) pages_of_the_chapter: Arc<[Page]>,
    pub(crate) index_in_the_chapter: usize,
}

impl PageInItsChapter {
    pub(crate) fn start(&self) -> CharacterCount {
        self.pages_of_the_chapter
            .get(self.index_in_the_chapter)
            .map_or(CharacterCount(0), |page| page.start)
    }

    fn last_index(&self) -> usize {
        self.pages_of_the_chapter.len().saturating_sub(1)
    }
}

pub(crate) struct ChapterToLayOut {
    pub(crate) chapter: ChapterIndex,
    pub(crate) settings: SettingsOfTheLayout,
    pub(crate) number_of_the_settings: NumberOfTheSettings,
    pub(crate) widths_of_words: Arc<WidthsOfWords>,
}

pub(crate) struct ChapterToSearch {
    pub(crate) search: Arc<SearchOfTheBook>,
    pub(crate) chapter: ChapterIndex,
}

#[derive(Default)]
pub(crate) struct OutOfDate {
    pages_of_chapters: Vec<Pages>,
    widths_of_words: Vec<Arc<WidthsOfWords>>,
}

impl OutOfDate {
    fn is_empty(&self) -> bool {
        self.pages_of_chapters.is_empty() && self.widths_of_words.is_empty()
    }
}

pub(crate) enum Piece {
    LayOut(ChapterToLayOut),
    Search(ChapterToSearch),
    Drop(OutOfDate),
    Read(ChapterIndex),
}

pub(crate) enum AskedChapter {
    ToLayOut(ChapterToLayOut),
    InWork,
    WithNoSettings,
}

pub(crate) struct LaidOutChapter {
    pub(crate) chapter: ChapterIndex,
    pub(crate) number_of_the_settings: NumberOfTheSettings,
    pub(crate) pages: Vec<Page>,
}

pub(crate) struct HeldChapters {
    settings: Option<SettingsOfTheLayout>,
    number_of_the_settings: NumberOfTheSettings,
    widths_of_words: Option<Arc<WidthsOfWords>>,
    chapters: Vec<HeldChapter>,
    out_of_date: OutOfDate,
    chapter_asked_for: ChapterIndex,
    search: Option<Arc<SearchOfTheBook>>,
    is_closed: bool,
}

impl HeldChapters {
    pub(crate) fn of_chapters(chapter_count: usize) -> HeldChapters {
        HeldChapters {
            settings: None,
            number_of_the_settings: NumberOfTheSettings(0),
            widths_of_words: None,
            chapters: (0..chapter_count)
                .map(|_| HeldChapter {
                    content: Arc::new(OnceLock::new()),
                    is_reading_given_out: false,
                    pages: Pages::NotLaidOut,
                })
                .collect(),
            out_of_date: OutOfDate::default(),
            chapter_asked_for: ChapterIndex(0),
            search: None,
            is_closed: false,
        }
    }

    pub(crate) fn lay_out_for(&mut self, settings: SettingsOfTheLayout) {
        if self.settings.as_ref() == Some(&settings) {
            return;
        }
        let do_the_held_widths_hold = self
            .widths_of_words
            .as_ref()
            .is_some_and(|widths| widths.hold_for(&settings));
        if !do_the_held_widths_hold {
            let widths_before = self
                .widths_of_words
                .replace(Arc::new(WidthsOfWords::none_yet_for(&settings)));
            self.out_of_date.widths_of_words.extend(widths_before);
        }
        self.settings = Some(settings);
        self.number_of_the_settings = NumberOfTheSettings(self.number_of_the_settings.0 + 1);
        let pages_before = self
            .chapters
            .iter_mut()
            .map(|chapter| mem::replace(&mut chapter.pages, Pages::NotLaidOut))
            .filter(|pages| matches!(pages, Pages::LaidOut(_)));
        self.out_of_date.pages_of_chapters.extend(pages_before);
    }

    pub(crate) fn fonts(&self) -> Option<FontFamiliesOfThePage> {
        Some(self.settings.as_ref()?.fonts.clone())
    }

    pub(crate) fn start_search(&mut self, text: SearchedText) -> Arc<SearchOfTheBook> {
        let search = Arc::new(SearchOfTheBook::of(text, ChapterCount(self.chapters.len())));
        self.search = Some(search.clone());
        search
    }

    pub(crate) fn end_search(&mut self, search: &Arc<SearchOfTheBook>) {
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
        self.settings.as_ref()?;
        let asked_for = self.chapter_asked_for.0;
        match self.chapters.get(asked_for).map(|chapter| &chapter.pages) {
            Some(Pages::NotLaidOut) => return Some(asked_for),
            Some(Pages::InWork) => return None,
            Some(Pages::LaidOut(_)) | None => {}
        }
        (0..self.chapters.len())
            .flat_map(|distance| {
                [
                    asked_for.checked_add(distance),
                    asked_for.checked_sub(distance),
                ]
            })
            .flatten()
            .find(|index| {
                self.chapters
                    .get(*index)
                    .is_some_and(|chapter| matches!(chapter.pages, Pages::NotLaidOut))
            })
    }

    pub(crate) fn take_the_next_piece_of_work(&mut self) -> Option<Piece> {
        let does_the_chapter_asked_for_wait =
            self.next_chapter_to_lay_out() == Some(self.chapter_asked_for.0);
        if !does_the_chapter_asked_for_wait {
            if let Some(to_search) = self.take_the_next_chapter_to_search() {
                return Some(Piece::Search(to_search));
            }
            if !self.out_of_date.is_empty() {
                return Some(Piece::Drop(mem::take(&mut self.out_of_date)));
            }
            if let Some(to_read) = self.take_chapter_to_read() {
                return Some(Piece::Read(to_read));
            }
        }
        let chapter = self.next_chapter_to_lay_out()?;
        self.take_chapter_to_lay_out(chapter).map(Piece::LayOut)
    }

    fn take_the_next_chapter_to_search(&mut self) -> Option<ChapterToSearch> {
        let search = self.search.as_ref()?;
        let chapter = search.take_chapter_to_search()?;
        Some(ChapterToSearch {
            search: search.clone(),
            chapter,
        })
    }

    pub(crate) fn take_chapter_to_read(&mut self) -> Option<ChapterIndex> {
        let (index, held) = self
            .chapters
            .iter_mut()
            .enumerate()
            .find(|(_, held)| !held.is_reading_given_out && held.content.get().is_none())?;
        held.is_reading_given_out = true;
        Some(ChapterIndex(index))
    }

    fn take_chapter_to_lay_out(&mut self, chapter: usize) -> Option<ChapterToLayOut> {
        let settings = self.settings.clone()?;
        let widths_of_words = self.widths_of_words.clone()?;
        let held = self.chapters.get_mut(chapter)?;
        if !matches!(held.pages, Pages::NotLaidOut) {
            return None;
        }
        held.pages = Pages::InWork;
        held.is_reading_given_out = true;
        Some(ChapterToLayOut {
            chapter: ChapterIndex(chapter),
            settings,
            number_of_the_settings: self.number_of_the_settings,
            widths_of_words,
        })
    }

    pub(crate) fn take_chapter_asked_for(
        &mut self,
        NotLaidOutYet { chapter }: NotLaidOutYet,
    ) -> AskedChapter {
        if self.settings.is_none() {
            return AskedChapter::WithNoSettings;
        }
        self.chapter_asked_for = chapter;
        match self.take_chapter_to_lay_out(chapter.0) {
            Some(to_lay_out) => AskedChapter::ToLayOut(to_lay_out),
            None => AskedChapter::InWork,
        }
    }

    pub(crate) fn hold(&mut self, laid_out: LaidOutChapter) -> Result<(), LaidOutChapter> {
        if laid_out.number_of_the_settings != self.number_of_the_settings {
            return Err(laid_out);
        }
        let Some(held) = self.chapters.get_mut(laid_out.chapter.0) else {
            return Err(laid_out);
        };
        held.pages = Pages::LaidOut(laid_out.pages.into());
        Ok(())
    }

    pub(crate) fn has_chapter(&self, chapter: ChapterIndex) -> bool {
        chapter.0 < self.chapters.len()
    }

    #[cfg(test)]
    pub(crate) fn is_laid_out(&self, chapter: ChapterIndex) -> bool {
        self.chapters
            .get(chapter.0)
            .is_some_and(|held| matches!(held.pages, Pages::LaidOut(_)))
    }

    pub(crate) fn pages_of(&self, chapter: ChapterIndex) -> Result<Arc<[Page]>, NotLaidOutYet> {
        match self.chapters.get(chapter.0).map(|held| &held.pages) {
            Some(Pages::LaidOut(pages)) => Ok(pages.clone()),
            Some(Pages::NotLaidOut | Pages::InWork) => Err(NotLaidOutYet { chapter }),
            None => Ok(Arc::from([])),
        }
    }

    fn page_of_the_next_chapter_that_shows_something(
        &self,
        chapter: ChapterIndex,
        direction: Direction,
    ) -> Result<Option<PageInItsChapter>, NotLaidOutYet> {
        let chapters_in_the_direction: Box<dyn Iterator<Item = usize>> = match direction {
            Direction::Forward => Box::new(chapter.0 + 1..self.chapters.len()),
            Direction::Back => Box::new((0..chapter.0.min(self.chapters.len())).rev()),
        };
        for index in chapters_in_the_direction {
            let chapter = ChapterIndex(index);
            let pages_of_the_chapter = self.pages_of(chapter)?;
            if pages_of_the_chapter.is_empty() {
                continue;
            }
            let mut page = PageInItsChapter {
                chapter,
                pages_of_the_chapter,
                index_in_the_chapter: 0,
            };
            if direction == Direction::Back {
                page.index_in_the_chapter = page.last_index();
            }
            return Ok(Some(page));
        }
        Ok(None)
    }

    pub(crate) fn page_holding(
        &self,
        place: Place,
    ) -> Result<Option<PageInItsChapter>, NotLaidOutYet> {
        let after_the_last_chapter = ChapterIndex(self.chapters.len());
        if place.chapter >= after_the_last_chapter {
            return self.page_of_the_next_chapter_that_shows_something(
                after_the_last_chapter,
                Direction::Back,
            );
        }
        let pages_of_the_chapter = self.pages_of(place.chapter)?;
        if !pages_of_the_chapter.is_empty() {
            return Ok(Some(PageInItsChapter {
                chapter: place.chapter,
                index_in_the_chapter: page_holding(
                    &pages_of_the_chapter,
                    place.characters_from_chapter_start,
                ),
                pages_of_the_chapter,
            }));
        }
        match self
            .page_of_the_next_chapter_that_shows_something(place.chapter, Direction::Forward)?
        {
            Some(page) => Ok(Some(page)),
            None => {
                self.page_of_the_next_chapter_that_shows_something(place.chapter, Direction::Back)
            }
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
            let pages_left_in_the_chapter = match direction {
                Direction::Forward => page.last_index() - page.index_in_the_chapter,
                Direction::Back => page.index_in_the_chapter,
            };
            if pages_left <= pages_left_in_the_chapter {
                match direction {
                    Direction::Forward => page.index_in_the_chapter += pages_left,
                    Direction::Back => page.index_in_the_chapter -= pages_left,
                }
                break;
            }
            match self.page_of_the_next_chapter_that_shows_something(page.chapter, direction)? {
                Some(page_of_the_next_chapter) => {
                    pages_left -= pages_left_in_the_chapter + 1;
                    page = page_of_the_next_chapter;
                }
                None => {
                    page.index_in_the_chapter = match direction {
                        Direction::Forward => page.last_index(),
                        Direction::Back => 0,
                    };
                    break;
                }
            }
        }
        Ok(Place {
            chapter: page.chapter,
            characters_from_chapter_start: page.start(),
        })
    }

    pub(crate) fn place_chapters_away(
        &self,
        place: Place,
        ChapterCount(chapters): ChapterCount,
        direction: Direction,
    ) -> Result<Place, NotLaidOutYet> {
        let mut first_page_of_the_chapter_reached = None;
        let mut chapter = place.chapter;
        for _ in 0..chapters {
            let Some(mut page) =
                self.page_of_the_next_chapter_that_shows_something(chapter, direction)?
            else {
                break;
            };
            page.index_in_the_chapter = 0;
            chapter = page.chapter;
            first_page_of_the_chapter_reached = Some(page);
        }
        Ok(
            first_page_of_the_chapter_reached.map_or(place, |page| Place {
                chapter: page.chapter,
                characters_from_chapter_start: page.start(),
            }),
        )
    }
}
