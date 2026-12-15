use std::mem;
use std::ops::Range;
use std::sync::{Arc, OnceLock};

use content::{AnchorName, Chapter, ChapterIndex, CharacterCount, Column, Place};
use layout::{Page, page_holding};

use crate::search::{
    Match, MatchesOfTheSearch, MatchesSoFar, NumberOfTheSearch, SearchOfTheBook, SearchedText,
};
use crate::widths_of_words::WidthsOfWords;
use crate::{
    Answer, ChapterCount, Direction, FontFamiliesOfThePage, PageCount, PointOfAWord,
    SettingsOfTheLayout,
};

pub(crate) struct NotLaidOutYet {
    chapter: ChapterIndex,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct NumberOfTheSettings(u64);

pub(crate) struct ContentForAColumn {
    column: Column,
    chapter_if_it_can_be_read: OnceLock<Option<Arc<Chapter>>>,
}

impl ContentForAColumn {
    fn not_read_yet(column: Column) -> ContentForAColumn {
        ContentForAColumn {
            column,
            chapter_if_it_can_be_read: OnceLock::new(),
        }
    }

    pub(crate) fn read_once_with(
        &self,
        read: impl FnOnce() -> Option<Chapter>,
    ) -> Option<Arc<Chapter>> {
        self.chapter_if_it_can_be_read
            .get_or_init(|| read().map(Arc::new))
            .clone()
    }
}

pub(crate) struct HeldContent {
    pub(crate) content: Arc<ContentForAColumn>,
    pub(crate) content_of_another_column: Option<Arc<ContentForAColumn>>,
}

enum Pages {
    NotLaidOut,
    InWork,
    LaidOut {
        content: Option<Arc<Chapter>>,
        pages: Arc<[Page]>,
        length: CharacterCount,
    },
}

struct HeldChapter {
    content: Option<Arc<ContentForAColumn>>,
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
    pub(crate) chapter: ChapterIndex,
    pub(crate) text: SearchedText,
    pub(crate) number_of_the_search: NumberOfTheSearch,
    pub(crate) settings: SettingsOfTheLayout,
    pub(crate) number_of_the_settings: NumberOfTheSettings,
    pub(crate) widths_of_words: Arc<WidthsOfWords>,
}

pub(crate) struct SearchedChapter {
    pub(crate) chapter: ChapterIndex,
    pub(crate) number_of_the_search: NumberOfTheSearch,
    pub(crate) matches: Arc<[Match]>,
}

enum CharacterUnderThePoint {
    NotLookedFor,
    InWork,
    Found(Option<CharacterCount>),
}

struct PointAskedFor {
    point: PointOfAWord,
    character: CharacterUnderThePoint,
}

pub(crate) struct PointToLookUnder {
    pub(crate) point: PointOfAWord,
    pub(crate) fonts: FontFamiliesOfThePage,
    pub(crate) number_of_the_settings: NumberOfTheSettings,
}

pub(crate) struct CharacterFound {
    pub(crate) point: PointOfAWord,
    pub(crate) number_of_the_settings: NumberOfTheSettings,
    pub(crate) character: Option<CharacterCount>,
}

pub(crate) struct ContentOfAChapter {
    pub(crate) chapter: ChapterIndex,
    pub(crate) content: Arc<Chapter>,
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
    LookUnderAPoint(PointToLookUnder),
    LayOut(ChapterToLayOut),
    Drop(OutOfDate),
    Search(ChapterToSearch),
}

pub(crate) struct LaidOutChapter {
    pub(crate) chapter: ChapterIndex,
    pub(crate) number_of_the_settings: NumberOfTheSettings,
    pub(crate) content: Option<Arc<Chapter>>,
    pub(crate) pages: Vec<Page>,
    pub(crate) length: CharacterCount,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Holding {
    Held,
    DroppedAsOutOfDate,
}

pub(crate) struct HeldChapters {
    settings: Option<SettingsOfTheLayout>,
    number_of_the_settings: NumberOfTheSettings,
    widths_of_words: Option<Arc<WidthsOfWords>>,
    chapters: Vec<HeldChapter>,
    out_of_date: OutOfDate,
    chapter_asked_for: ChapterIndex,
    point_asked_for: Option<PointAskedFor>,
    search: Option<SearchOfTheBook>,
    number_of_the_latest_search: NumberOfTheSearch,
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
                    content: None,
                    pages: Pages::NotLaidOut,
                })
                .collect(),
            out_of_date: OutOfDate::default(),
            chapter_asked_for: ChapterIndex(0),
            point_asked_for: None,
            search: None,
            number_of_the_latest_search: NumberOfTheSearch::OF_NO_SEARCH,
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
            .filter(|pages| matches!(pages, Pages::LaidOut { .. }));
        self.out_of_date.pages_of_chapters.extend(pages_before);
        self.point_asked_for = None;
        if let Some(search) = self.search.take() {
            self.start_search(search.text().clone(), search.from());
        }
    }

    fn start_search(&mut self, text: SearchedText, from: Place) -> &SearchOfTheBook {
        self.number_of_the_latest_search = self.number_of_the_latest_search.next();
        self.search.insert(SearchOfTheBook::of(
            text,
            from,
            self.number_of_the_latest_search,
            ChapterCount(self.chapters.len()),
        ))
    }

    pub(crate) fn content_for(
        &mut self,
        chapter: ChapterIndex,
        number_of_the_settings: NumberOfTheSettings,
        column: Column,
    ) -> Option<HeldContent> {
        if number_of_the_settings != self.number_of_the_settings {
            return None;
        }
        let held = self.chapters.get_mut(chapter.0)?;
        if let Some(content) = &held.content
            && content.column == column
        {
            return Some(HeldContent {
                content: content.clone(),
                content_of_another_column: None,
            });
        }
        let content = Arc::new(ContentForAColumn::not_read_yet(column));
        Some(HeldContent {
            content_of_another_column: held.content.replace(content.clone()),
            content,
        })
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
            Some(Pages::LaidOut { .. }) | None => {}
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

    fn next_chapter_to_search(&self) -> Option<ChapterIndex> {
        self.settings.as_ref()?;
        self.search.as_ref()?.next_chapter_to_search()
    }

    fn has_a_point_to_look_under(&self) -> bool {
        self.settings.is_some()
            && self.point_asked_for.as_ref().is_some_and(|asked_for| {
                matches!(asked_for.character, CharacterUnderThePoint::NotLookedFor)
            })
    }

    pub(crate) fn has_a_piece_of_work(&self) -> bool {
        self.has_a_point_to_look_under()
            || !self.out_of_date.is_empty()
            || self.next_chapter_to_lay_out().is_some()
            || self.next_chapter_to_search().is_some()
    }

    fn take_the_point_to_look_under(&mut self) -> Option<PointToLookUnder> {
        if !self.has_a_point_to_look_under() {
            return None;
        }
        let fonts = self.settings.as_ref()?.fonts.clone();
        let asked_for = self.point_asked_for.as_mut()?;
        asked_for.character = CharacterUnderThePoint::InWork;
        Some(PointToLookUnder {
            point: asked_for.point.clone(),
            fonts,
            number_of_the_settings: self.number_of_the_settings,
        })
    }

    pub(crate) fn hold_character(&mut self, found: CharacterFound) -> Holding {
        match self.point_asked_for.as_mut().filter(|asked_for| {
            found.number_of_the_settings == self.number_of_the_settings
                && asked_for.point == found.point
        }) {
            Some(asked_for) => {
                asked_for.character = CharacterUnderThePoint::Found(found.character);
                Holding::Held
            }
            None => Holding::DroppedAsOutOfDate,
        }
    }

    pub(crate) fn character_under(
        &mut self,
        point: &PointOfAWord,
    ) -> Answer<Option<CharacterCount>> {
        match &self.point_asked_for {
            Some(asked_for) if asked_for.point == *point => match asked_for.character {
                CharacterUnderThePoint::Found(character) => Answer::Ready(character),
                CharacterUnderThePoint::NotLookedFor | CharacterUnderThePoint::InWork => {
                    Answer::NotYet
                }
            },
            Some(_) | None => {
                self.point_asked_for = Some(PointAskedFor {
                    point: point.clone(),
                    character: CharacterUnderThePoint::NotLookedFor,
                });
                Answer::NotYet
            }
        }
    }

    pub(crate) fn take_the_next_piece_of_work(&mut self) -> Option<Piece> {
        if let Some(to_look_under) = self.take_the_point_to_look_under() {
            return Some(Piece::LookUnderAPoint(to_look_under));
        }
        let does_the_chapter_asked_for_wait = matches!(
            self.chapters
                .get(self.chapter_asked_for.0)
                .map(|chapter| &chapter.pages),
            Some(Pages::NotLaidOut)
        );
        if !does_the_chapter_asked_for_wait {
            if let Some(to_search) = self.take_the_next_chapter_to_search() {
                return Some(Piece::Search(to_search));
            }
            if !self.out_of_date.is_empty() {
                return Some(Piece::Drop(mem::take(&mut self.out_of_date)));
            }
        }
        self.take_the_next_chapter_to_lay_out().map(Piece::LayOut)
    }

    fn take_the_next_chapter_to_search(&mut self) -> Option<ChapterToSearch> {
        let settings = self.settings.clone()?;
        let widths_of_words = self.widths_of_words.clone()?;
        let search = self.search.as_mut()?;
        let chapter = search.take_the_next_chapter_to_search()?;
        Some(ChapterToSearch {
            chapter,
            text: search.text().clone(),
            number_of_the_search: search.number(),
            settings,
            number_of_the_settings: self.number_of_the_settings,
            widths_of_words,
        })
    }

    pub(crate) fn hold_searched(&mut self, searched: SearchedChapter) -> MatchesOfTheSearch {
        match self
            .search
            .as_mut()
            .filter(|search| search.number() == searched.number_of_the_search)
        {
            Some(search) => search.hold(searched.chapter, searched.matches),
            None => MatchesOfTheSearch::StayedAsTheyWere,
        }
    }

    pub(crate) fn matches_of(&mut self, text: &SearchedText, from: Place) -> MatchesSoFar {
        match &self.search {
            Some(search) if search.is_of(text, from) => search.matches_so_far(),
            Some(_) | None => self.start_search(text.clone(), from).matches_so_far(),
        }
    }

    fn take_the_next_chapter_to_lay_out(&mut self) -> Option<ChapterToLayOut> {
        let settings = self.settings.clone()?;
        let widths_of_words = self.widths_of_words.clone()?;
        let chapter = self.next_chapter_to_lay_out()?;
        let held = self.chapters.get_mut(chapter)?;
        held.pages = Pages::InWork;
        Some(ChapterToLayOut {
            chapter: ChapterIndex(chapter),
            settings,
            number_of_the_settings: self.number_of_the_settings,
            widths_of_words,
        })
    }

    pub(crate) fn hold(&mut self, laid_out: LaidOutChapter) -> Result<(), LaidOutChapter> {
        if laid_out.number_of_the_settings != self.number_of_the_settings {
            return Err(laid_out);
        }
        let Some(held) = self.chapters.get_mut(laid_out.chapter.0) else {
            return Err(laid_out);
        };
        held.pages = Pages::LaidOut {
            content: laid_out.content,
            pages: laid_out.pages.into(),
            length: laid_out.length,
        };
        Ok(())
    }

    pub(crate) fn answer<T>(&mut self, answer: Result<T, NotLaidOutYet>) -> Answer<T> {
        match answer {
            Ok(answer) => Answer::Ready(answer),
            Err(not_laid_out_yet) => {
                self.chapter_asked_for = not_laid_out_yet.chapter;
                Answer::NotYet
            }
        }
    }

    pub(crate) fn has_chapter(&self, chapter: ChapterIndex) -> bool {
        chapter.0 < self.chapters.len()
    }

    pub(crate) fn pages_of(&self, chapter: ChapterIndex) -> Result<Arc<[Page]>, NotLaidOutYet> {
        match self.chapters.get(chapter.0).map(|held| &held.pages) {
            Some(Pages::LaidOut { pages, .. }) => Ok(pages.clone()),
            Some(Pages::NotLaidOut | Pages::InWork) => Err(NotLaidOutYet { chapter }),
            None => Ok(Arc::from([])),
        }
    }

    pub(crate) fn contents_between(
        &self,
        places: &Range<Place>,
    ) -> Result<Vec<ContentOfAChapter>, NotLaidOutYet> {
        self.chapters
            .iter()
            .enumerate()
            .take(places.end.chapter.0.saturating_add(1))
            .skip(places.start.chapter.0)
            .filter_map(|(index, held)| {
                let chapter = ChapterIndex(index);
                match &held.pages {
                    Pages::LaidOut { content, .. } => {
                        let content = content.clone()?;
                        Some(Ok(ContentOfAChapter { chapter, content }))
                    }
                    Pages::NotLaidOut | Pages::InWork => Some(Err(NotLaidOutYet { chapter })),
                }
            })
            .collect()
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

    pub(crate) fn place_of_anchor(
        &self,
        chapter: ChapterIndex,
        anchor: &AnchorName,
    ) -> Result<Option<Place>, NotLaidOutYet> {
        let start_of_the_chapter = Place {
            chapter,
            characters_from_chapter_start: CharacterCount(0),
        };
        let Some(held) = self.chapters.get(chapter.0) else {
            return Ok(Some(start_of_the_chapter));
        };
        let content = match &held.pages {
            Pages::LaidOut {
                content: Some(content),
                ..
            } => content,
            Pages::LaidOut { content: None, .. } => return Ok(Some(start_of_the_chapter)),
            Pages::NotLaidOut | Pages::InWork => return Err(NotLaidOutYet { chapter }),
        };
        Ok(content
            .anchors
            .iter()
            .find(|anchor_of_the_chapter| anchor_of_the_chapter.name == *anchor)
            .map(|anchor_of_the_chapter| Place {
                chapter,
                characters_from_chapter_start: anchor_of_the_chapter.characters_from_chapter_start,
            }))
    }

    pub(crate) fn chapter_lengths(&self) -> Option<Vec<CharacterCount>> {
        self.chapters
            .iter()
            .map(|held| match held.pages {
                Pages::LaidOut { length, .. } => Some(length),
                Pages::NotLaidOut | Pages::InWork => None,
            })
            .collect()
    }
}
