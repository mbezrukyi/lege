use std::sync::Arc;

use book::Book;
use content::{AnchorName, ChapterIndex, CharacterCount, Column, Place};
use std::ops::Range;

use layout::{
    Measurer, Page, PageSettings, Pixels, Word, character_at, column_of_window, lay_out,
    lay_out_notice, length_of, page_holding, texts_of,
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
pub(crate) struct ChapterCount(pub(crate) usize);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
pub(crate) struct DragNumber(u64);

pub(crate) struct WordUnderThePointer {
    pub(crate) word: Word,
    pub(crate) left: Pixels,
}

const BREAK_BETWEEN_COPIED_BLOCKS: &str = "\n";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Landing {
    PagesAfterTheFirst(PageCount),
    PagesBeforeTheLast(PageCount),
    PageHolding(CharacterCount),
    PageHoldingThePlaceToKeep(CharacterCount),
    FirstPageChaptersFurther(ChapterCount),
    FirstPageChaptersBack(ChapterCount),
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
            Landing::FirstPageChaptersFurther(_) | Landing::FirstPageChaptersBack(_) => 0,
        }
    }

    pub(crate) fn is_a_jump_to_another_chapter(self) -> bool {
        matches!(
            self,
            Landing::FirstPageChaptersFurther(_) | Landing::FirstPageChaptersBack(_)
        )
    }

    fn past_the_chapter(
        self,
        chapter: ChapterIndex,
        pages_of_the_chapter: usize,
        chapter_count: usize,
    ) -> Option<(ChapterIndex, Landing)> {
        let is_empty = pages_of_the_chapter == 0;
        let following = || (chapter.0 + 1 < chapter_count).then(|| ChapterIndex(chapter.0 + 1));
        let preceding = || chapter.0.checked_sub(1).map(ChapterIndex);
        match self {
            Landing::PagesAfterTheFirst(PageCount(pages_to_pass))
                if pages_to_pass >= pages_of_the_chapter =>
            {
                let pages_left_to_pass = PageCount(pages_to_pass - pages_of_the_chapter);
                Some((
                    following()?,
                    Landing::PagesAfterTheFirst(pages_left_to_pass),
                ))
            }
            Landing::PagesBeforeTheLast(PageCount(pages_to_pass))
                if pages_to_pass >= pages_of_the_chapter =>
            {
                let pages_left_to_pass = PageCount(pages_to_pass - pages_of_the_chapter);
                Some((
                    preceding()?,
                    Landing::PagesBeforeTheLast(pages_left_to_pass),
                ))
            }
            Landing::PageHolding(_) | Landing::PageHoldingThePlaceToKeep(_) if is_empty => {
                Some((following()?, Landing::FIRST_PAGE))
            }
            Landing::FirstPageChaptersFurther(_) if is_empty => Some((following()?, self)),
            Landing::FirstPageChaptersBack(_) if is_empty => Some((preceding()?, self)),
            Landing::FirstPageChaptersFurther(ChapterCount(chapters_to_pass))
                if chapters_to_pass > 0 =>
            {
                let chapters_left_to_pass = ChapterCount(chapters_to_pass - 1);
                Some((
                    following()?,
                    Landing::FirstPageChaptersFurther(chapters_left_to_pass),
                ))
            }
            Landing::FirstPageChaptersBack(ChapterCount(chapters_to_pass))
                if chapters_to_pass > 0 =>
            {
                let chapters_left_to_pass = ChapterCount(chapters_to_pass - 1);
                Some((
                    preceding()?,
                    Landing::FirstPageChaptersBack(chapters_left_to_pass),
                ))
            }
            _ => None,
        }
    }

    fn turned_at_an_end_of_the_book(self) -> Landing {
        match self {
            Landing::PagesAfterTheFirst(_)
            | Landing::PageHolding(_)
            | Landing::PageHoldingThePlaceToKeep(_) => Landing::LAST_PAGE,
            Landing::PagesBeforeTheLast(_) => Landing::FIRST_PAGE,
            Landing::FirstPageChaptersFurther(_) => Landing::FirstPageChaptersBack(ChapterCount(0)),
            Landing::FirstPageChaptersBack(_) => Landing::FirstPageChaptersFurther(ChapterCount(0)),
        }
    }
}

struct ChapterThatShowsSomething {
    chapter: ChapterIndex,
    landing: Landing,
    pages: Vec<Page>,
}

fn chapter_that_shows_something(
    first_chapter: ChapterIndex,
    first_landing: Landing,
    chapter_count: usize,
    pages_of: impl Fn(ChapterIndex) -> Vec<Page>,
) -> Option<ChapterThatShowsSomething> {
    let mut chapter = first_chapter;
    let mut landing = first_landing;
    let mut has_turned_at_an_end_of_the_book = false;
    loop {
        let pages = pages_of(chapter);
        if let Some((next_chapter, next_landing)) =
            landing.past_the_chapter(chapter, pages.len(), chapter_count)
        {
            chapter = next_chapter;
            landing = next_landing;
        } else if !pages.is_empty() {
            return Some(ChapterThatShowsSomething {
                chapter,
                landing,
                pages,
            });
        } else if has_turned_at_an_end_of_the_book {
            return None;
        } else {
            has_turned_at_an_end_of_the_book = true;
            landing = landing.turned_at_an_end_of_the_book();
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct LayoutSettings {
    pub(crate) page: PageSettings,
    pub(crate) text_size: Pixels,
    pub(crate) column_width_in_characters: usize,
}

impl LayoutSettings {
    fn column(&self, measurer: &dyn Measurer) -> Column {
        column_of_window(
            self.page.window_width,
            self.text_size,
            self.column_width_in_characters,
            measurer,
        )
    }
}

pub struct Job {
    pub(crate) book: Arc<Book>,
    pub(crate) settings: LayoutSettings,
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
    CopyText {
        selected: Range<Place>,
    },
    FindTheEndsOfADrag {
        number: DragNumber,
        chapter: ChapterIndex,
        word_of_the_press: WordUnderThePointer,
        word_dragged_to: WordUnderThePointer,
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
    FoundThatEveryChapterIsEmpty {
        generation: LayoutGeneration,
    },
    MeasuredEveryChapter {
        book: Arc<Book>,
        settings: LayoutSettings,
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
    CopiedText(String),
    FoundTheEndsOfADrag {
        number: DragNumber,
        chapter: ChapterIndex,
        character_of_the_press_and_character_dragged_to: Option<(CharacterCount, CharacterCount)>,
    },
}

pub(crate) struct LaidOutChapter {
    pub(crate) chapter: ChapterIndex,
    pub(crate) landing: Landing,
    pub(crate) generation: LayoutGeneration,
    pub(crate) pages: Vec<Page>,
}

impl DragNumber {
    pub(crate) fn next(self) -> DragNumber {
        DragNumber(self.0 + 1)
    }
}

impl LayoutGeneration {
    pub(crate) fn next(self) -> LayoutGeneration {
        LayoutGeneration(self.0 + 1)
    }
}

impl Job {
    pub fn run(self, measurer: &dyn Measurer) -> WorkResult {
        let column = self.settings.column(measurer);
        let page_settings = &self.settings.page;
        let finished = match self.work {
            Work::LayOutChapter {
                chapter,
                landing,
                generation,
            } => {
                let pages_of = |chapter: ChapterIndex| match self.book.chapter(chapter, column) {
                    Ok(content) => lay_out(&content, column, page_settings, measurer),
                    Err(_) => lay_out_notice(
                        WORDS_FOR_A_CHAPTER_THAT_CANNOT_BE_READ,
                        column,
                        page_settings,
                        measurer,
                    ),
                };
                let chapter_count = self.book.chapter_count();
                match chapter_that_shows_something(chapter, landing, chapter_count, pages_of) {
                    Some(shown) => Finished::LaidOutChapter(LaidOutChapter {
                        chapter: shown.chapter,
                        landing: shown.landing,
                        generation,
                        pages: shown.pages,
                    }),
                    None => Finished::FoundThatEveryChapterIsEmpty { generation },
                }
            }
            Work::MeasureEveryChapter => {
                let lengths = ChapterLengths(
                    (0..self.book.chapter_count())
                        .map(|index| {
                            self.book
                                .chapter(ChapterIndex(index), column)
                                .map_or(CharacterCount(0), |content| length_of(&content))
                        })
                        .collect(),
                );
                Finished::MeasuredEveryChapter {
                    book: self.book,
                    settings: self.settings,
                    lengths,
                }
            }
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
            Work::CopyText { selected } => {
                let mut copied_blocks: Vec<String> = Vec::new();
                for index in selected.start.chapter.0..=selected.end.chapter.0 {
                    let chapter = ChapterIndex(index);
                    let Ok(content) = self.book.chapter(chapter, column) else {
                        continue;
                    };
                    let first_selected = if chapter == selected.start.chapter {
                        selected.start.characters_from_chapter_start.0
                    } else {
                        0
                    };
                    let after_the_last_selected = if chapter == selected.end.chapter {
                        selected.end.characters_from_chapter_start.0
                    } else {
                        usize::MAX
                    };
                    for text_of_a_block in texts_of(&content) {
                        let selected_of_the_block: String = text_of_a_block
                            .text
                            .chars()
                            .enumerate()
                            .filter(|(index_in_the_block, _)| {
                                let character = text_of_a_block.start.0 + index_in_the_block;
                                (first_selected..after_the_last_selected).contains(&character)
                            })
                            .map(|(_, character)| character)
                            .collect();
                        if !selected_of_the_block.is_empty() {
                            copied_blocks.push(selected_of_the_block);
                        }
                    }
                }
                Finished::CopiedText(copied_blocks.join(BREAK_BETWEEN_COPIED_BLOCKS))
            }
            Work::FindTheEndsOfADrag {
                number,
                chapter,
                word_of_the_press,
                word_dragged_to,
            } => {
                let character_under = |pointer: &WordUnderThePointer| {
                    character_at(&pointer.word, pointer.left, measurer)
                };
                Finished::FoundTheEndsOfADrag {
                    number,
                    chapter,
                    character_of_the_press_and_character_dragged_to: character_under(
                        &word_of_the_press,
                    )
                    .zip(character_under(&word_dragged_to)),
                }
            }
        };
        WorkResult { finished }
    }
}
