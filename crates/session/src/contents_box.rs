use std::cmp::Reverse;

use book::{ContentsEntry, ContentsLevel, ContentsTarget};
use content::{CharacterCount, Place};

use crate::book_strip::{BookStrip, PieceIndex};
use crate::list_box::{ListBox, Motion, RowCounts};
use crate::open_book::OpenBook;

#[derive(Debug, Clone, PartialEq)]
pub struct View {
    pub book_strip: BookStrip,
    pub shown_rows: Vec<Row>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Row {
    pub name: String,
    pub level: ContentsLevel,
    pub is_selected: bool,
}

pub(crate) struct ContentsBox {
    targets: Vec<ContentsTarget>,
    list_box: ListBox,
}

fn row_counts(targets: &[ContentsTarget], rows_that_fit: usize) -> RowCounts {
    RowCounts {
        in_list: targets.len(),
        that_fit: rows_that_fit,
    }
}

impl ContentsBox {
    pub(crate) fn open_on(
        contents: &[ContentsEntry],
        selected: usize,
        rows_that_fit: usize,
    ) -> ContentsBox {
        let targets: Vec<ContentsTarget> =
            contents.iter().map(|entry| entry.target.clone()).collect();
        ContentsBox {
            list_box: ListBox::open_on(selected, row_counts(&targets, rows_that_fit)),
            targets,
        }
    }

    pub(crate) fn selected_target(&self) -> Option<ContentsTarget> {
        self.targets.get(self.list_box.selected()).cloned()
    }

    pub(crate) fn move_by(&mut self, motion: Motion, count: Option<usize>, rows_that_fit: usize) {
        let rows = row_counts(&self.targets, rows_that_fit);
        self.list_box.move_by(motion, count, rows);
    }

    pub(crate) fn keep_selection_shown(&mut self, rows_that_fit: usize) {
        let rows = row_counts(&self.targets, rows_that_fit);
        self.list_box.keep_selection_shown(rows);
    }

    pub(crate) fn view(&self, open_book: &OpenBook, rows_that_fit: usize) -> View {
        let selected = self.list_box.selected();
        let top_level_entries_up_to_selected = open_book
            .table_of_contents
            .entries()
            .iter()
            .take(selected + 1)
            .filter(|entry| entry.level == ContentsLevel::TOP)
            .count();
        let selected_piece = PieceIndex(top_level_entries_up_to_selected.saturating_sub(1));
        let shown_rows = self
            .list_box
            .shown_rows(row_counts(&self.targets, rows_that_fit))
            .filter_map(|index| {
                let entry = open_book.table_of_contents.entries().get(index)?;
                Some(Row {
                    name: entry.name.clone(),
                    level: entry.level,
                    is_selected: index == selected,
                })
            })
            .collect();
        View {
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

impl OpenBook {
    pub(crate) fn contents_target_place(&self, target: &ContentsTarget) -> Place {
        target
            .anchor
            .as_ref()
            .and_then(|anchor| self.laid_out_book.anchor_place(target.chapter, anchor))
            .unwrap_or(Place {
                chapter: target.chapter,
                distance_from_chapter_start: CharacterCount(0),
            })
    }

    pub(crate) fn entry_holding_shown_page(&self) -> Option<usize> {
        let page_end = self.shown_page_end();
        let mut targets_latest_chapter_first: Vec<(usize, &ContentsTarget)> = self
            .table_of_contents
            .entries()
            .iter()
            .map(|entry| &entry.target)
            .enumerate()
            .filter(|(_, target)| target.chapter <= page_end.chapter)
            .collect();
        targets_latest_chapter_first.sort_by_key(|(_, target)| Reverse(target.chapter));
        targets_latest_chapter_first
            .chunk_by(|(_, target), (_, next_target)| target.chapter == next_target.chapter)
            .find_map(|chapter_targets| {
                chapter_targets
                    .iter()
                    .map(|(index, target)| (*index, self.contents_target_place(target)))
                    .filter(|(_, start)| *start <= self.place || *start < page_end)
                    .min_by_key(|(_, start)| Reverse(*start))
                    .map(|(index, _)| index)
            })
    }
}
