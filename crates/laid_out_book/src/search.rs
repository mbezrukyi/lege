use std::ops::Range;
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};

use content::{BlockText, ChapterIndex, CharacterCount, Place};

use crate::ChapterCount;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Match {
    pub chapter: ChapterIndex,
    pub characters: Range<CharacterCount>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Matches {
    of_each_chapter: Arc<[Arc<[Match]>]>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SearchedText {
    characters: Vec<char>,
    case: Case,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Case {
    Exact,
    Any,
}

enum SearchOfAChapter {
    NotSearched,
    InWork,
    Searched(Arc<[Match]>),
}

pub(crate) struct SearchOfTheBook {
    text: SearchedText,
    chapters: Mutex<Vec<SearchOfAChapter>>,
    has_searched_chapter: Condvar,
}

impl Match {
    pub fn place(&self) -> Place {
        Place {
            chapter: self.chapter,
            characters_from_chapter_start: self.characters.start,
        }
    }
}

impl Matches {
    pub fn count(&self) -> usize {
        self.of_each_chapter
            .iter()
            .map(|matches| matches.len())
            .sum()
    }

    pub fn of_chapter(&self, chapter: ChapterIndex) -> &[Match] {
        self.of_each_chapter
            .get(chapter.0)
            .map_or(&[], |matches| matches)
    }

    pub fn at(&self, index: usize) -> Option<&Match> {
        let mut index_in_the_chapter = index;
        for matches in self.of_each_chapter.iter() {
            if let Some(found) = matches.get(index_in_the_chapter) {
                return Some(found);
            }
            index_in_the_chapter -= matches.len();
        }
        None
    }

    pub fn count_before(&self, place: Place) -> usize {
        let in_the_chapters_before: usize = self
            .of_each_chapter
            .iter()
            .take(place.chapter.0)
            .map(|matches| matches.len())
            .sum();
        in_the_chapters_before
            + self
                .of_chapter(place.chapter)
                .partition_point(|found| found.place() < place)
    }

    pub fn index_of(&self, searched: &Match) -> Option<usize> {
        let index = self.count_before(searched.place());
        (self.at(index) == Some(searched)).then_some(index)
    }

    pub fn first_from(&self, place: Place) -> Option<&Match> {
        self.at(self.count_before(place)).or_else(|| self.at(0))
    }
}

impl SearchedText {
    pub fn of(text: &str) -> Option<SearchedText> {
        let characters: Vec<char> = text.chars().collect();
        if characters.is_empty() {
            return None;
        }
        let case = if characters.iter().any(|character| character.is_uppercase()) {
            Case::Exact
        } else {
            Case::Any
        };
        Some(SearchedText { characters, case })
    }

    pub(crate) fn matches_in(&self, chapter: ChapterIndex, texts: &[BlockText]) -> Vec<Match> {
        let mut matches = Vec::new();
        for block_text in texts {
            let text: Vec<char> = block_text.text.chars().collect();
            let mut offset = 0;
            while offset + self.characters.len() <= text.len() {
                if !self.is_at(&text[offset..]) {
                    offset += 1;
                    continue;
                }
                let start = block_text.start.0 + offset;
                matches.push(Match {
                    chapter,
                    characters: CharacterCount(start)
                        ..CharacterCount(start + self.characters.len()),
                });
                offset += self.characters.len();
            }
        }
        matches
    }

    fn is_at(&self, text: &[char]) -> bool {
        self.characters
            .iter()
            .zip(text)
            .all(|(searched, found)| match self.case {
                Case::Exact => searched == found,
                Case::Any => searched == found || found.to_lowercase().eq(searched.to_lowercase()),
            })
    }
}

impl SearchOfTheBook {
    pub(crate) fn of(
        text: SearchedText,
        ChapterCount(chapter_count): ChapterCount,
    ) -> SearchOfTheBook {
        SearchOfTheBook {
            text,
            chapters: Mutex::new(
                (0..chapter_count)
                    .map(|_| SearchOfAChapter::NotSearched)
                    .collect(),
            ),
            has_searched_chapter: Condvar::new(),
        }
    }

    pub(crate) fn text(&self) -> &SearchedText {
        &self.text
    }

    fn chapters(&self) -> MutexGuard<'_, Vec<SearchOfAChapter>> {
        self.chapters.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub(crate) fn has_chapter_to_search(&self) -> bool {
        self.chapters()
            .iter()
            .any(|chapter| matches!(chapter, SearchOfAChapter::NotSearched))
    }

    pub(crate) fn take_chapter_to_search(&self) -> Option<ChapterIndex> {
        let mut chapters = self.chapters();
        let index = chapters
            .iter()
            .position(|chapter| matches!(chapter, SearchOfAChapter::NotSearched))?;
        chapters[index] = SearchOfAChapter::InWork;
        Some(ChapterIndex(index))
    }

    pub(crate) fn hold(&self, chapter: ChapterIndex, matches: Arc<[Match]>) {
        if let Some(search_of_the_chapter) = self.chapters().get_mut(chapter.0) {
            *search_of_the_chapter = SearchOfAChapter::Searched(matches);
        }
        self.has_searched_chapter.notify_all();
    }

    pub(crate) fn wait_for_every_chapter(&self) -> Matches {
        let mut chapters = self.chapters();
        loop {
            let of_each_chapter: Option<Arc<[Arc<[Match]>]>> = chapters
                .iter()
                .map(|chapter| match chapter {
                    SearchOfAChapter::Searched(matches) => Some(matches.clone()),
                    SearchOfAChapter::NotSearched | SearchOfAChapter::InWork => None,
                })
                .collect();
            if let Some(of_each_chapter) = of_each_chapter {
                return Matches { of_each_chapter };
            }
            chapters = self
                .has_searched_chapter
                .wait(chapters)
                .unwrap_or_else(PoisonError::into_inner);
        }
    }
}

#[cfg(test)]
mod tests;
