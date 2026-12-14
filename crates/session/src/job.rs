use std::sync::Arc;

use book::Book;
use content::{ChapterIndex, CharacterCount, Column, Place};
use std::ops::Range;

use layout::{Measurer, PageSettings, Pixels, Word, character_at, column_of_window, texts_of};

use crate::search::{Match, SearchNumber, SearchedText};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
pub(crate) struct DragNumber(u64);

pub(crate) struct WordUnderThePointer {
    pub(crate) word: Word,
    pub(crate) left: Pixels,
}

const BREAK_BETWEEN_COPIED_BLOCKS: &str = "\n";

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
    Search {
        number: SearchNumber,
        text: SearchedText,
        first_chapter: ChapterIndex,
        chapters_to_search: usize,
        stop: StopOfSearch,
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
    Searched {
        number: SearchNumber,
        matches: Vec<Match>,
        searched_chapters: usize,
    },
    CopiedText(String),
    FoundTheEndsOfADrag {
        number: DragNumber,
        chapter: ChapterIndex,
        character_of_the_press_and_character_dragged_to: Option<(CharacterCount, CharacterCount)>,
    },
}

impl DragNumber {
    pub(crate) fn next(self) -> DragNumber {
        DragNumber(self.0 + 1)
    }
}

impl Job {
    pub fn run(self, measurer: &dyn Measurer) -> WorkResult {
        let column = self.settings.column(measurer);
        let finished = match self.work {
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
