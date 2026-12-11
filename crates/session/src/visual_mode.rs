use std::ops::Range;

use content::{ChapterIndex, CharacterCount, Place};
use layout::{word_at, word_nearest_to};

use crate::job::{DragNumber, Job, Landing, WordUnderThePointer, Work};
use crate::search::Match;
use crate::shown_text::{CursorOnAPage, CursorToLandOn, Motion, Moved, ShownText};
use crate::typed_command::{Sign, TypedCommand};
use crate::{Direction, Key, PointInTheWindow, Response, Session, ShownChapter};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum SelectionKind {
    ByCharacter,
    ByLine,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Selection {
    kind: SelectionKind,
    other_end: Place,
    line_of_the_other_end: Range<CharacterCount>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct VisualMode {
    cursor: Place,
    line_of_the_cursor: Range<CharacterCount>,
    selection: Option<Selection>,
    cursor_to_land_on: Option<CursorToLandOn>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PressCount(pub usize);

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct PressOfTheMouse {
    at: PointInTheWindow,
    count: PressCount,
    has_dragged: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ActionOfVisualMode {
    Move(Motion),
    Select(SelectionKind),
    GoToTheOtherEnd,
    CopyAndLeave,
    OpenSearchBox,
    NextMatch,
    PreviousMatch,
}

const PRESSES_OF_A_CLICK: PressCount = PressCount(1);
const PRESSES_OF_A_DOUBLE_CLICK: PressCount = PressCount(2);

static BINDINGS_OF_VISUAL_MODE: [(char, ActionOfVisualMode); 18] = [
    ('h', ActionOfVisualMode::Move(Motion::PreviousCharacter)),
    ('l', ActionOfVisualMode::Move(Motion::NextCharacter)),
    ('w', ActionOfVisualMode::Move(Motion::NextWord)),
    ('b', ActionOfVisualMode::Move(Motion::PreviousWord)),
    ('e', ActionOfVisualMode::Move(Motion::EndOfWord)),
    ('j', ActionOfVisualMode::Move(Motion::NextLine)),
    ('k', ActionOfVisualMode::Move(Motion::PreviousLine)),
    ('0', ActionOfVisualMode::Move(Motion::StartOfLine)),
    ('$', ActionOfVisualMode::Move(Motion::EndOfLine)),
    ('{', ActionOfVisualMode::Move(Motion::PreviousParagraph)),
    ('}', ActionOfVisualMode::Move(Motion::NextParagraph)),
    ('/', ActionOfVisualMode::OpenSearchBox),
    ('n', ActionOfVisualMode::NextMatch),
    ('N', ActionOfVisualMode::PreviousMatch),
    ('v', ActionOfVisualMode::Select(SelectionKind::ByCharacter)),
    ('V', ActionOfVisualMode::Select(SelectionKind::ByLine)),
    ('o', ActionOfVisualMode::GoToTheOtherEnd),
    ('y', ActionOfVisualMode::CopyAndLeave),
];

fn bound_in_visual_mode(key: Key) -> Option<ActionOfVisualMode> {
    let Key::Character(character) = key else {
        return None;
    };
    BINDINGS_OF_VISUAL_MODE
        .iter()
        .find(|(character_of_binding, _)| *character_of_binding == character)
        .map(|(_, action)| *action)
}

fn one_character_at(place: Place) -> Range<CharacterCount> {
    place.characters_from_chapter_start..CharacterCount(place.characters_from_chapter_start.0 + 1)
}

impl VisualMode {
    fn with_the_cursor_at(cursor: Place) -> VisualMode {
        VisualMode {
            cursor,
            line_of_the_cursor: one_character_at(cursor),
            selection: None,
            cursor_to_land_on: None,
        }
    }

    pub(crate) fn cursor(&self) -> Place {
        self.cursor
    }

    pub(crate) fn jump_to(&mut self, place: Place) {
        self.cursor = place;
        self.cursor_to_land_on = None;
    }

    pub(crate) fn stay_in_the_shown_chapter(&mut self) {
        self.cursor_to_land_on = None;
    }

    pub(crate) fn shown_cursor(&self, chapter: ChapterIndex) -> Option<Range<CharacterCount>> {
        let is_shown = self.cursor.chapter == chapter
            && self.cursor_to_land_on.is_none()
            && self
                .line_of_the_cursor
                .contains(&self.cursor.characters_from_chapter_start);
        is_shown.then(|| one_character_at(self.cursor))
    }

    pub(crate) fn selected_in(&self, chapter: ChapterIndex) -> Option<Range<CharacterCount>> {
        let ends = self.ends_of_the_selection()?;
        if ends.start.chapter > chapter || ends.end.chapter < chapter {
            return None;
        }
        let start = if ends.start.chapter < chapter {
            CharacterCount(0)
        } else {
            ends.start.characters_from_chapter_start
        };
        let end = if ends.end.chapter > chapter {
            CharacterCount(usize::MAX)
        } else {
            ends.end.characters_from_chapter_start
        };
        Some(start..end)
    }

    fn ends_of_the_selection(&self) -> Option<Range<Place>> {
        let selection = self.selection.as_ref()?;
        let (first, line_of_the_first, last, line_of_the_last) =
            if selection.other_end <= self.cursor {
                (
                    selection.other_end,
                    &selection.line_of_the_other_end,
                    self.cursor,
                    &self.line_of_the_cursor,
                )
            } else {
                (
                    self.cursor,
                    &self.line_of_the_cursor,
                    selection.other_end,
                    &selection.line_of_the_other_end,
                )
            };
        Some(match selection.kind {
            SelectionKind::ByCharacter => {
                first..Place {
                    chapter: last.chapter,
                    characters_from_chapter_start: one_character_at(last).end,
                }
            }
            SelectionKind::ByLine => {
                Place {
                    chapter: first.chapter,
                    characters_from_chapter_start: line_of_the_first.start,
                }..Place {
                    chapter: last.chapter,
                    characters_from_chapter_start: line_of_the_last.end,
                }
            }
        })
    }

    fn put_the_cursor(
        &mut self,
        shown: &mut ShownChapter,
        text: &ShownText,
        cursor: CursorOnAPage,
    ) {
        self.cursor = Place {
            chapter: shown.index,
            characters_from_chapter_start: cursor.character,
        };
        self.line_of_the_cursor = text
            .line_holding(cursor.character)
            .unwrap_or_else(|| one_character_at(self.cursor));
        shown.page = cursor.page;
    }

    pub(crate) fn rest_in(&mut self, shown: &mut ShownChapter) {
        let text = ShownText::of(&shown.pages);
        let cursor = match self.cursor_to_land_on.take() {
            Some(cursor_to_land_on) => text.landing(cursor_to_land_on),
            None if self.cursor.chapter == shown.index => {
                text.at_or_after(self.cursor.characters_from_chapter_start)
            }
            None => text.first_on_page(shown.page),
        };
        match cursor {
            Some(cursor) => self.put_the_cursor(shown, &text, cursor),
            None => {
                self.cursor = Place {
                    chapter: shown.index,
                    characters_from_chapter_start: CharacterCount(0),
                };
                self.line_of_the_cursor = CharacterCount(0)..CharacterCount(0);
            }
        }
        if let Some(selection) = &mut self.selection
            && selection.other_end.chapter == shown.index
            && let Some(line) = text.line_holding(selection.other_end.characters_from_chapter_start)
        {
            selection.line_of_the_other_end = line;
        }
    }

    fn select(&mut self, kind: SelectionKind) {
        match &mut self.selection {
            Some(selection) if selection.kind == kind => self.selection = None,
            Some(selection) => selection.kind = kind,
            None => {
                self.selection = Some(Selection {
                    kind,
                    other_end: self.cursor,
                    line_of_the_other_end: self.line_of_the_cursor.clone(),
                });
            }
        }
    }
}

enum AfterAMotion {
    Stay,
    LayOut(ChapterIndex, Landing),
}

impl Session {
    pub(crate) fn enter_visual_mode(&mut self) {
        if self.is_layout_running {
            return;
        }
        let Some(open_book) = &mut self.open_book else {
            return;
        };
        let current_match = open_book.marked_matches().1.map(Match::place);
        let Some(shown) = &mut open_book.shown else {
            return;
        };
        let text = ShownText::of(&shown.pages);
        let first_place_of_the_cursor = current_match
            .and_then(|place| text.at_or_after(place.characters_from_chapter_start))
            .or_else(|| text.first_on_page(shown.page));
        let Some(cursor) = first_place_of_the_cursor else {
            return;
        };
        let mut visual_mode = VisualMode::with_the_cursor_at(Place {
            chapter: shown.index,
            characters_from_chapter_start: cursor.character,
        });
        visual_mode.rest_in(shown);
        self.visual_mode = Some(visual_mode);
        self.link_labels = None;
    }

    pub(crate) fn press_in_visual_mode(&mut self, key: Key) -> Response {
        if key == Key::Escape {
            self.visual_mode = None;
            self.drop_the_pending_key_and_the_count();
            return Response::default();
        }
        if self.takes_as_a_digit_of_the_count(key) {
            return Response::default();
        }
        let repeats = self.digits_of_the_count.parse().unwrap_or(1);
        self.drop_the_pending_key_and_the_count();
        let Some(action) = bound_in_visual_mode(key) else {
            return Response::default();
        };
        match action {
            ActionOfVisualMode::Move(motion) => self.move_the_cursor(motion, repeats),
            ActionOfVisualMode::Select(kind) => {
                if let Some(visual_mode) = &mut self.visual_mode {
                    visual_mode.select(kind);
                }
                Response::default()
            }
            ActionOfVisualMode::GoToTheOtherEnd => self.go_to_the_other_end_of_the_selection(),
            ActionOfVisualMode::CopyAndLeave => self.copy_the_selection_and_leave(),
            ActionOfVisualMode::OpenSearchBox => {
                self.typed_command = Some(TypedCommand::new(Sign::Search));
                Response::default()
            }
            ActionOfVisualMode::NextMatch => self.move_to_a_match(Direction::Forward, repeats),
            ActionOfVisualMode::PreviousMatch => self.move_to_a_match(Direction::Back, repeats),
        }
    }

    fn move_the_cursor(&mut self, motion: Motion, repeats: usize) -> Response {
        if self.is_layout_running {
            return Response::default();
        }
        let (Some(visual_mode), Some(open_book)) = (&mut self.visual_mode, &mut self.open_book)
        else {
            return Response::default();
        };
        let chapter_count = open_book.book.chapter_count();
        let Some(shown) = &mut open_book.shown else {
            return Response::default();
        };
        let text = ShownText::of(&shown.pages);
        let from = visual_mode.cursor.characters_from_chapter_start;
        let after_the_motion = match text.moved(from, motion, repeats) {
            Moved::To(cursor) => {
                let page_before = shown.page;
                visual_mode.put_the_cursor(shown, &text, cursor);
                if shown.page != page_before {
                    open_book.rest_on_the_shown_page();
                }
                AfterAMotion::Stay
            }
            Moved::PastTheEndOfTheChapter if shown.index.0 + 1 < chapter_count => {
                visual_mode.cursor_to_land_on = Some(CursorToLandOn::FirstCharacter);
                AfterAMotion::LayOut(ChapterIndex(shown.index.0 + 1), Landing::FIRST_PAGE)
            }
            Moved::BeforeTheStartOfTheChapter if shown.index.0 > 0 => {
                visual_mode.cursor_to_land_on =
                    Some(motion.cursor_to_land_on_in_the_previous_chapter());
                AfterAMotion::LayOut(ChapterIndex(shown.index.0 - 1), Landing::LAST_PAGE)
            }
            Moved::PastTheEndOfTheChapter | Moved::BeforeTheStartOfTheChapter => AfterAMotion::Stay,
        };
        match after_the_motion {
            AfterAMotion::Stay => Response::default(),
            AfterAMotion::LayOut(chapter, landing) => self.start_layout(chapter, landing),
        }
    }

    fn go_to_the_other_end_of_the_selection(&mut self) -> Response {
        let Some(visual_mode) = &mut self.visual_mode else {
            return Response::default();
        };
        let Some(selection) = &mut visual_mode.selection else {
            return Response::default();
        };
        std::mem::swap(&mut selection.other_end, &mut visual_mode.cursor);
        std::mem::swap(
            &mut selection.line_of_the_other_end,
            &mut visual_mode.line_of_the_cursor,
        );
        visual_mode.cursor_to_land_on = None;
        let cursor = visual_mode.cursor;
        self.go_to(
            cursor.chapter,
            Landing::PageHolding(cursor.characters_from_chapter_start),
        )
    }

    fn copy_the_selection_and_leave(&mut self) -> Response {
        let selected = self
            .visual_mode
            .take()
            .and_then(|visual_mode| visual_mode.ends_of_the_selection());
        let (Some(selected), Some(settings), Some(open_book)) =
            (selected, self.page_settings(), &self.open_book)
        else {
            return Response::default();
        };
        Response {
            jobs: vec![Job {
                book: open_book.book.clone(),
                settings,
                work: Work::CopyText { selected },
            }],
            ..Response::default()
        }
    }

    fn is_the_page_under_a_box(&self) -> bool {
        self.typed_command.is_some() || self.kind_of_the_open_box().is_some()
    }

    pub(crate) fn press_the_mouse(
        &mut self,
        point: PointInTheWindow,
        count: PressCount,
    ) -> Response {
        self.press_of_the_mouse = None;
        if self.is_the_page_under_a_box() {
            return Response::default();
        }
        self.press_of_the_mouse = Some(PressOfTheMouse {
            at: point,
            count,
            has_dragged: false,
        });
        if count == PRESSES_OF_A_DOUBLE_CLICK {
            self.select_the_word_at(point);
        }
        Response::default()
    }

    pub(crate) fn move_the_pressed_mouse(&mut self, point: PointInTheWindow) -> Response {
        let Some(press) = &mut self.press_of_the_mouse else {
            return Response::default();
        };
        let is_a_drag =
            press.count == PRESSES_OF_A_CLICK && (press.has_dragged || press.at != point);
        if !is_a_drag {
            return Response::default();
        }
        press.has_dragged = true;
        let pressed_at = press.at;
        self.select_from_the_press_to(pressed_at, point)
    }

    pub(crate) fn release_the_mouse(&mut self, point: PointInTheWindow) -> Response {
        match self.press_of_the_mouse.take() {
            Some(press) if press.count == PRESSES_OF_A_CLICK && !press.has_dragged => {
                self.click(point)
            }
            _ => Response::default(),
        }
    }

    pub(crate) fn click_in_visual_mode(&mut self, point: PointInTheWindow) {
        let Some(visual_mode) = &self.visual_mode else {
            return;
        };
        let shown = self
            .open_book
            .as_ref()
            .and_then(|open_book| open_book.shown.as_ref());
        let selected = shown.and_then(|shown| visual_mode.selected_in(shown.index));
        let clicked_characters = shown
            .and_then(|shown| shown.pages.get(shown.page))
            .and_then(|page| word_at(page, point.left, point.top))
            .and_then(|word| word.characters_of_the_chapter.clone());
        let is_the_click_inside = match (&selected, &clicked_characters) {
            (Some(selected), Some(clicked)) => {
                clicked.start < selected.end && selected.start < clicked.end
            }
            _ => false,
        };
        if visual_mode.selection.is_some() && !is_the_click_inside {
            self.visual_mode = None;
        }
    }

    fn leave_what_the_mouse_interrupts(&mut self) {
        self.error = None;
        self.message = None;
        self.link_labels = None;
        self.drop_the_pending_key_and_the_count();
    }

    fn select_the_word_at(&mut self, point: PointInTheWindow) {
        if self.is_layout_running {
            return;
        }
        let Some(shown) = self
            .open_book
            .as_mut()
            .and_then(|open_book| open_book.shown.as_mut())
        else {
            return;
        };
        let word = shown
            .pages
            .get(shown.page)
            .and_then(|page| word_at(page, point.left, point.top))
            .and_then(|word| word.characters_of_the_chapter.clone())
            .and_then(|of_word| ShownText::of(&shown.pages).word_around(of_word.start));
        let Some(word) = word else {
            return;
        };
        let last_character = CharacterCount(word.end.0.saturating_sub(1));
        let chapter = shown.index;
        self.select_by_character(chapter, word.start, last_character);
    }

    fn select_by_character(
        &mut self,
        chapter: ChapterIndex,
        other_end: CharacterCount,
        cursor: CharacterCount,
    ) {
        let Some(shown) = self
            .open_book
            .as_mut()
            .and_then(|open_book| open_book.shown.as_mut())
            .filter(|shown| shown.index == chapter)
        else {
            return;
        };
        let mut visual_mode = VisualMode::with_the_cursor_at(Place {
            chapter,
            characters_from_chapter_start: cursor,
        });
        let other_end = Place {
            chapter,
            characters_from_chapter_start: other_end,
        };
        visual_mode.selection = Some(Selection {
            kind: SelectionKind::ByCharacter,
            other_end,
            line_of_the_other_end: one_character_at(other_end),
        });
        visual_mode.rest_in(shown);
        self.visual_mode = Some(visual_mode);
        self.leave_what_the_mouse_interrupts();
    }

    fn select_from_the_press_to(
        &mut self,
        pressed_at: PointInTheWindow,
        dragged_to: PointInTheWindow,
    ) -> Response {
        if self.is_layout_running {
            return Response::default();
        }
        let (Some(settings), Some(open_book)) = (self.page_settings(), &self.open_book) else {
            return Response::default();
        };
        let Some(shown) = &open_book.shown else {
            return Response::default();
        };
        let word_nearest_to_the_point = |point: PointInTheWindow| {
            let page = shown.pages.get(shown.page)?;
            Some(WordUnderThePointer {
                word: word_nearest_to(page, point.left, point.top)?.clone(),
                left: point.left,
            })
        };
        let (Some(word_of_the_press), Some(word_dragged_to)) = (
            word_nearest_to_the_point(pressed_at),
            word_nearest_to_the_point(dragged_to),
        ) else {
            return Response::default();
        };
        self.latest_drag = self.latest_drag.next();
        Response {
            jobs: vec![Job {
                book: open_book.book.clone(),
                settings,
                work: Work::FindTheEndsOfADrag {
                    number: self.latest_drag,
                    chapter: shown.index,
                    word_of_the_press,
                    word_dragged_to,
                },
            }],
            ..Response::default()
        }
    }

    pub(crate) fn take_the_ends_of_a_drag(
        &mut self,
        number: DragNumber,
        chapter: ChapterIndex,
        ends: Option<(CharacterCount, CharacterCount)>,
    ) -> Response {
        let is_newer_than_the_shown_drag = self
            .latest_drag_shown
            .is_none_or(|latest_drag_shown| latest_drag_shown < number);
        let Some((character_of_the_press, character_dragged_to)) = ends else {
            return Response::default();
        };
        if !is_newer_than_the_shown_drag || self.is_layout_running {
            return Response::default();
        }
        self.latest_drag_shown = Some(number);
        self.select_by_character(chapter, character_of_the_press, character_dragged_to);
        Response::default()
    }
}
