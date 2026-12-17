use crate::book_strip::BookStrip;
use crate::contents_box::entry_holding;
use crate::open_book::OpenBook;
use crate::percent::Percent;

#[derive(Debug, Clone, PartialEq)]
pub struct PositionBox {
    pub chapter_name: String,
    pub book_strip: BookStrip,
    pub percent: Percent,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum MarksOnTheStrip {
    Shown,
    Hidden,
}

impl OpenBook {
    pub(crate) fn position_box(&self, marks: MarksOnTheStrip) -> PositionBox {
        let marks_to_show = match marks {
            MarksOnTheStrip::Shown => Some(&self.marks),
            MarksOnTheStrip::Hidden => None,
        };
        let chapter_lengths = self.chapter_lengths();
        PositionBox {
            chapter_name: entry_holding(&self.contents, self.place.chapter)
                .and_then(|index| self.contents.get(index))
                .map_or(&self.title, |entry| &entry.name)
                .clone(),
            book_strip: self.pieces.strip(
                &chapter_lengths,
                self.place,
                None,
                marks_to_show
                    .into_iter()
                    .flatten()
                    .map(|(letter, place)| (letter.character(), *place)),
            ),
            percent: chapter_lengths.percent_at(self.end_of_the_shown_page()),
        }
    }
}
