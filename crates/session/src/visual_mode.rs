use std::ops::Range;

use content::{ChapterIndex, CharacterCount, Place};
use laid_out_book::search::Match;
use laid_out_book::{BookPage, Direction, LaidOutBook, PageCount, WordPoint};
use layout::pages::{self, Page, Word};

use crate::command::{self, Command};
use crate::command_box::Sign;
use crate::jump_list::StepCount;
use crate::keys_box::{BindingKeys, Group, ListedAs, ListedBinding, name_of};
use crate::pending_keys::{self, Pressed};
use crate::percent::Percent;
use crate::search;
use crate::shown_text::{CursorToLandOn, Motion, Moved, PageCursor, ShownText};
use crate::{Key, Session, WindowPoint, WindowRequests};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum SelectionKind {
    ByCharacter,
    ByLine,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Selection {
    kind: SelectionKind,
    other_end: Place,
    other_end_line: Range<CharacterCount>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct VisualMode {
    cursor: Place,
    cursor_line: Range<CharacterCount>,
    selection: Option<Selection>,
    cursor_to_land_on: Option<CursorToLandOn>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Action {
    Move(Motion),
    MoveByHalfPage(Direction),
    Run(Command),
    GoToPercentFromCount,
    Select(SelectionKind),
    GoToOtherEnd,
    CopyAndLeave,
    OpenSearchBox,
    NextMatch,
    PreviousMatch,
    Leave,
    OpenKeysBox,
}

const fn listed(group: Group, effect: &'static str) -> Option<ListedAs> {
    Some(ListedAs { group, effect })
}

const fn in_cursor_group(listed_as: ListedAs) -> Option<ListedAs> {
    listed(Group::Cursor, listed_as.effect)
}

const BY_CHARACTER: Option<ListedAs> = listed(Group::Cursor, "character");
const BY_WORD: Option<ListedAs> = listed(Group::Cursor, "word");
const BY_LINE: Option<ListedAs> = listed(Group::Cursor, "line");
const TO_LINE_ENDS: Option<ListedAs> = listed(Group::Cursor, "ends of the line");
const BY_PARAGRAPH: Option<ListedAs> = listed(Group::Cursor, "paragraph");
const BY_HALF_PAGE: Option<ListedAs> = listed(Group::Cursor, "half a page down, up");
const TO_BOOK_START_AND_END: Option<ListedAs> = in_cursor_group(command::BOOK_START_AND_END);
const TO_NEXT_AND_PREVIOUS_CHAPTER: Option<ListedAs> =
    in_cursor_group(command::NEXT_AND_PREVIOUS_CHAPTER);
const TO_BOOK_PERCENT: Option<ListedAs> = in_cursor_group(command::BOOK_PERCENT);
const SEARCH: Option<ListedAs> = listed(Group::Cursor, "search");
const SELECT_BY_CHARACTER: Option<ListedAs> = listed(Group::Selection, "select by character");
const SELECT_BY_LINE: Option<ListedAs> = listed(Group::Selection, "select by line");
const OTHER_END: Option<ListedAs> = listed(Group::Selection, "other end");
const COPY_AND_LEAVE: Option<ListedAs> = listed(Group::Selection, "copy and leave");
const LEAVE: Option<ListedAs> = listed(Group::Selection, "leave");
const NOT_LISTED: Option<ListedAs> = None;

struct Binding {
    keys: &'static [Key],
    action: Action,
    listed_as: Option<ListedAs>,
}

const fn binding(keys: &'static [Key], action: Action, listed_as: Option<ListedAs>) -> Binding {
    Binding {
        keys,
        action,
        listed_as,
    }
}

static BINDINGS: [Binding; 32] = [
    binding(
        &[Key::Character('h')],
        Action::Move(Motion::PreviousCharacter),
        BY_CHARACTER,
    ),
    binding(
        &[Key::Character('l')],
        Action::Move(Motion::NextCharacter),
        BY_CHARACTER,
    ),
    binding(
        &[Key::Character('w')],
        Action::Move(Motion::NextWord),
        BY_WORD,
    ),
    binding(
        &[Key::Character('b')],
        Action::Move(Motion::PreviousWord),
        BY_WORD,
    ),
    binding(
        &[Key::Character('e')],
        Action::Move(Motion::WordEnd),
        BY_WORD,
    ),
    binding(
        &[Key::Character('j')],
        Action::Move(Motion::NextLine),
        BY_LINE,
    ),
    binding(
        &[Key::Character('k')],
        Action::Move(Motion::PreviousLine),
        BY_LINE,
    ),
    binding(
        &[Key::Character('0')],
        Action::Move(Motion::LineStart),
        TO_LINE_ENDS,
    ),
    binding(
        &[Key::Character('$')],
        Action::Move(Motion::LineEnd),
        TO_LINE_ENDS,
    ),
    binding(
        &[Key::Character('{')],
        Action::Move(Motion::PreviousParagraph),
        BY_PARAGRAPH,
    ),
    binding(
        &[Key::Character('}')],
        Action::Move(Motion::NextParagraph),
        BY_PARAGRAPH,
    ),
    binding(
        &[Key::Control('d')],
        Action::MoveByHalfPage(Direction::Forward),
        BY_HALF_PAGE,
    ),
    binding(
        &[Key::Control('u')],
        Action::MoveByHalfPage(Direction::Back),
        BY_HALF_PAGE,
    ),
    binding(
        &[Key::Character('g'), Key::Character('g')],
        Action::Run(Command::Start),
        TO_BOOK_START_AND_END,
    ),
    binding(
        &[Key::Character('G')],
        Action::Run(Command::End),
        TO_BOOK_START_AND_END,
    ),
    binding(
        &[Key::Character(']'), Key::Character(']')],
        Action::Run(Command::NextChapter),
        TO_NEXT_AND_PREVIOUS_CHAPTER,
    ),
    binding(
        &[Key::Character('['), Key::Character('[')],
        Action::Run(Command::PreviousChapter),
        TO_NEXT_AND_PREVIOUS_CHAPTER,
    ),
    binding(
        &[Key::Character('%')],
        Action::GoToPercentFromCount,
        TO_BOOK_PERCENT,
    ),
    binding(&[Key::Character('/')], Action::OpenSearchBox, SEARCH),
    binding(&[Key::Character('n')], Action::NextMatch, SEARCH),
    binding(&[Key::Character('N')], Action::PreviousMatch, SEARCH),
    binding(
        &[Key::Character('v')],
        Action::Select(SelectionKind::ByCharacter),
        SELECT_BY_CHARACTER,
    ),
    binding(
        &[Key::Character('V')],
        Action::Select(SelectionKind::ByLine),
        SELECT_BY_LINE,
    ),
    binding(&[Key::Character('o')], Action::GoToOtherEnd, OTHER_END),
    binding(&[Key::Character('y')], Action::CopyAndLeave, COPY_AND_LEAVE),
    binding(&[Key::Escape], Action::Leave, LEAVE),
    binding(
        &[Key::Control('g')],
        Action::Run(Command::ShowPosition),
        Some(command::POSITION),
    ),
    binding(
        &[Key::Character('+')],
        Action::Run(Command::Larger),
        Some(command::LARGER_AND_SMALLER_TEXT),
    ),
    binding(
        &[Key::Character('-')],
        Action::Run(Command::Smaller),
        Some(command::LARGER_AND_SMALLER_TEXT),
    ),
    binding(
        &[Key::Control('r')],
        Action::Run(Command::SwitchTheme),
        Some(command::SWITCH_THEME),
    ),
    binding(
        &[Key::Character('F')],
        Action::Run(Command::ToggleFullscreen),
        Some(command::FULLSCREEN),
    ),
    binding(&[Key::Character('?')], Action::OpenKeysBox, NOT_LISTED),
];

impl pending_keys::Binding for Binding {
    type Action = Action;

    fn key_count(&self) -> usize {
        self.keys.len()
    }

    fn starts_with(&self, keys: &[Key]) -> bool {
        self.keys.starts_with(keys)
    }

    fn action(&self, _: &[Key], _: Option<usize>) -> Option<Action> {
        Some(self.action.clone())
    }
}

pub(crate) fn listed_bindings() -> impl Iterator<Item = ListedBinding> {
    BINDINGS.iter().filter_map(|binding| {
        let mut square_text = String::new();
        if binding.action == Action::GoToPercentFromCount {
            square_text.push(command::COUNT_SIGN);
        }
        for key in binding.keys {
            square_text.push_str(&name_of(*key));
        }
        Some(ListedBinding {
            keys: BindingKeys {
                square_text,
                is_followed_by_mark_letter: false,
            },
            listed_as: binding.listed_as?,
        })
    })
}

fn character_under(
    point: WindowPoint,
    word: &Word,
    laid_out_book: &LaidOutBook,
) -> Option<CharacterCount> {
    laid_out_book.character_under(&WordPoint {
        word: word.clone(),
        left: point.left,
    })
}

fn one_character_at(place: Place) -> Range<CharacterCount> {
    place.distance_from_chapter_start..CharacterCount(place.distance_from_chapter_start.0 + 1)
}

impl VisualMode {
    fn with_cursor_at(cursor: Place) -> VisualMode {
        VisualMode {
            cursor,
            cursor_line: one_character_at(cursor),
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

    pub(crate) fn stay_in_shown_chapter(&mut self) {
        self.cursor_to_land_on = None;
    }

    pub(crate) fn shown_cursor(&self, chapter: ChapterIndex) -> Option<Range<CharacterCount>> {
        let is_shown = self.cursor.chapter == chapter
            && self.cursor_to_land_on.is_none()
            && self
                .cursor_line
                .contains(&self.cursor.distance_from_chapter_start);
        is_shown.then(|| one_character_at(self.cursor))
    }

    pub(crate) fn selected_in(&self, chapter: ChapterIndex) -> Option<Range<CharacterCount>> {
        let ends = self.selection_ends()?;
        if ends.start.chapter > chapter || ends.end.chapter < chapter {
            return None;
        }
        let start = if ends.start.chapter < chapter {
            CharacterCount(0)
        } else {
            ends.start.distance_from_chapter_start
        };
        let end = if ends.end.chapter > chapter {
            CharacterCount(usize::MAX)
        } else {
            ends.end.distance_from_chapter_start
        };
        Some(start..end)
    }

    fn selection_ends(&self) -> Option<Range<Place>> {
        let selection = self.selection.as_ref()?;
        let (first, first_line, last, last_line) = if selection.other_end <= self.cursor {
            (
                selection.other_end,
                &selection.other_end_line,
                self.cursor,
                &self.cursor_line,
            )
        } else {
            (
                self.cursor,
                &self.cursor_line,
                selection.other_end,
                &selection.other_end_line,
            )
        };
        Some(match selection.kind {
            SelectionKind::ByCharacter => {
                first..Place {
                    chapter: last.chapter,
                    distance_from_chapter_start: one_character_at(last).end,
                }
            }
            SelectionKind::ByLine => {
                Place {
                    chapter: first.chapter,
                    distance_from_chapter_start: first_line.start,
                }..Place {
                    chapter: last.chapter,
                    distance_from_chapter_start: last_line.end,
                }
            }
        })
    }

    fn put_cursor(&mut self, chapter: ChapterIndex, text: &ShownText, cursor: PageCursor) {
        self.cursor = Place {
            chapter,
            distance_from_chapter_start: cursor.character,
        };
        self.cursor_line = text
            .line_holding(cursor.character)
            .unwrap_or_else(|| one_character_at(self.cursor));
    }

    pub(crate) fn rest_on(
        &mut self,
        shown: &BookPage,
        chapter_pages: &[Page],
    ) -> Option<CharacterCount> {
        let text = ShownText::of(chapter_pages);
        let cursor = match self.cursor_to_land_on.take() {
            Some(cursor_to_land_on) => text.landing(cursor_to_land_on, shown.characters.start),
            None if self.cursor.chapter == shown.chapter => {
                text.at_or_after(self.cursor.distance_from_chapter_start)
            }
            None if self.cursor.chapter > shown.chapter => {
                text.landing(CursorToLandOn::LastCharacter, shown.characters.start)
            }
            None => text.first_on_page(shown.characters.start),
        };
        match cursor {
            Some(cursor) => self.put_cursor(shown.chapter, &text, cursor),
            None => {
                self.cursor = Place {
                    chapter: shown.chapter,
                    distance_from_chapter_start: CharacterCount(0),
                };
                self.cursor_line = CharacterCount(0)..CharacterCount(0);
            }
        }
        if let Some(selection) = &mut self.selection
            && selection.other_end.chapter == shown.chapter
            && let Some(line) = text.line_holding(selection.other_end.distance_from_chapter_start)
        {
            selection.other_end_line = line;
        }
        cursor.map(|cursor| cursor.page_start)
    }

    fn select(&mut self, kind: SelectionKind) {
        match &mut self.selection {
            Some(selection) if selection.kind == kind => self.selection = None,
            Some(selection) => selection.kind = kind,
            None => {
                self.selection = Some(Selection {
                    kind,
                    other_end: self.cursor,
                    other_end_line: self.cursor_line.clone(),
                });
            }
        }
    }
}

enum AfterMotion {
    Stay,
    Turn { from: Place, direction: Direction },
}

impl Session {
    pub(crate) fn enter_visual_mode(&mut self) {
        let Some(open_book) = &mut self.open_book else {
            return;
        };
        let current_match = open_book.highlighted_matches().current.map(Match::place);
        let (Some(shown), Some(pages)) = (&open_book.shown, open_book.shown_chapter_pages()) else {
            return;
        };
        let text = ShownText::of(&pages);
        let first_cursor = current_match
            .and_then(|place| text.at_or_after(place.distance_from_chapter_start))
            .or_else(|| text.first_on_page(shown.characters.start));
        let Some(cursor) = first_cursor else {
            return;
        };
        let mut visual_mode = VisualMode::with_cursor_at(Place {
            chapter: shown.chapter,
            distance_from_chapter_start: cursor.character,
        });
        open_book.rest_cursor_of(&mut visual_mode);
        self.visual_mode = Some(visual_mode);
        self.link_labels = None;
    }

    pub(crate) fn press_in_visual_mode(&mut self, key: Key) -> WindowRequests {
        let Pressed::Action {
            action,
            count,
            typed,
        } = self.pending_keys.press(key, &BINDINGS)
        else {
            return WindowRequests::default();
        };
        let repeats = count.unwrap_or(1);
        match action {
            Action::Move(motion) => self.move_cursor(motion, repeats),
            Action::MoveByHalfPage(direction) => {
                let motion = match direction {
                    Direction::Forward => Motion::NextLine,
                    Direction::Back => Motion::PreviousLine,
                };
                let lines = self.half_rows_on_page().saturating_mul(repeats);
                self.move_cursor(motion, lines)
            }
            Action::Run(command) => self.run_or_show_mistake(command, count, typed),
            Action::GoToPercentFromCount => match count.and_then(Percent::of) {
                Some(percent) => self.run_or_show_mistake(Command::Percent(percent), count, typed),
                None => WindowRequests::default(),
            },
            Action::Select(kind) => {
                if let Some(visual_mode) = &mut self.visual_mode {
                    visual_mode.select(kind);
                }
                WindowRequests::default()
            }
            Action::GoToOtherEnd => self.go_to_other_end(),
            Action::CopyAndLeave => self.copy_selection_and_leave(),
            Action::OpenSearchBox => {
                self.command_box.open(Sign::Search);
                WindowRequests::default()
            }
            Action::NextMatch => self.step_through_matches(search::Step {
                direction: Direction::Forward,
                count: StepCount(repeats),
            }),
            Action::PreviousMatch => self.step_through_matches(search::Step {
                direction: Direction::Back,
                count: StepCount(repeats),
            }),
            Action::Leave => {
                self.visual_mode = None;
                WindowRequests::default()
            }
            Action::OpenKeysBox => {
                self.open_keys_box();
                WindowRequests::default()
            }
        }
    }

    fn half_rows_on_page(&self) -> usize {
        self.page_setup()
            .map_or(1, |page_setup| {
                pages::rows_on_page(page_setup.text_size, &page_setup.dimensions) / 2
            })
            .max(1)
    }

    pub(crate) fn turn_and_put_cursor_on_new_page(
        &mut self,
        direction: Direction,
        pages: PageCount,
    ) -> WindowRequests {
        let has_shown_page = self
            .open_book
            .as_ref()
            .is_some_and(|open_book| open_book.shown.is_some());
        if !has_shown_page {
            return WindowRequests::default();
        }
        if let Some(visual_mode) = &mut self.visual_mode {
            visual_mode.cursor_to_land_on = Some(CursorToLandOn::FirstShownCharacter);
        }
        self.turn(direction, pages)
    }

    fn move_cursor(&mut self, motion: Motion, repeats: usize) -> WindowRequests {
        let (Some(visual_mode), Some(open_book)) = (&mut self.visual_mode, &mut self.open_book)
        else {
            return WindowRequests::default();
        };
        let (Some(shown), Some(pages)) = (&open_book.shown, open_book.shown_chapter_pages()) else {
            return WindowRequests::default();
        };
        let text = ShownText::of(&pages);
        let chapter = shown.chapter;
        let page_start = |page: Option<&Page>| Place {
            chapter,
            distance_from_chapter_start: page.map_or(CharacterCount(0), |page| page.start),
        };
        let first_page_start = page_start(pages.first());
        let last_page_start = page_start(pages.last());
        let from = visual_mode.cursor.distance_from_chapter_start;
        let after_motion = match text.moved(from, motion, repeats) {
            Moved::To(cursor) => {
                visual_mode.put_cursor(chapter, &text, cursor);
                open_book.show_page_starting_at(cursor.page_start);
                AfterMotion::Stay
            }
            Moved::PastChapterEnd => {
                visual_mode.cursor_to_land_on = Some(CursorToLandOn::FirstCharacter);
                AfterMotion::Turn {
                    from: last_page_start,
                    direction: Direction::Forward,
                }
            }
            Moved::BeforeChapterStart => {
                visual_mode.cursor_to_land_on =
                    Some(motion.cursor_to_land_on_in_previous_chapter());
                AfterMotion::Turn {
                    from: first_page_start,
                    direction: Direction::Back,
                }
            }
        };
        match after_motion {
            AfterMotion::Stay => WindowRequests::default(),
            AfterMotion::Turn { from, direction } => self.turn_from(from, PageCount(1), direction),
        }
    }

    fn go_to_other_end(&mut self) -> WindowRequests {
        let Some(visual_mode) = &mut self.visual_mode else {
            return WindowRequests::default();
        };
        let Some(selection) = &mut visual_mode.selection else {
            return WindowRequests::default();
        };
        std::mem::swap(&mut selection.other_end, &mut visual_mode.cursor);
        std::mem::swap(&mut selection.other_end_line, &mut visual_mode.cursor_line);
        visual_mode.cursor_to_land_on = None;
        let cursor = visual_mode.cursor;
        self.go_to_place(cursor)
    }

    fn copy_selection_and_leave(&mut self) -> WindowRequests {
        let selected = self
            .visual_mode
            .take()
            .and_then(|visual_mode| visual_mode.selection_ends());
        let (Some(selected), Some(open_book)) = (selected, &self.open_book) else {
            return WindowRequests::default();
        };
        let text = open_book.laid_out_book.text_between(&selected);
        WindowRequests {
            text_to_copy: Some(text).filter(|text| !text.is_empty()),
            ..WindowRequests::default()
        }
    }

    pub(crate) fn click_in_visual_mode(&mut self, point: WindowPoint) {
        let Some(visual_mode) = &self.visual_mode else {
            return;
        };
        let shown = self
            .open_book
            .as_ref()
            .and_then(|open_book| open_book.shown.as_ref());
        let selected = shown.and_then(|shown| visual_mode.selected_in(shown.chapter));
        let clicked_characters = shown
            .and_then(|shown| shown.page.word_at(point.left, point.top))
            .and_then(|word| word.characters_in_chapter.clone());
        let is_click_inside = match (&selected, &clicked_characters) {
            (Some(selected), Some(clicked)) => {
                clicked.start < selected.end && selected.start < clicked.end
            }
            _ => false,
        };
        if visual_mode.selection.is_some() && !is_click_inside {
            self.visual_mode = None;
        }
    }

    pub(crate) fn leave_what_mouse_interrupts(&mut self) {
        self.command_box.clear();
        self.link_labels = None;
        self.pending_keys.drop();
    }

    pub(crate) fn select_word_at(&mut self, point: WindowPoint) {
        let Some(open_book) = &self.open_book else {
            return;
        };
        let (Some(shown), Some(pages)) = (&open_book.shown, open_book.shown_chapter_pages()) else {
            return;
        };
        let word = shown
            .page
            .word_at(point.left, point.top)
            .and_then(|word| character_under(point, word, &open_book.laid_out_book))
            .and_then(|character| ShownText::of(&pages).word_around(character));
        let Some(word) = word else {
            return;
        };
        let last_character = CharacterCount(word.end.0.saturating_sub(1));
        let chapter = shown.chapter;
        self.select_by_character(chapter, word.start, last_character);
    }

    fn select_by_character(
        &mut self,
        chapter: ChapterIndex,
        other_end: CharacterCount,
        cursor: CharacterCount,
    ) {
        let Some(open_book) = &mut self.open_book else {
            return;
        };
        let mut visual_mode = VisualMode::with_cursor_at(Place {
            chapter,
            distance_from_chapter_start: cursor,
        });
        visual_mode.cursor_to_land_on = Some(CursorToLandOn::NearestTo(cursor));
        let other_end = Place {
            chapter,
            distance_from_chapter_start: other_end,
        };
        visual_mode.selection = Some(Selection {
            kind: SelectionKind::ByCharacter,
            other_end,
            other_end_line: one_character_at(other_end),
        });
        open_book.rest_cursor_of(&mut visual_mode);
        self.visual_mode = Some(visual_mode);
        self.leave_what_mouse_interrupts();
    }

    pub(crate) fn select_between(&mut self, press: WindowPoint, pointer: WindowPoint) {
        let Some(open_book) = &self.open_book else {
            return;
        };
        let Some(shown) = &open_book.shown else {
            return;
        };
        let character_nearest_to = |point: WindowPoint| {
            let word = shown.page.word_nearest_to(point.left, point.top)?;
            character_under(point, word, &open_book.laid_out_book)
        };
        let (Some(other_end), Some(cursor)) =
            (character_nearest_to(press), character_nearest_to(pointer))
        else {
            return;
        };
        let chapter = shown.chapter;
        self.select_by_character(chapter, other_end, cursor);
    }
}

#[cfg(test)]
mod tests;
