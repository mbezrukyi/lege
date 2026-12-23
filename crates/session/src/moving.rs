use content::{ChapterIndex, CharacterCount, Place};
use laid_out_book::{BookPage, ChapterCount, Direction, LaidOutBook, PageCount};
use layout::Pixels;
use layout::wide_tables::Scroll;

use crate::jump_list::{JumpList, StepCount};
use crate::mark::MarkLetter;
use crate::percent::Percent;
use crate::search::Step;
use crate::setting::Setting;
use crate::{HeldKey, NotchCount, Session, WheelDirection, WindowRequests};

const WORDS_FOR_UNSET_MARK: &str = "mark not set";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum AskedPage {
    AtPlace,
    ToRestOn,
}

impl Session {
    pub(crate) fn turn_wheel(
        &mut self,
        direction: WheelDirection,
        NotchCount(notches): NotchCount,
        held_key: HeldKey,
    ) -> WindowRequests {
        let is_wheel_ignored = self.is_page_covered() || self.link_labels.is_some();
        if is_wheel_ignored {
            return WindowRequests::default();
        }
        if self.is_mark_list_shown() {
            self.turn_wheel_over_mark_list(direction, notches);
            return WindowRequests::default();
        }
        match (held_key, direction) {
            (HeldKey::None, wheel_direction) => {
                let direction = match wheel_direction {
                    WheelDirection::TowardsUser => Direction::Forward,
                    WheelDirection::AwayFromUser => Direction::Back,
                };
                if self.visual_mode.is_some() {
                    self.turn_and_put_cursor_on_new_page(direction, PageCount(notches))
                } else {
                    self.turn(direction, PageCount(notches))
                }
            }
            (HeldKey::Control, wheel_direction) => {
                let step = Step {
                    direction: match wheel_direction {
                        WheelDirection::AwayFromUser => Direction::Forward,
                        WheelDirection::TowardsUser => Direction::Back,
                    },
                    count: StepCount(notches),
                };
                self.step_setting(Setting::TextSize, step)
            }
        }
    }

    pub(crate) fn turn_wheel_sideways(&mut self, rightwards: Pixels) -> WindowRequests {
        let is_wheel_ignored = self.is_page_covered()
            || self.link_labels.is_some()
            || self.is_mark_list_shown()
            || self.visual_mode.is_some();
        if is_wheel_ignored {
            return WindowRequests::default();
        }
        self.scroll_wide_tables(&Scroll::RightBy(rightwards))
    }

    pub(crate) fn scroll_wide_tables(&mut self, scroll: &Scroll) -> WindowRequests {
        if let Some(open_book) = &mut self.open_book {
            open_book.scroll_wide_tables(scroll);
        }
        WindowRequests::default()
    }

    pub(crate) fn turn(&mut self, direction: Direction, pages: PageCount) -> WindowRequests {
        let shown_page_start = self
            .open_book
            .as_ref()
            .and_then(|open_book| open_book.shown.as_ref())
            .map(BookPage::start);
        match shown_page_start {
            Some(from) => self.turn_from(from, pages, direction),
            None => WindowRequests::default(),
        }
    }

    pub(crate) fn turn_from(
        &mut self,
        from: Place,
        pages: PageCount,
        direction: Direction,
    ) -> WindowRequests {
        let Some(laid_out_book) = self.laid_out_book() else {
            return WindowRequests::default();
        };
        let place = laid_out_book.place_pages_away(from, pages, direction);
        if place == from {
            return self.stay_on_place();
        }
        self.show_page_holding(place)
    }

    fn leave_place_by_jump(&mut self) {
        if let Some(open_book) = &mut self.open_book {
            open_book.jump_list.leave(open_book.place);
        }
    }

    pub(crate) fn jump_to_place(&mut self, place: Place) -> WindowRequests {
        self.leave_place_by_jump();
        if let Some(visual_mode) = &mut self.visual_mode {
            visual_mode.jump_to(place);
        }
        self.go_to_place(place)
    }

    pub(crate) fn jump_to_start_of(&mut self, chapter: ChapterIndex) -> WindowRequests {
        self.jump_to_place(Place {
            chapter,
            distance_from_chapter_start: CharacterCount(0),
        })
    }

    pub(crate) fn jump_to_book_end(&mut self) -> WindowRequests {
        let Some(open_book) = &self.open_book else {
            return WindowRequests::default();
        };
        let after_last_chapter = ChapterIndex(open_book.book.chapter_count());
        self.jump_to_start_of(after_last_chapter)
    }

    pub(crate) fn jump_to_another_chapter(
        &mut self,
        direction: Direction,
        chapters: ChapterCount,
    ) -> WindowRequests {
        let (Some(from), Some(laid_out_book)) = (self.shown_page_start(), self.laid_out_book())
        else {
            return WindowRequests::default();
        };
        let place = laid_out_book.place_chapters_away(from, chapters, direction);
        if place.chapter == from.chapter {
            return self.stay_on_place();
        }
        self.jump_to_place(place)
    }

    pub(crate) fn jump_to_percent(&mut self, percent: Percent) -> WindowRequests {
        let Some(open_book) = &self.open_book else {
            return WindowRequests::default();
        };
        let place = open_book.chapter_lengths().place_at(percent);
        self.jump_to_place(place)
    }

    pub(crate) fn return_to_place_before_last_jump(&mut self) -> WindowRequests {
        let place_before_last_jump = self
            .open_book
            .as_ref()
            .and_then(|open_book| open_book.jump_list.place_before_last_jump());
        match place_before_last_jump {
            Some(place) => self.jump_to_place(place),
            None => WindowRequests::default(),
        }
    }

    pub(crate) fn jump_to_mark(
        &mut self,
        letter: MarkLetter,
    ) -> Result<WindowRequests, &'static str> {
        let Some(open_book) = &self.open_book else {
            return Ok(WindowRequests::default());
        };
        let place = *open_book.marks.get(&letter).ok_or(WORDS_FOR_UNSET_MARK)?;
        Ok(self.jump_to_place(place))
    }

    pub(crate) fn go_through_jump_list(
        &mut self,
        go: fn(&mut JumpList, Place, StepCount) -> Option<Place>,
        steps: StepCount,
    ) -> WindowRequests {
        let Some(open_book) = &mut self.open_book else {
            return WindowRequests::default();
        };
        match go(&mut open_book.jump_list, open_book.place, steps) {
            Some(place) => self.go_to_place(place),
            None => WindowRequests::default(),
        }
    }

    pub(crate) fn go_to_place(&mut self, place: Place) -> WindowRequests {
        let Some(open_book) = &mut self.open_book else {
            return WindowRequests::default();
        };
        let is_place_in_book = place.chapter.0 < open_book.book.chapter_count();
        if is_place_in_book {
            open_book.place = place;
        }
        self.show_page_holding(place)
    }

    pub(crate) fn shown_page_start(&self) -> Option<Place> {
        let open_book = self.open_book.as_ref()?;
        Some(
            open_book
                .shown
                .as_ref()
                .map_or(open_book.place, BookPage::start),
        )
    }

    fn laid_out_book(&self) -> Option<&LaidOutBook> {
        self.window_size?;
        Some(&self.open_book.as_ref()?.laid_out_book)
    }

    fn show_page_holding(&mut self, place: Place) -> WindowRequests {
        self.show_page(place, AskedPage::ToRestOn)
    }

    pub(crate) fn show_page_at_place(&mut self) -> WindowRequests {
        let Some(open_book) = &self.open_book else {
            return WindowRequests::default();
        };
        let place = open_book.place;
        self.show_page(place, AskedPage::AtPlace)
    }

    fn show_page(&mut self, place: Place, asked: AskedPage) -> WindowRequests {
        if self.window_size.is_none() {
            return WindowRequests::default();
        }
        let Some(open_book) = &self.open_book else {
            return WindowRequests::default();
        };
        match open_book.page_holding(place) {
            Ok(page) => self.show(page, asked),
            Err(reason) => self.leave_empty_book(reason),
        }
        WindowRequests::default()
    }

    pub(crate) fn stay_on_place(&mut self) -> WindowRequests {
        if let Some(visual_mode) = &mut self.visual_mode {
            visual_mode.stay_in_shown_chapter();
        }
        WindowRequests::default()
    }

    pub(crate) fn show(&mut self, page: BookPage, asked: AskedPage) {
        let Some(open_book) = &mut self.open_book else {
            return;
        };
        self.link_labels = None;
        let is_place_on_page =
            asked == AskedPage::AtPlace && open_book.place.chapter == page.chapter;
        let is_first_page = open_book.shown.is_none();
        open_book.show(page);
        if !is_place_on_page {
            open_book.rest_on_shown_page();
        }
        if let Some(visual_mode) = &mut self.visual_mode {
            open_book.rest_cursor_of(visual_mode);
            open_book.scroll_wide_table_to_cursor_of(visual_mode);
        }
        if is_first_page {
            self.is_last_book_awaiting_page = false;
            self.write_saved_state();
        }
    }
}

#[cfg(test)]
mod tests;
