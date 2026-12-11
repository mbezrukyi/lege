use std::ops::Range;

use content::{ChapterIndex, CharacterCount, Place};
use layout::TextOfTheChapter;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Match {
    pub chapter: ChapterIndex,
    pub characters: Range<CharacterCount>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) struct SearchNumber(u64);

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

impl Match {
    pub(crate) fn place(&self) -> Place {
        Place {
            chapter: self.chapter,
            characters_from_chapter_start: self.characters.start,
        }
    }
}

impl SearchNumber {
    pub(crate) fn next(self) -> SearchNumber {
        SearchNumber(self.0 + 1)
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

#[cfg(test)]
mod tests;
