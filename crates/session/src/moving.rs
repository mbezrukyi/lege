use content::{ChapterIndex, CharacterCount, Place};
use laid_out_book::{ChapterCount, Direction, LaidOutBook, PageCount, PageOfTheBook};
use layout::Pixels;

use crate::chapter_lengths::Percent;
use crate::jump_list::{JumpList, StepCount};
use crate::laying_out::TEXT_SIZE_STEP;
use crate::mark::MarkLetter;
use crate::{KeyHeldWithTheWheel, NotchCount, RequestsToTheWindow, Session, WheelDirection};

const WORDS_FOR_A_MARK_THAT_IS_NOT_SET: &str = "mark not set";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum AskedPage {
    OfThePlace,
    ToRestOn,
}

impl Session {
    pub(crate) fn turn_the_wheel(
        &mut self,
        direction: WheelDirection,
        NotchCount(notches): NotchCount,
        held_key: KeyHeldWithTheWheel,
    ) -> RequestsToTheWindow {
        let is_the_page_under_something =
            self.is_the_page_under_a_box() || self.link_labels.is_some();
        if is_the_page_under_something {
            return RequestsToTheWindow::default();
        }
        let change_of_the_text_size = TEXT_SIZE_STEP.0 * notches as f32;
        match (held_key, direction) {
            (KeyHeldWithTheWheel::None, direction_of_the_wheel) => {
                let direction = match direction_of_the_wheel {
                    WheelDirection::TowardsTheUser => Direction::Forward,
                    WheelDirection::AwayFromTheUser => Direction::Back,
                };
                if self.visual_mode.is_some() {
                    self.turn_and_put_the_cursor_on_the_new_page(direction, PageCount(notches))
                } else {
                    self.turn(direction, PageCount(notches))
                }
            }
            (KeyHeldWithTheWheel::Control, WheelDirection::AwayFromTheUser) => {
                self.change_text_size(Pixels(self.text_size.0 + change_of_the_text_size))
            }
            (KeyHeldWithTheWheel::Control, WheelDirection::TowardsTheUser) => {
                self.change_text_size(Pixels(self.text_size.0 - change_of_the_text_size))
            }
        }
    }

    pub(crate) fn turn(&mut self, direction: Direction, pages: PageCount) -> RequestsToTheWindow {
        let start_of_the_shown_page = self
            .open_book
            .as_ref()
            .and_then(|open_book| open_book.shown.as_ref())
            .map(PageOfTheBook::start);
        match start_of_the_shown_page {
            Some(from) => self.turn_from(from, pages, direction),
            None => RequestsToTheWindow::default(),
        }
    }

    pub(crate) fn turn_from(
        &mut self,
        from: Place,
        pages: PageCount,
        direction: Direction,
    ) -> RequestsToTheWindow {
        let Some(laid_out_book) = self.laid_out_book() else {
            return RequestsToTheWindow::default();
        };
        let place = laid_out_book.place_pages_away(from, pages, direction);
        if place == from {
            return self.stay_on_the_place();
        }
        self.show_the_page_holding(place)
    }

    fn leave_the_place_by_a_jump(&mut self) {
        if let Some(open_book) = &mut self.open_book {
            open_book.jump_list.leave(open_book.place);
        }
    }

    pub(crate) fn jump_to_place(&mut self, place: Place) -> RequestsToTheWindow {
        self.leave_the_place_by_a_jump();
        if let Some(visual_mode) = &mut self.visual_mode {
            visual_mode.jump_to(place);
        }
        self.go_to_place(place)
    }

    pub(crate) fn jump_to_the_start_of(&mut self, chapter: ChapterIndex) -> RequestsToTheWindow {
        self.jump_to_place(Place {
            chapter,
            characters_from_chapter_start: CharacterCount(0),
        })
    }

    pub(crate) fn jump_to_the_end_of_the_book(&mut self) -> RequestsToTheWindow {
        let Some(open_book) = &self.open_book else {
            return RequestsToTheWindow::default();
        };
        let after_the_last_chapter = ChapterIndex(open_book.book.chapter_count());
        self.jump_to_the_start_of(after_the_last_chapter)
    }

    pub(crate) fn jump_to_another_chapter(
        &mut self,
        direction: Direction,
        chapters: ChapterCount,
    ) -> RequestsToTheWindow {
        let (Some(from), Some(laid_out_book)) =
            (self.start_of_the_shown_page(), self.laid_out_book())
        else {
            return RequestsToTheWindow::default();
        };
        let place = laid_out_book.place_chapters_away(from, chapters, direction);
        if place.chapter == from.chapter {
            return self.stay_on_the_place();
        }
        self.jump_to_place(place)
    }

    pub(crate) fn jump_to_percent(&mut self, percent: Percent) -> RequestsToTheWindow {
        let Some(open_book) = &self.open_book else {
            return RequestsToTheWindow::default();
        };
        let place = open_book.chapter_lengths().place_at(percent);
        self.jump_to_place(place)
    }

    pub(crate) fn return_to_place_before_last_jump(&mut self) -> RequestsToTheWindow {
        let place_before_the_last_jump = self
            .open_book
            .as_ref()
            .and_then(|open_book| open_book.jump_list.place_before_the_last_jump());
        match place_before_the_last_jump {
            Some(place) => self.jump_to_place(place),
            None => RequestsToTheWindow::default(),
        }
    }

    pub(crate) fn jump_to_mark(
        &mut self,
        letter: MarkLetter,
    ) -> Result<RequestsToTheWindow, &'static str> {
        let Some(open_book) = &self.open_book else {
            return Ok(RequestsToTheWindow::default());
        };
        let place = *open_book
            .marks
            .get(&letter)
            .ok_or(WORDS_FOR_A_MARK_THAT_IS_NOT_SET)?;
        Ok(self.jump_to_place(place))
    }

    pub(crate) fn go_through_the_jump_list(
        &mut self,
        go: fn(&mut JumpList, Place, StepCount) -> Option<Place>,
        steps: StepCount,
    ) -> RequestsToTheWindow {
        let Some(open_book) = &mut self.open_book else {
            return RequestsToTheWindow::default();
        };
        match go(&mut open_book.jump_list, open_book.place, steps) {
            Some(place) => self.go_to_place(place),
            None => RequestsToTheWindow::default(),
        }
    }

    pub(crate) fn go_to_place(&mut self, place: Place) -> RequestsToTheWindow {
        let Some(open_book) = &mut self.open_book else {
            return RequestsToTheWindow::default();
        };
        let is_the_place_in_the_book = place.chapter.0 < open_book.book.chapter_count();
        if is_the_place_in_the_book {
            open_book.place = place;
        }
        self.show_the_page_holding(place)
    }

    pub(crate) fn start_of_the_shown_page(&self) -> Option<Place> {
        let open_book = self.open_book.as_ref()?;
        Some(
            open_book
                .shown
                .as_ref()
                .map_or(open_book.place, PageOfTheBook::start),
        )
    }

    fn laid_out_book(&self) -> Option<&LaidOutBook> {
        self.window_size?;
        Some(&self.open_book.as_ref()?.laid_out_book)
    }

    fn show_the_page_holding(&mut self, place: Place) -> RequestsToTheWindow {
        self.show_the_page(place, AskedPage::ToRestOn)
    }

    pub(crate) fn show_the_page_of_the_place(&mut self) -> RequestsToTheWindow {
        let Some(open_book) = &self.open_book else {
            return RequestsToTheWindow::default();
        };
        let place = open_book.place;
        self.show_the_page(place, AskedPage::OfThePlace)
    }

    fn show_the_page(&mut self, place: Place, asked: AskedPage) -> RequestsToTheWindow {
        if self.window_size.is_none() {
            return RequestsToTheWindow::default();
        }
        let Some(open_book) = &self.open_book else {
            return RequestsToTheWindow::default();
        };
        match open_book.page_holding(place) {
            Ok(page) => self.show(page, asked),
            Err(reason) => self.leave_empty_book(reason),
        }
        RequestsToTheWindow::default()
    }

    pub(crate) fn stay_on_the_place(&mut self) -> RequestsToTheWindow {
        if let Some(visual_mode) = &mut self.visual_mode {
            visual_mode.stay_in_the_shown_chapter();
        }
        RequestsToTheWindow::default()
    }

    pub(crate) fn show(&mut self, page: PageOfTheBook, asked: AskedPage) {
        let Some(open_book) = &mut self.open_book else {
            return;
        };
        self.link_labels = None;
        let is_the_place_on_the_page =
            asked == AskedPage::OfThePlace && open_book.place.chapter == page.chapter;
        let is_first_page = open_book.shown.is_none();
        open_book.shown = Some(page);
        if !is_the_place_on_the_page {
            open_book.rest_on_the_shown_page();
        }
        if let Some(visual_mode) = &mut self.visual_mode {
            open_book.rest_the_cursor_of(visual_mode);
        }
        if is_first_page {
            self.is_last_book_awaiting_page = false;
            self.write_saved_state();
        }
    }
}

#[cfg(test)]
mod tests;
