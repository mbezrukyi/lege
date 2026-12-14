use std::sync::Arc;

use content::{AnchorName, Chapter, ChapterIndex, CharacterCount, Column, Place};
use layout::{Page, page_holding};

use crate::widths_of_words::WidthsOfWords;
use crate::{Answer, ChapterCount, Direction, PageCount, SettingsOfTheLayout};

pub(crate) struct NotLaidOutYet {
    chapter: ChapterIndex,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct NumberOfTheSettings(u64);

#[derive(Clone)]
pub(crate) struct ContentForAColumn {
    pub(crate) column: Column,
    pub(crate) chapter: Option<Arc<Chapter>>,
}

enum Pages {
    NotLaidOut,
    InWork,
    LaidOut {
        pages: Arc<[Page]>,
        length: CharacterCount,
    },
}

struct HeldChapter {
    content: Option<ContentForAColumn>,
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
    pub(crate) held_content: Option<ContentForAColumn>,
    pub(crate) widths_of_words: Arc<WidthsOfWords>,
}

pub(crate) struct LaidOutChapter {
    pub(crate) chapter: ChapterIndex,
    pub(crate) number_of_the_settings: NumberOfTheSettings,
    pub(crate) content: ContentForAColumn,
    pub(crate) pages: Vec<Page>,
    pub(crate) length: CharacterCount,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Holding {
    Held,
    DroppedAsLaidOutForOtherSettings,
}

pub(crate) struct HeldChapters {
    settings: Option<SettingsOfTheLayout>,
    number_of_the_settings: NumberOfTheSettings,
    widths_of_words: Option<Arc<WidthsOfWords>>,
    chapters: Vec<HeldChapter>,
    chapter_asked_for: ChapterIndex,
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
            chapter_asked_for: ChapterIndex(0),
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
            self.widths_of_words = Some(Arc::new(WidthsOfWords::none_yet_for(&settings)));
        }
        self.settings = Some(settings);
        self.number_of_the_settings = NumberOfTheSettings(self.number_of_the_settings.0 + 1);
        for chapter in &mut self.chapters {
            chapter.pages = Pages::NotLaidOut;
        }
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

    pub(crate) fn has_a_chapter_to_lay_out(&self) -> bool {
        self.next_chapter_to_lay_out().is_some()
    }

    pub(crate) fn take_the_next_chapter_to_lay_out(&mut self) -> Option<ChapterToLayOut> {
        let settings = self.settings.clone()?;
        let widths_of_words = self.widths_of_words.clone()?;
        let chapter = self.next_chapter_to_lay_out()?;
        let held = self.chapters.get_mut(chapter)?;
        held.pages = Pages::InWork;
        Some(ChapterToLayOut {
            chapter: ChapterIndex(chapter),
            settings,
            number_of_the_settings: self.number_of_the_settings,
            held_content: held.content.clone(),
            widths_of_words,
        })
    }

    pub(crate) fn hold(&mut self, laid_out: LaidOutChapter) -> Holding {
        if laid_out.number_of_the_settings != self.number_of_the_settings {
            return Holding::DroppedAsLaidOutForOtherSettings;
        }
        let Some(held) = self.chapters.get_mut(laid_out.chapter.0) else {
            return Holding::DroppedAsLaidOutForOtherSettings;
        };
        held.content = Some(laid_out.content);
        held.pages = Pages::LaidOut {
            pages: laid_out.pages.into(),
            length: laid_out.length,
        };
        Holding::Held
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
        if !matches!(held.pages, Pages::LaidOut { .. }) {
            return Err(NotLaidOutYet { chapter });
        }
        let content_that_can_be_read = held
            .content
            .as_ref()
            .and_then(|content| content.chapter.as_ref());
        let Some(content) = content_that_can_be_read else {
            return Ok(Some(start_of_the_chapter));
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
