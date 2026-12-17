use content::{ChapterIndex, CharacterCount, Place};

use crate::percent::Percent;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ChapterLengths(pub(crate) Vec<CharacterCount>);

impl ChapterLengths {
    pub(crate) fn percent_at(&self, place: Place) -> Percent {
        let length_of_the_book: usize = self.0.iter().map(|length| length.0).sum();
        let characters_in_earlier_chapters: usize = self
            .0
            .iter()
            .take(place.chapter.0)
            .map(|length| length.0)
            .sum();
        let length_of_the_chapter = self.0.get(place.chapter.0).map_or(0, |length| length.0);
        let characters_before_the_place = characters_in_earlier_chapters
            + place
                .characters_from_chapter_start
                .0
                .min(length_of_the_chapter);
        Percent::from_part(characters_before_the_place, length_of_the_book)
    }

    pub(crate) fn place_at(&self, percent: Percent) -> Place {
        let length_of_the_book: usize = self.0.iter().map(|length| length.0).sum();
        let characters_before_the_place = percent.part_of(length_of_the_book);
        let mut characters_before_the_chapter = 0;
        let mut place = Place::default();
        for (index, length) in self.0.iter().enumerate() {
            if length.0 == 0 {
                continue;
            }
            let characters_into_the_chapter =
                characters_before_the_place - characters_before_the_chapter;
            place = Place {
                chapter: ChapterIndex(index),
                characters_from_chapter_start: CharacterCount(
                    characters_into_the_chapter.min(length.0),
                ),
            };
            if characters_into_the_chapter < length.0 {
                break;
            }
            characters_before_the_chapter += length.0;
        }
        place
    }
}

#[cfg(test)]
mod tests;
