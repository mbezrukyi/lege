use content::Name;

use crate::book_edge::BookEdge;
use crate::mark_list::{self, MarkList};
use crate::open_book::OpenBook;
use crate::percent::Percent;

#[derive(Debug, Clone, PartialEq)]
pub struct View {
    pub book_edge: BookEdge,
    pub inside: Inside,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Inside {
    Place {
        percent: Percent,
        chapter_name: Name,
    },
    Marks(mark_list::View),
}

impl OpenBook {
    pub(crate) fn position_box(&self, mark_list: Option<&MarkList>, rows_that_fit: usize) -> View {
        let chapter_lengths = self.chapter_lengths();
        let page_end = self.shown_page_end();
        let marks_on_edge = mark_list
            .into_iter()
            .flat_map(|_| &self.marks)
            .map(|(letter, place)| (letter.character(), *place));
        let book_edge = self
            .pieces()
            .edge(&chapter_lengths, page_end, None, marks_on_edge);
        let inside = match mark_list {
            Some(mark_list) if !self.marks.is_empty() => {
                Inside::Marks(mark_list.view(self, &chapter_lengths, rows_that_fit))
            }
            Some(_) | None => Inside::Place {
                percent: chapter_lengths.percent_at(page_end),
                chapter_name: self.entry_name_or_title(self.entry_holding_shown_page()),
            },
        };
        View { book_edge, inside }
    }
}
