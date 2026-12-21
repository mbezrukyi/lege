use std::cmp::Reverse;

use book::{ContentsEntry, ContentsLevel, ContentsTarget};
use content::{ChapterIndex, CharacterCount, Place};

use crate::book_edge::BookEdge;
use crate::list_box::{ListBox, Motion, RowCounts};
use crate::open_book::OpenBook;

#[derive(Debug, Clone, PartialEq)]
pub struct View {
    pub book_edge: BookEdge,
    pub shown_rows: Vec<Row>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Row {
    pub name: String,
    pub level: ContentsLevel,
    pub is_selected: bool,
    pub leads_to_chapter: bool,
}

pub(crate) struct ContentsBox {
    targets: Vec<Option<ContentsTarget>>,
    list_box: ListBox,
}

fn row_counts(targets: &[Option<ContentsTarget>], rows_that_fit: usize) -> RowCounts {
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
        let targets: Vec<Option<ContentsTarget>> =
            contents.iter().map(|entry| entry.target.clone()).collect();
        ContentsBox {
            list_box: ListBox::open_on(selected, row_counts(&targets, rows_that_fit)),
            targets,
        }
    }

    pub(crate) fn selected_target(&self) -> Option<ContentsTarget> {
        self.targets.get(self.list_box.selected())?.clone()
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
        let entries = open_book.table_of_contents.entries();
        let shown_rows = self
            .list_box
            .shown_rows(row_counts(&self.targets, rows_that_fit))
            .filter_map(|index| {
                let entry = entries.get(index)?;
                Some(Row {
                    name: entry.name.clone(),
                    level: entry.level,
                    is_selected: index == selected,
                    leads_to_chapter: entry.target.is_some(),
                })
            })
            .collect();
        View {
            book_edge: open_book.pieces().edge(
                &open_book.chapter_lengths(),
                open_book.shown_page_end(),
                Some(selected),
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
        self.last_entry_started(page_end.chapter, |start| {
            start <= self.place || start < page_end
        })
    }

    pub(crate) fn entry_holding(&self, place: Place) -> Option<usize> {
        self.last_entry_started(place.chapter, |start| start <= place)
    }

    pub(crate) fn entry_name_or_title(&self, entry: Option<usize>) -> String {
        entry
            .and_then(|index| self.table_of_contents.entries().get(index))
            .map_or(&self.title, |entry| &entry.name)
            .clone()
    }

    fn last_entry_started(
        &self,
        last_chapter: ChapterIndex,
        is_started: impl Fn(Place) -> bool,
    ) -> Option<usize> {
        let mut targets_latest_chapter_first: Vec<(usize, &ContentsTarget)> = self
            .table_of_contents
            .entries()
            .iter()
            .enumerate()
            .filter_map(|(index, entry)| Some((index, entry.target.as_ref()?)))
            .filter(|(_, target)| target.chapter <= last_chapter)
            .collect();
        targets_latest_chapter_first.sort_by_key(|(_, target)| Reverse(target.chapter));
        targets_latest_chapter_first
            .chunk_by(|(_, target), (_, next_target)| target.chapter == next_target.chapter)
            .find_map(|chapter_targets| {
                chapter_targets
                    .iter()
                    .map(|(index, target)| (*index, self.contents_target_place(target)))
                    .filter(|(_, start)| is_started(*start))
                    .max_by_key(|(_, start)| *start)
                    .map(|(index, _)| index)
            })
    }
}
