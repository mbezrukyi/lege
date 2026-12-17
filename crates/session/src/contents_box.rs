use book::{ContentsEntry, ContentsLevel};
use content::ChapterIndex;

use crate::book_strip::{BookStrip, PieceIndex};
use crate::list_box::{ListBox, Motion, RowCounts};
use crate::open_book::OpenBook;

#[derive(Debug, Clone, PartialEq)]
pub struct TableOfContents {
    pub book_strip: BookStrip,
    pub shown_rows: Vec<ContentsRow>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ContentsRow {
    pub name: String,
    pub level: ContentsLevel,
    pub is_selected: bool,
}

pub(crate) struct ContentsBox {
    chapters: Vec<ChapterIndex>,
    list_box: ListBox,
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

fn row_counts(chapters: &[ChapterIndex], rows_that_fit: usize) -> RowCounts {
    RowCounts {
        in_the_list: chapters.len(),
        that_fit_in_the_box: rows_that_fit,
    }
}

impl ContentsBox {
    pub(crate) fn open_on(
        contents: &[ContentsEntry],
        chapter: ChapterIndex,
        rows_that_fit: usize,
    ) -> ContentsBox {
        let chapters: Vec<ChapterIndex> = contents.iter().map(|entry| entry.chapter).collect();
        let selected = entry_holding(contents, chapter).unwrap_or(0);
        ContentsBox {
            list_box: ListBox::open_on(selected, row_counts(&chapters, rows_that_fit)),
            chapters,
        }
    }

    pub(crate) fn selected_chapter(&self) -> Option<ChapterIndex> {
        self.chapters.get(self.list_box.selected()).copied()
    }

    pub(crate) fn move_by(&mut self, motion: Motion, count: Option<usize>, rows_that_fit: usize) {
        let rows = row_counts(&self.chapters, rows_that_fit);
        self.list_box.move_by(motion, count, rows);
    }

    pub(crate) fn keep_selection_shown(&mut self, rows_that_fit: usize) {
        let rows = row_counts(&self.chapters, rows_that_fit);
        self.list_box.keep_the_selection_shown(rows);
    }

    pub(crate) fn view(&self, open_book: &OpenBook, rows_that_fit: usize) -> TableOfContents {
        let selected = self.list_box.selected();
        let top_level_entries_up_to_selected = open_book
            .contents
            .iter()
            .take(selected + 1)
            .filter(|entry| entry.level == ContentsLevel::TOP)
            .count();
        let selected_piece = PieceIndex(top_level_entries_up_to_selected.saturating_sub(1));
        let shown_rows = self
            .list_box
            .shown_rows(row_counts(&self.chapters, rows_that_fit))
            .filter_map(|index| {
                let entry = open_book.contents.get(index)?;
                Some(ContentsRow {
                    name: entry.name.clone(),
                    level: entry.level,
                    is_selected: index == selected,
                })
            })
            .collect();
        TableOfContents {
            book_strip: open_book.pieces.strip(
                &open_book.chapter_lengths(),
                open_book.place,
                Some(selected_piece),
                std::iter::empty(),
            ),
            shown_rows,
        }
    }
}
