use std::ops::Range;
use std::sync::Arc;

use content::{ChapterIndex, CharacterCount, Place};
use layout::TextOfTheChapter;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Match {
    pub chapter: ChapterIndex,
    pub characters: Range<CharacterCount>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MatchesSoFar {
    pub matches: Arc<[Match]>,
    pub is_the_whole_book_searched: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct NumberOfTheSearch(u64);

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct SearchedText {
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
    Searched(Vec<Match>),
}

pub(crate) struct SearchOfTheBook {
    typed_text: String,
    text: SearchedText,
    from: Place,
    number: NumberOfTheSearch,
    chapters: Vec<SearchOfAChapter>,
    chapters_searched_from_the_place: usize,
    matches_so_far: Arc<[Match]>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum MatchesOfTheSearch {
    Grew,
    StayedAsTheyWere,
}

impl Match {
    pub fn place(&self) -> Place {
        Place {
            chapter: self.chapter,
            characters_from_chapter_start: self.characters.start,
        }
    }
}

impl MatchesSoFar {
    pub(crate) fn of_a_text_that_nothing_matches() -> MatchesSoFar {
        MatchesSoFar {
            matches: Arc::from([]),
            is_the_whole_book_searched: true,
        }
    }
}

impl NumberOfTheSearch {
    pub(crate) const FIRST: NumberOfTheSearch = NumberOfTheSearch(0);

    pub(crate) fn next(self) -> NumberOfTheSearch {
        NumberOfTheSearch(self.0 + 1)
    }
}

impl SearchedText {
    pub(crate) fn of(text: &str) -> Option<SearchedText> {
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

    pub(crate) fn matches_in(
        &self,
        chapter: ChapterIndex,
        texts: &[TextOfTheChapter],
    ) -> Vec<Match> {
        let mut matches = Vec::new();
        for text_of_the_chapter in texts {
            let text: Vec<char> = text_of_the_chapter.text.chars().collect();
            let mut offset = 0;
            while offset + self.characters.len() <= text.len() {
                if !self.is_at(&text[offset..]) {
                    offset += 1;
                    continue;
                }
                let start = text_of_the_chapter.start.0 + offset;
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
        typed_text: &str,
        text: SearchedText,
        from: Place,
        number: NumberOfTheSearch,
        chapter_count: usize,
    ) -> SearchOfTheBook {
        SearchOfTheBook {
            typed_text: typed_text.to_string(),
            text,
            from,
            number,
            chapters: (0..chapter_count)
                .map(|_| SearchOfAChapter::NotSearched)
                .collect(),
            chapters_searched_from_the_place: 0,
            matches_so_far: Arc::from([]),
        }
    }

    pub(crate) fn is_of(&self, typed_text: &str, from: Place) -> bool {
        self.typed_text == typed_text && self.from == from
    }

    pub(crate) fn number(&self) -> NumberOfTheSearch {
        self.number
    }

    pub(crate) fn text(&self) -> &SearchedText {
        &self.text
    }

    fn chapter_searched_as(&self, number_in_the_order_of_the_search: usize) -> usize {
        (self.from.chapter.0 + number_in_the_order_of_the_search) % self.chapters.len()
    }

    fn number_in_the_order_of_the_search(&self, chapter: usize) -> usize {
        let chapter_count = self.chapters.len();
        (chapter + chapter_count - self.from.chapter.0 % chapter_count) % chapter_count
    }

    pub(crate) fn next_chapter_to_search(&self) -> Option<ChapterIndex> {
        (self.chapters_searched_from_the_place..self.chapters.len())
            .map(|number_in_the_order| self.chapter_searched_as(number_in_the_order))
            .find(|chapter| matches!(self.chapters[*chapter], SearchOfAChapter::NotSearched))
            .map(ChapterIndex)
    }

    pub(crate) fn take_the_next_chapter_to_search(&mut self) -> Option<ChapterIndex> {
        let chapter = self.next_chapter_to_search()?;
        self.chapters[chapter.0] = SearchOfAChapter::InWork;
        Some(chapter)
    }

    pub(crate) fn hold(
        &mut self,
        chapter: ChapterIndex,
        matches: Vec<Match>,
    ) -> MatchesOfTheSearch {
        let Some(search_of_the_chapter) = self.chapters.get_mut(chapter.0) else {
            return MatchesOfTheSearch::StayedAsTheyWere;
        };
        *search_of_the_chapter = SearchOfAChapter::Searched(matches);
        let searched_before = self.chapters_searched_from_the_place;
        while self.chapters_searched_from_the_place < self.chapters.len()
            && matches!(
                self.chapters[self.chapter_searched_as(self.chapters_searched_from_the_place)],
                SearchOfAChapter::Searched(_)
            )
        {
            self.chapters_searched_from_the_place += 1;
        }
        if self.chapters_searched_from_the_place == searched_before {
            return MatchesOfTheSearch::StayedAsTheyWere;
        }
        self.matches_so_far = self
            .chapters
            .iter()
            .enumerate()
            .filter(|(chapter, _)| {
                self.number_in_the_order_of_the_search(*chapter)
                    < self.chapters_searched_from_the_place
            })
            .flat_map(|(_, search_of_the_chapter)| match search_of_the_chapter {
                SearchOfAChapter::Searched(matches) => matches.as_slice(),
                SearchOfAChapter::NotSearched | SearchOfAChapter::InWork => &[],
            })
            .cloned()
            .collect();
        MatchesOfTheSearch::Grew
    }

    pub(crate) fn matches_so_far(&self) -> MatchesSoFar {
        MatchesSoFar {
            matches: self.matches_so_far.clone(),
            is_the_whole_book_searched: self.chapters_searched_from_the_place
                == self.chapters.len(),
        }
    }
}

#[cfg(test)]
mod tests;
