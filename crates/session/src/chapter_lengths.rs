use content::{ChapterIndex, CharacterCount, Place};

const WHOLE_BOOK_IN_PERCENT: usize = 100;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Percent(usize);

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ChapterLengths(pub(crate) Vec<CharacterCount>);

impl Percent {
    pub(crate) fn of(number: usize) -> Option<Percent> {
        (number <= WHOLE_BOOK_IN_PERCENT).then_some(Percent(number))
    }
}

impl ChapterLengths {
    pub(crate) fn place_at(&self, Percent(percent): Percent) -> Place {
        let length_of_the_book: usize = self.0.iter().map(|length| length.0).sum();
        let characters_before_the_place = length_of_the_book * percent / WHOLE_BOOK_IN_PERCENT;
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
