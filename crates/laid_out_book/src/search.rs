use std::ops::Range;
use std::sync::Arc;

use content::{ChapterIndex, CharacterCount, Place};
use layout::TextOfTheChapter;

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
pub struct MatchesSoFar {
    pub matches: Matches,
    pub first_from_the_place: Option<Match>,
    pub is_the_whole_book_searched: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct NumberOfTheSearch(u64);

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
    from: Place,
    number: NumberOfTheSearch,
    chapters: Vec<SearchOfAChapter>,
    chapters_searched_from_the_place: ChapterCount,
    matches: Matches,
    first_match_from_the_place: Option<Match>,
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

impl Matches {
    pub fn none_yet() -> Matches {
        Matches {
            of_each_chapter: Arc::from([]),
        }
    }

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
}

impl MatchesSoFar {
    pub fn none_yet() -> MatchesSoFar {
        MatchesSoFar {
            matches: Matches::none_yet(),
            first_from_the_place: None,
            is_the_whole_book_searched: false,
        }
    }
}

impl NumberOfTheSearch {
    pub(crate) const OF_NO_SEARCH: NumberOfTheSearch = NumberOfTheSearch(0);

    pub(crate) fn next(self) -> NumberOfTheSearch {
        NumberOfTheSearch(self.0 + 1)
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
        text: SearchedText,
        from: Place,
        number: NumberOfTheSearch,
        ChapterCount(chapter_count): ChapterCount,
    ) -> SearchOfTheBook {
        SearchOfTheBook {
            text,
            from,
            number,
            chapters: (0..chapter_count)
                .map(|_| SearchOfAChapter::NotSearched)
                .collect(),
            chapters_searched_from_the_place: ChapterCount(0),
            matches: Matches::none_yet(),
            first_match_from_the_place: None,
        }
    }

    pub(crate) fn is_of(&self, text: &SearchedText, from: Place) -> bool {
        self.text == *text && self.from == from
    }

    pub(crate) fn number(&self) -> NumberOfTheSearch {
        self.number
    }

    pub(crate) fn text(&self) -> &SearchedText {
        &self.text
    }

    pub(crate) fn from(&self) -> Place {
        self.from
    }

    fn chapter_searched_as(&self, number_in_the_order_of_the_search: usize) -> usize {
        (self.from.chapter.0 + number_in_the_order_of_the_search) % self.chapters.len()
    }

    fn number_in_the_order_of_the_search(&self, chapter: usize) -> usize {
        let chapter_count = self.chapters.len();
        (chapter + chapter_count - self.from.chapter.0 % chapter_count) % chapter_count
    }

    pub(crate) fn next_chapter_to_search(&self) -> Option<ChapterIndex> {
        (self.chapters_searched_from_the_place.0..self.chapters.len())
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
        matches: Arc<[Match]>,
    ) -> MatchesOfTheSearch {
        let Some(search_of_the_chapter) = self.chapters.get_mut(chapter.0) else {
            return MatchesOfTheSearch::StayedAsTheyWere;
        };
        *search_of_the_chapter = SearchOfAChapter::Searched(matches);
        let searched_before = self.chapters_searched_from_the_place;
        while self.chapters_searched_from_the_place.0 < self.chapters.len()
            && matches!(
                self.chapters[self.chapter_searched_as(self.chapters_searched_from_the_place.0)],
                SearchOfAChapter::Searched(_)
            )
        {
            self.chapters_searched_from_the_place.0 += 1;
        }
        if self.chapters_searched_from_the_place == searched_before {
            return MatchesOfTheSearch::StayedAsTheyWere;
        }
        self.matches = self.matches_of_the_chapters_searched_from_the_place();
        if self.first_match_from_the_place.is_none() {
            self.first_match_from_the_place = self.find_the_first_match_from_the_place();
        }
        MatchesOfTheSearch::Grew
    }

    fn is_the_whole_book_searched(&self) -> bool {
        self.chapters_searched_from_the_place.0 == self.chapters.len()
    }

    fn matches_found_in(&self, chapter: usize) -> Arc<[Match]> {
        match &self.chapters[chapter] {
            SearchOfAChapter::Searched(matches) => matches.clone(),
            SearchOfAChapter::NotSearched | SearchOfAChapter::InWork => Arc::from([]),
        }
    }

    fn matches_of_the_chapters_searched_from_the_place(&self) -> Matches {
        let of_each_chapter = (0..self.chapters.len())
            .map(|chapter| {
                let is_searched_without_a_gap = self.number_in_the_order_of_the_search(chapter)
                    < self.chapters_searched_from_the_place.0;
                if is_searched_without_a_gap {
                    self.matches_found_in(chapter)
                } else {
                    Arc::from([])
                }
            })
            .collect();
        Matches { of_each_chapter }
    }

    fn find_the_first_match_from_the_place(&self) -> Option<Match> {
        let matches_of_the_chapter_of_the_place = self.matches.of_chapter(self.from.chapter);
        let first_before_the_place = matches_of_the_chapter_of_the_place
            .first()
            .filter(|_| self.is_the_whole_book_searched());
        matches_of_the_chapter_of_the_place
            .iter()
            .find(|found| found.place() >= self.from)
            .or_else(|| {
                (0..self.chapters_searched_from_the_place.0)
                    .map(|number_in_the_order| {
                        ChapterIndex(self.chapter_searched_as(number_in_the_order))
                    })
                    .filter(|chapter| *chapter != self.from.chapter)
                    .find_map(|chapter| self.matches.of_chapter(chapter).first())
            })
            .or(first_before_the_place)
            .cloned()
    }

    pub(crate) fn matches_so_far(&self) -> MatchesSoFar {
        MatchesSoFar {
            matches: self.matches.clone(),
            first_from_the_place: self.first_match_from_the_place.clone(),
            is_the_whole_book_searched: self.is_the_whole_book_searched(),
        }
    }
}

#[cfg(test)]
mod tests;
