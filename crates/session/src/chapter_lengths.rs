use content::{ChapterIndex, CharacterCount, Place};

use crate::percent::Percent;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ChapterLengths(pub(crate) Vec<CharacterCount>);

impl ChapterLengths {
    pub(crate) fn percent_at(&self, place: Place) -> Percent {
        Percent::from_part(self.distance_from_book_start(place).0, self.book_length().0)
    }

    pub(crate) fn distance_from_book_start(&self, place: Place) -> CharacterCount {
        let earlier_chapters_length: CharacterCount =
            self.0.iter().take(place.chapter.0).copied().sum();
        let chapter_length = self.0.get(place.chapter.0).copied().unwrap_or_default();
        earlier_chapters_length + place.distance_from_chapter_start.min(chapter_length)
    }

    pub(crate) fn place_at(&self, percent: Percent) -> Place {
        let distance_from_book_start = percent.part_of(self.book_length().0);
        let mut earlier_chapters_length = CharacterCount(0);
        let mut place = Place::default();
        for (index, length) in self.0.iter().enumerate() {
            if *length == CharacterCount(0) {
                continue;
            }
            let distance_from_chapter_start =
                CharacterCount(distance_from_book_start - earlier_chapters_length.0);
            place = Place {
                chapter: ChapterIndex(index),
                distance_from_chapter_start: distance_from_chapter_start.min(*length),
            };
            if distance_from_chapter_start < *length {
                break;
            }
            earlier_chapters_length += *length;
        }
        place
    }

    pub(crate) fn book_length(&self) -> CharacterCount {
        self.0.iter().copied().sum()
    }
}

#[cfg(test)]
mod tests;
