use book::{ContentsEntry, ContentsLevel};
use content::{ChapterIndex, CharacterCount, Place};

use crate::OpenBook;
use crate::book_strip::{BookStrip, PieceIndex};
use crate::file_picker::FilePickerBox;
use crate::keys_box::KeysBox;
use crate::list_box::{ListBox, RowCounts};
use crate::recent_books::RecentBooksBox;

const END_OF_THE_CHAPTER: CharacterCount = CharacterCount(usize::MAX);

#[derive(Debug, Clone, PartialEq)]
pub enum ShownBox<'a> {
    TableOfContents(TableOfContents<'a>),
    Position(PositionBox<'a>),
    RecentBooks(RecentBooksBox<'a>),
    FilePicker(FilePickerBox<'a>),
    Keys(KeysBox<'a>),
}

#[derive(Debug, Clone, PartialEq)]
pub struct TableOfContents<'a> {
    pub book_strip: BookStrip,
    pub shown_rows: Vec<ContentsRow<'a>>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ContentsRow<'a> {
    pub name: &'a str,
    pub level: ContentsLevel,
    pub is_selected: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PositionBox<'a> {
    pub chapter_name: &'a str,
    pub book_strip: BookStrip,
    pub percent: Option<usize>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum MarksOnTheStrip {
    Shown,
    Hidden,
}

pub(crate) fn entry_holding(contents: &[ContentsEntry], chapter: ChapterIndex) -> Option<usize> {
    let mut entry_holding_the_chapter: Option<(usize, ChapterIndex)> = None;
    for (index, entry) in contents.iter().enumerate() {
        let starts_later = entry_holding_the_chapter.is_none_or(|(_, start)| entry.chapter > start);
        if entry.chapter <= chapter && starts_later {
            entry_holding_the_chapter = Some((index, entry.chapter));
        }
    }
    entry_holding_the_chapter.map(|(index, _)| index)
}

impl OpenBook {
    pub(crate) fn table_of_contents(
        &self,
        list_box: &ListBox,
        rows_that_fit_in_the_box: usize,
    ) -> TableOfContents<'_> {
        let rows = RowCounts {
            in_the_list: self.contents.len(),
            that_fit_in_the_box: rows_that_fit_in_the_box,
        };
        let top_level_entries_up_to_the_selected = self
            .contents
            .iter()
            .take(list_box.selected() + 1)
            .filter(|entry| entry.level == ContentsLevel::TOP)
            .count();
        let selected_piece = PieceIndex(top_level_entries_up_to_the_selected.saturating_sub(1));
        let shown_rows = list_box
            .shown_rows(rows)
            .filter_map(|index| {
                let entry = self.contents.get(index)?;
                Some(ContentsRow {
                    name: &entry.name,
                    level: entry.level,
                    is_selected: index == list_box.selected(),
                })
            })
            .collect();
        TableOfContents {
            book_strip: self.pieces.strip(
                self.chapter_lengths(),
                self.place,
                Some(selected_piece),
                std::iter::empty(),
            ),
            shown_rows,
        }
    }

    pub(crate) fn end_of_the_shown_page(&self) -> Place {
        let Some(shown) = self
            .shown
            .as_ref()
            .filter(|shown| shown.index == self.place.chapter)
        else {
            return self.place;
        };
        let start_of_the_next_page = shown
            .pages
            .iter()
            .map(|page| page.start)
            .find(|start| *start > self.place.characters_from_chapter_start);
        Place {
            chapter: self.place.chapter,
            characters_from_chapter_start: start_of_the_next_page.unwrap_or(END_OF_THE_CHAPTER),
        }
    }

    pub(crate) fn position_box(&self, marks: MarksOnTheStrip) -> PositionBox<'_> {
        let marks_to_show = match marks {
            MarksOnTheStrip::Shown => Some(&self.saved_book.marks),
            MarksOnTheStrip::Hidden => None,
        };
        PositionBox {
            chapter_name: entry_holding(&self.contents, self.place.chapter)
                .and_then(|index| self.contents.get(index))
                .map_or(self.title.as_str(), |entry| entry.name.as_str()),
            book_strip: self.pieces.strip(
                self.chapter_lengths(),
                self.place,
                None,
                marks_to_show
                    .into_iter()
                    .flatten()
                    .map(|(letter, place)| (letter.character(), *place)),
            ),
            percent: self
                .chapter_lengths()
                .map(|chapter_lengths| chapter_lengths.percent_at(self.end_of_the_shown_page())),
        }
    }
}
