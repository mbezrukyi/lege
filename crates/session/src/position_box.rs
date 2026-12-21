use crate::book_edge::BookEdge;
use crate::open_book::OpenBook;
use crate::percent::Percent;

#[derive(Debug, Clone, PartialEq)]
pub struct View {
    pub chapter_name: String,
    pub book_edge: BookEdge,
    pub percent: Percent,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum EdgeMarks {
    Shown,
    Hidden,
}

impl OpenBook {
    pub(crate) fn position_box(&self, marks: EdgeMarks) -> View {
        let marks_to_show = match marks {
            EdgeMarks::Shown => Some(&self.marks),
            EdgeMarks::Hidden => None,
        };
        let chapter_lengths = self.chapter_lengths();
        let page_end = self.shown_page_end();
        View {
            chapter_name: self
                .entry_holding_shown_page()
                .and_then(|index| self.table_of_contents.entries().get(index))
                .map_or(&self.title, |entry| &entry.name)
                .clone(),
            book_edge: self.pieces().edge(
                &chapter_lengths,
                page_end,
                None,
                marks_to_show
                    .into_iter()
                    .flatten()
                    .map(|(letter, place)| (letter.character(), *place)),
            ),
            percent: chapter_lengths.percent_at(page_end),
        }
    }
}
