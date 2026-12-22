use content::{Name, Place};

use crate::chapter_lengths::ChapterLengths;
use crate::list_box::{self, Motion, RowCounts};
use crate::mark::{MarkLetter, Marks};
use crate::open_book::OpenBook;
use crate::percent::Percent;
use crate::{Key, Session, WheelDirection};

const MOST_SHOWN_ROWS: usize = 16;
const HALF_LIST_DOWN: Key = Key::Control('d');
const HALF_LIST_UP: Key = Key::Control('u');

#[derive(Debug, Clone, PartialEq)]
pub struct View {
    pub shown_rows: Vec<Row>,
    pub hides_rows_above: bool,
    pub hides_rows_below: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Row {
    pub letter: char,
    pub chapter_name: Name,
    pub percent: Percent,
}

#[derive(Debug, Default)]
pub(crate) struct MarkList {
    scrolled_to: Option<usize>,
}

fn row_counts(marks: &Marks, rows_that_fit: usize) -> RowCounts {
    RowCounts {
        in_list: marks.len(),
        that_fit: rows_that_fit.clamp(1, MOST_SHOWN_ROWS),
    }
}

fn in_book_order(marks: &Marks) -> Vec<(MarkLetter, Place)> {
    let mut ordered: Vec<(MarkLetter, Place)> = marks
        .iter()
        .map(|(letter, place)| (*letter, *place))
        .collect();
    ordered.sort_by_key(|(letter, place)| (*place, *letter));
    ordered
}

pub(crate) fn motion_of(key: Key) -> Option<Motion> {
    match key {
        HALF_LIST_DOWN => Some(Motion::HalfBoxDown),
        HALF_LIST_UP => Some(Motion::HalfBoxUp),
        _ => None,
    }
}

impl MarkList {
    pub(crate) fn scroll_by(
        &mut self,
        motion: Motion,
        count: Option<usize>,
        open_book: &OpenBook,
        rows_that_fit: usize,
    ) {
        let rows = row_counts(&open_book.marks, rows_that_fit);
        let first_shown_row = self.first_shown_row(open_book, rows);
        self.scrolled_to = Some(list_box::scrolled(first_shown_row, motion, count, rows));
    }

    pub(crate) fn view(
        &self,
        open_book: &OpenBook,
        chapter_lengths: &ChapterLengths,
        rows_that_fit: usize,
    ) -> View {
        let rows = row_counts(&open_book.marks, rows_that_fit);
        let first_shown_row = self.first_shown_row(open_book, rows);
        let end = (first_shown_row + rows.that_fit).min(rows.in_list);
        let shown_rows = in_book_order(&open_book.marks)
            .get(first_shown_row..end)
            .unwrap_or_default()
            .iter()
            .map(|(letter, place)| {
                let page_end = open_book.page_end_at(*place);
                Row {
                    letter: letter.character(),
                    chapter_name: open_book
                        .entry_name_or_title(open_book.entry_holding_page(*place, page_end)),
                    percent: chapter_lengths.percent_at(page_end),
                }
            })
            .collect();
        View {
            shown_rows,
            hides_rows_above: first_shown_row > 0,
            hides_rows_below: end < rows.in_list,
        }
    }

    fn first_shown_row(&self, open_book: &OpenBook, rows: RowCounts) -> usize {
        let last_first_shown_row = rows.in_list.saturating_sub(rows.that_fit);
        self.scrolled_to
            .unwrap_or_else(|| {
                let marks_before_user = open_book
                    .marks
                    .values()
                    .filter(|place| **place < open_book.place)
                    .count();
                marks_before_user.saturating_sub(rows.that_fit / 2)
            })
            .min(last_first_shown_row)
    }
}

impl Session {
    pub(crate) fn is_mark_list_shown(&self) -> bool {
        self.pending_keys.is_awaiting_mark_to_jump_to()
    }

    pub(crate) fn scroll_mark_list(&mut self, motion: Motion, count: Option<usize>) {
        if let Some(open_book) = &self.open_book {
            self.mark_list
                .scroll_by(motion, count, open_book, self.boxes.rows_that_fit());
        }
    }

    pub(crate) fn turn_wheel_over_mark_list(&mut self, direction: WheelDirection, notches: usize) {
        let motion = match direction {
            WheelDirection::TowardsUser => Motion::Down,
            WheelDirection::AwayFromUser => Motion::Up,
        };
        self.scroll_mark_list(motion, Some(notches));
    }
}

#[cfg(test)]
mod tests;
