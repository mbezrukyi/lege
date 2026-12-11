use std::sync::Arc;

use book::{Book, Column};
use content::{AnchorName, ChapterIndex, CharacterCount, Place};
use layout::{
    Measurer, Page, PageSettings, column_width, lay_out, lay_out_notice, length_of, page_holding,
    texts_of,
};

use crate::chapter_lengths::ChapterLengths;
use crate::link_labels::LinkNumber;
use crate::search::{Match, SearchNumber, SearchedText};

const WORDS_FOR_A_CHAPTER_THAT_CANNOT_BE_READ: &str = "this chapter cannot be read";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) struct LayoutGeneration(u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct PageCount(pub(crate) usize);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Landing {
    PagesAfterTheFirst(PageCount),
    PagesBeforeTheLast(PageCount),
    PageHolding(CharacterCount),
    PageHoldingThePlaceToKeep(CharacterCount),
}

impl Landing {
    pub(crate) const FIRST_PAGE: Landing = Landing::PagesAfterTheFirst(PageCount(0));
    pub(crate) const LAST_PAGE: Landing = Landing::PagesBeforeTheLast(PageCount(0));

    pub(crate) fn page_among(self, pages: &[Page]) -> usize {
        let last_page = pages.len().saturating_sub(1);
        match self {
            Landing::PagesAfterTheFirst(PageCount(pages_to_pass)) => pages_to_pass.min(last_page),
            Landing::PagesBeforeTheLast(PageCount(pages_to_pass)) => {
                last_page - pages_to_pass.min(last_page)
            }
            Landing::PageHolding(characters) | Landing::PageHoldingThePlaceToKeep(characters) => {
                page_holding(pages, characters)
            }
        }
    }

    pub(crate) fn past_the_chapter(
        self,
        chapter: ChapterIndex,
        pages_of_the_chapter: usize,
        chapter_count: usize,
    ) -> Option<(ChapterIndex, Landing)> {
        let stops_in_the_chapter = pages_of_the_chapter.max(1);
        match self {
            Landing::PagesAfterTheFirst(PageCount(pages_to_pass))
                if pages_to_pass >= stops_in_the_chapter && chapter.0 + 1 < chapter_count =>
            {
                Some((
                    ChapterIndex(chapter.0 + 1),
                    Landing::PagesAfterTheFirst(PageCount(pages_to_pass - stops_in_the_chapter)),
                ))
            }
            Landing::PagesBeforeTheLast(PageCount(pages_to_pass))
                if pages_to_pass >= stops_in_the_chapter && chapter.0 > 0 =>
            {
                Some((
                    ChapterIndex(chapter.0 - 1),
                    Landing::PagesBeforeTheLast(PageCount(pages_to_pass - stops_in_the_chapter)),
                ))
            }
            _ => None,
        }
    }
}

pub struct Job {
    pub(crate) book: Arc<Book>,
    pub(crate) settings: PageSettings,
    pub(crate) work: Work,
}

pub(crate) enum Work {
    LayOutChapter {
        chapter: ChapterIndex,
        landing: Landing,
        generation: LayoutGeneration,
    },
    MeasureEveryChapter,
    Search {
        number: SearchNumber,
        text: SearchedText,
        first_chapter: ChapterIndex,
        chapters_to_search: usize,
        stop: StopOfSearch,
    },
    FindAnchor {
        number: LinkNumber,
        chapter: ChapterIndex,
        anchor: AnchorName,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum StopOfSearch {
    AfterTheChapterWithAMatchFrom(Place),
    AfterTheLastChapter,
}

pub struct WorkResult {
    pub(crate) finished: Finished,
}

pub(crate) enum Finished {
    LaidOutChapter(LaidOutChapter),
    MeasuredEveryChapter {
        settings: PageSettings,
        lengths: ChapterLengths,
    },
    Searched {
        number: SearchNumber,
        matches: Vec<Match>,
        searched_chapters: usize,
    },
    LookedForAnchor {
        number: LinkNumber,
        place: Option<Place>,
    },
}

pub(crate) struct LaidOutChapter {
    pub(crate) chapter: ChapterIndex,
    pub(crate) landing: Landing,
    pub(crate) generation: LayoutGeneration,
    pub(crate) pages: Vec<Page>,
}

impl LayoutGeneration {
    pub(crate) fn next(self) -> LayoutGeneration {
        LayoutGeneration(self.0 + 1)
    }
}

impl Job {
    pub fn run(self, measurer: &dyn Measurer) -> WorkResult {
        let column = Column {
            width_in_pixels: column_width(&self.settings, measurer).0,
            text_size_in_pixels: self.settings.text_size.0,
        };
        let finished = match self.work {
            Work::LayOutChapter {
                chapter,
                landing,
                generation,
            } => Finished::LaidOutChapter(LaidOutChapter {
                chapter,
                landing,
                generation,
                pages: match self.book.chapter(chapter, column) {
                    Ok(content) => lay_out(&content, &self.settings, measurer),
                    Err(_) => lay_out_notice(
                        WORDS_FOR_A_CHAPTER_THAT_CANNOT_BE_READ,
                        &self.settings,
                        measurer,
                    ),
                },
            }),
            Work::MeasureEveryChapter => Finished::MeasuredEveryChapter {
                settings: self.settings,
                lengths: ChapterLengths(
                    (0..self.book.chapter_count())
                        .map(|index| {
                            self.book
                                .chapter(ChapterIndex(index), column)
                                .map_or(CharacterCount(0), |content| length_of(&content))
                        })
                        .collect(),
                ),
            },
            Work::Search {
                number,
                text,
                first_chapter,
                chapters_to_search,
                stop,
            } => {
                let chapter_count = self.book.chapter_count();
                let mut matches = Vec::new();
                let mut searched_chapters = 0;
                while searched_chapters < chapters_to_search.min(chapter_count) {
                    let chapter =
                        ChapterIndex((first_chapter.0 + searched_chapters) % chapter_count);
                    searched_chapters += 1;
                    let Ok(content) = self.book.chapter(chapter, column) else {
                        continue;
                    };
                    let matches_of_chapter = text.matches_in(chapter, &texts_of(&content));
                    let is_stop_reached = match stop {
                        StopOfSearch::AfterTheChapterWithAMatchFrom(place) => matches_of_chapter
                            .iter()
                            .any(|found| found.place() >= place),
                        StopOfSearch::AfterTheLastChapter => false,
                    };
                    matches.extend(matches_of_chapter);
                    if is_stop_reached {
                        break;
                    }
                }
                Finished::Searched {
                    number,
                    matches,
                    searched_chapters,
                }
            }
            Work::FindAnchor {
                number,
                chapter,
                anchor,
            } => Finished::LookedForAnchor {
                number,
                place: match self.book.chapter(chapter, column) {
                    Ok(content) => content
                        .anchors
                        .into_iter()
                        .find(|anchor_of_chapter| anchor_of_chapter.name == anchor)
                        .map(|anchor_of_chapter| Place {
                            chapter,
                            characters_from_chapter_start: anchor_of_chapter
                                .characters_from_chapter_start,
                        }),
                    Err(_) => Some(Place {
                        chapter,
                        characters_from_chapter_start: CharacterCount(0),
                    }),
                },
            },
        };
        WorkResult { finished }
    }
}
