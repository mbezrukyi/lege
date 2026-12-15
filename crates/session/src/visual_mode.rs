use std::ops::Range;

use content::{ChapterIndex, CharacterCount, Place};
use laid_out_book::{Answer, PageCount, PageOfTheBook, PointOfAWord};
use layout::{Page, rows_on_a_page, word_at, word_nearest_to};

use crate::Match;
use crate::chapter_lengths::Percent;
use crate::command::{
    Command, FULLSCREEN, LARGER_AND_SMALLER_TEXT, NEXT_AND_PREVIOUS_CHAPTER, PERCENT_OF_THE_BOOK,
    POSITION, SIGN_OF_A_COUNT, START_AND_END_OF_THE_BOOK, SWITCH_THE_THEME,
};
use crate::keys_box::{Group, KeysOfABinding, ListedAs, ListedBinding, name_of};
use crate::shown_text::{CursorOnAPage, CursorToLandOn, Motion, Moved, ShownText};
use crate::typed_command::{Sign, TypedCommand};
use crate::{
    Direction, Key, PointInTheWindow, Question, RequestsToTheWindow, Session, StepCount,
    StepThroughTheMatches,
};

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

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Drag {
    chapter: ChapterIndex,
    character_of_the_press: Option<CharacterCount>,
    asked_for: Option<PointOfAWord>,
    newest_not_asked_for: Option<PointOfAWord>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum ActionOfVisualMode {
    Move(Motion),
    MoveByHalfAPage(Direction),
    Run(Command),
    GoToThePercentOfTheCount,
    Select(SelectionKind),
    GoToTheOtherEnd,
    CopyAndLeave,
    OpenSearchBox,
    NextMatch,
    PreviousMatch,
    Leave,
    OpenKeysBox,
}

enum BoundInVisualMode {
    Action(ActionOfVisualMode),
    MoreKeysToCome,
    Nothing,
}

const PRESSES_OF_A_CLICK: PressCount = PressCount(1);
const PRESSES_OF_A_DOUBLE_CLICK: PressCount = PressCount(2);

const fn listed(group: Group, what_the_keys_do: &'static str) -> Option<ListedAs> {
    Some(ListedAs {
        group,
        what_the_keys_do,
    })
}

const fn moved_to_the_cursor(listed_as: ListedAs) -> Option<ListedAs> {
    listed(Group::Cursor, listed_as.what_the_keys_do)
}

const BY_CHARACTER: Option<ListedAs> = listed(Group::Cursor, "character");
const BY_WORD: Option<ListedAs> = listed(Group::Cursor, "word");
const BY_LINE: Option<ListedAs> = listed(Group::Cursor, "line");
const TO_THE_ENDS_OF_THE_LINE: Option<ListedAs> = listed(Group::Cursor, "ends of the line");
const BY_PARAGRAPH: Option<ListedAs> = listed(Group::Cursor, "paragraph");
const BY_HALF_A_PAGE: Option<ListedAs> = listed(Group::Cursor, "half a page down, up");
const TO_THE_START_AND_THE_END_OF_THE_BOOK: Option<ListedAs> =
    moved_to_the_cursor(START_AND_END_OF_THE_BOOK);
const TO_THE_NEXT_AND_THE_PREVIOUS_CHAPTER: Option<ListedAs> =
    moved_to_the_cursor(NEXT_AND_PREVIOUS_CHAPTER);
const TO_A_PERCENT_OF_THE_BOOK: Option<ListedAs> = moved_to_the_cursor(PERCENT_OF_THE_BOOK);
const SEARCH: Option<ListedAs> = listed(Group::Cursor, "search");
const SELECT_BY_CHARACTER: Option<ListedAs> = listed(Group::Selection, "select by character");
const SELECT_BY_LINE: Option<ListedAs> = listed(Group::Selection, "select by line");
const OTHER_END: Option<ListedAs> = listed(Group::Selection, "other end");
const COPY_AND_LEAVE: Option<ListedAs> = listed(Group::Selection, "copy and leave");
const LEAVE: Option<ListedAs> = listed(Group::Selection, "leave");
const NOT_LISTED: Option<ListedAs> = None;

struct BindingOfVisualMode {
    keys: &'static [Key],
    action: ActionOfVisualMode,
    listed_as: Option<ListedAs>,
}

const fn binding(
    keys: &'static [Key],
    action: ActionOfVisualMode,
    listed_as: Option<ListedAs>,
) -> BindingOfVisualMode {
    BindingOfVisualMode {
        keys,
        action,
        listed_as,
    }
}

static BINDINGS_OF_VISUAL_MODE: [BindingOfVisualMode; 32] = [
    binding(
        &[Key::Character('h')],
        ActionOfVisualMode::Move(Motion::PreviousCharacter),
        BY_CHARACTER,
    ),
    binding(
        &[Key::Character('l')],
        ActionOfVisualMode::Move(Motion::NextCharacter),
        BY_CHARACTER,
    ),
    binding(
        &[Key::Character('w')],
        ActionOfVisualMode::Move(Motion::NextWord),
        BY_WORD,
    ),
    binding(
        &[Key::Character('b')],
        ActionOfVisualMode::Move(Motion::PreviousWord),
        BY_WORD,
    ),
    binding(
        &[Key::Character('e')],
        ActionOfVisualMode::Move(Motion::EndOfWord),
        BY_WORD,
    ),
    binding(
        &[Key::Character('j')],
        ActionOfVisualMode::Move(Motion::NextLine),
        BY_LINE,
    ),
    binding(
        &[Key::Character('k')],
        ActionOfVisualMode::Move(Motion::PreviousLine),
        BY_LINE,
    ),
    binding(
        &[Key::Character('0')],
        ActionOfVisualMode::Move(Motion::StartOfLine),
        TO_THE_ENDS_OF_THE_LINE,
    ),
    binding(
        &[Key::Character('$')],
        ActionOfVisualMode::Move(Motion::EndOfLine),
        TO_THE_ENDS_OF_THE_LINE,
    ),
    binding(
        &[Key::Character('{')],
        ActionOfVisualMode::Move(Motion::PreviousParagraph),
        BY_PARAGRAPH,
    ),
    binding(
        &[Key::Character('}')],
        ActionOfVisualMode::Move(Motion::NextParagraph),
        BY_PARAGRAPH,
    ),
    binding(
        &[Key::Control('d')],
        ActionOfVisualMode::MoveByHalfAPage(Direction::Forward),
        BY_HALF_A_PAGE,
    ),
    binding(
        &[Key::Control('u')],
        ActionOfVisualMode::MoveByHalfAPage(Direction::Back),
        BY_HALF_A_PAGE,
    ),
    binding(
        &[Key::Character('g'), Key::Character('g')],
        ActionOfVisualMode::Run(Command::Start),
        TO_THE_START_AND_THE_END_OF_THE_BOOK,
    ),
    binding(
        &[Key::Character('G')],
        ActionOfVisualMode::Run(Command::End),
        TO_THE_START_AND_THE_END_OF_THE_BOOK,
    ),
    binding(
        &[Key::Character(']'), Key::Character(']')],
        ActionOfVisualMode::Run(Command::NextChapter),
        TO_THE_NEXT_AND_THE_PREVIOUS_CHAPTER,
    ),
    binding(
        &[Key::Character('['), Key::Character('[')],
        ActionOfVisualMode::Run(Command::PreviousChapter),
        TO_THE_NEXT_AND_THE_PREVIOUS_CHAPTER,
    ),
    binding(
        &[Key::Character('%')],
        ActionOfVisualMode::GoToThePercentOfTheCount,
        TO_A_PERCENT_OF_THE_BOOK,
    ),
    binding(
        &[Key::Character('/')],
        ActionOfVisualMode::OpenSearchBox,
        SEARCH,
    ),
    binding(
        &[Key::Character('n')],
        ActionOfVisualMode::NextMatch,
        SEARCH,
    ),
    binding(
        &[Key::Character('N')],
        ActionOfVisualMode::PreviousMatch,
        SEARCH,
    ),
    binding(
        &[Key::Character('v')],
        ActionOfVisualMode::Select(SelectionKind::ByCharacter),
        SELECT_BY_CHARACTER,
    ),
    binding(
        &[Key::Character('V')],
        ActionOfVisualMode::Select(SelectionKind::ByLine),
        SELECT_BY_LINE,
    ),
    binding(
        &[Key::Character('o')],
        ActionOfVisualMode::GoToTheOtherEnd,
        OTHER_END,
    ),
    binding(
        &[Key::Character('y')],
        ActionOfVisualMode::CopyAndLeave,
        COPY_AND_LEAVE,
    ),
    binding(&[Key::Escape], ActionOfVisualMode::Leave, LEAVE),
    binding(
        &[Key::Control('g')],
        ActionOfVisualMode::Run(Command::ShowPosition),
        Some(POSITION),
    ),
    binding(
        &[Key::Character('+')],
        ActionOfVisualMode::Run(Command::Larger),
        Some(LARGER_AND_SMALLER_TEXT),
    ),
    binding(
        &[Key::Character('-')],
        ActionOfVisualMode::Run(Command::Smaller),
        Some(LARGER_AND_SMALLER_TEXT),
    ),
    binding(
        &[Key::Control('r')],
        ActionOfVisualMode::Run(Command::SwitchTheme),
        Some(SWITCH_THE_THEME),
    ),
    binding(
        &[Key::Character('F')],
        ActionOfVisualMode::Run(Command::ToggleFullscreen),
        Some(FULLSCREEN),
    ),
    binding(
        &[Key::Character('?')],
        ActionOfVisualMode::OpenKeysBox,
        NOT_LISTED,
    ),
];

fn bound_in_visual_mode(keys: &[Key]) -> BoundInVisualMode {
    let mut bound = BoundInVisualMode::Nothing;
    for binding in BINDINGS_OF_VISUAL_MODE.iter() {
        if !binding.keys.starts_with(keys) {
            continue;
        }
        if binding.keys.len() == keys.len() {
            return BoundInVisualMode::Action(binding.action.clone());
        }
        bound = BoundInVisualMode::MoreKeysToCome;
    }
    bound
}

pub(crate) fn listed_bindings_of_visual_mode() -> impl Iterator<Item = ListedBinding> {
    BINDINGS_OF_VISUAL_MODE.iter().filter_map(|binding| {
        let mut in_the_square = String::new();
        if binding.action == ActionOfVisualMode::GoToThePercentOfTheCount {
            in_the_square.push(SIGN_OF_A_COUNT);
        }
        for key in binding.keys {
            in_the_square.push_str(&name_of(*key));
        }
        Some(ListedBinding {
            keys: KeysOfABinding {
                in_the_square,
                is_followed_by_the_letter_of_a_mark: false,
            },
            listed_as: binding.listed_as?,
        })
    })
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

    fn put_the_cursor(&mut self, chapter: ChapterIndex, text: &ShownText, cursor: CursorOnAPage) {
        self.cursor = Place {
            chapter,
            characters_from_chapter_start: cursor.character,
        };
        self.line_of_the_cursor = text
            .line_holding(cursor.character)
            .unwrap_or_else(|| one_character_at(self.cursor));
    }

    pub(crate) fn rest_on(
        &mut self,
        shown: &PageOfTheBook,
        pages_of_the_chapter: &[Page],
    ) -> Option<CharacterCount> {
        let text = ShownText::of(pages_of_the_chapter);
        let cursor = match self.cursor_to_land_on.take() {
            Some(cursor_to_land_on) => text.landing(cursor_to_land_on, shown.characters.start),
            None if self.cursor.chapter == shown.chapter => {
                text.at_or_after(self.cursor.characters_from_chapter_start)
            }
            None if self.cursor.chapter > shown.chapter => {
                text.landing(CursorToLandOn::LastCharacter, shown.characters.start)
            }
            None => text.first_on_the_page_starting_at(shown.characters.start),
        };
        match cursor {
            Some(cursor) => self.put_the_cursor(shown.chapter, &text, cursor),
            None => {
                self.cursor = Place {
                    chapter: shown.chapter,
                    characters_from_chapter_start: CharacterCount(0),
                };
                self.line_of_the_cursor = CharacterCount(0)..CharacterCount(0);
            }
        }
        if let Some(selection) = &mut self.selection
            && selection.other_end.chapter == shown.chapter
            && let Some(line) = text.line_holding(selection.other_end.characters_from_chapter_start)
        {
            selection.line_of_the_other_end = line;
        }
        cursor.map(|cursor| cursor.start_of_its_page)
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
    Turn { from: Place, direction: Direction },
}

impl Session {
    pub(crate) fn enter_visual_mode(&mut self) {
        if self.is_a_page_awaited() {
            return;
        }
        let Some(open_book) = &mut self.open_book else {
            return;
        };
        let current_match = open_book.marked_matches().1.map(Match::place);
        let (Some(shown), Some(pages)) = (&open_book.shown, open_book.pages_of_the_shown_chapter())
        else {
            return;
        };
        let text = ShownText::of(&pages);
        let first_place_of_the_cursor = current_match
            .and_then(|place| text.at_or_after(place.characters_from_chapter_start))
            .or_else(|| text.first_on_the_page_starting_at(shown.characters.start));
        let Some(cursor) = first_place_of_the_cursor else {
            return;
        };
        let mut visual_mode = VisualMode::with_the_cursor_at(Place {
            chapter: shown.chapter,
            characters_from_chapter_start: cursor.character,
        });
        open_book.rest_the_cursor_of(&mut visual_mode);
        self.visual_mode = Some(visual_mode);
        self.link_labels = None;
    }

    pub(crate) fn press_in_visual_mode(&mut self, key: Key) -> RequestsToTheWindow {
        if key == Key::Escape {
            self.drop_the_pending_key_and_the_count();
        }
        if self.takes_as_a_digit_of_the_count(key) {
            return RequestsToTheWindow::default();
        }
        self.add_to_the_pending_keys(key);
        let action = match bound_in_visual_mode(&self.pending_keys) {
            BoundInVisualMode::MoreKeysToCome => return RequestsToTheWindow::default(),
            BoundInVisualMode::Nothing => {
                self.drop_the_pending_key_and_the_count();
                return RequestsToTheWindow::default();
            }
            BoundInVisualMode::Action(action) => action,
        };
        let count = self.digits_of_the_count.parse().ok();
        let typed_keys = std::mem::take(&mut self.pending_key_and_count);
        self.drop_the_pending_key_and_the_count();
        let repeats = count.unwrap_or(1);
        match action {
            ActionOfVisualMode::Move(motion) => self.move_the_cursor(motion, repeats),
            ActionOfVisualMode::MoveByHalfAPage(direction) => {
                let motion = match direction {
                    Direction::Forward => Motion::NextLine,
                    Direction::Back => Motion::PreviousLine,
                };
                let lines = self.half_the_lines_of_a_page().saturating_mul(repeats);
                self.move_the_cursor(motion, lines)
            }
            ActionOfVisualMode::Run(command) => {
                self.run_or_show_the_mistake(command, count, typed_keys)
            }
            ActionOfVisualMode::GoToThePercentOfTheCount => match count.and_then(Percent::of) {
                Some(percent) => {
                    self.run_or_show_the_mistake(Command::Percent(percent), count, typed_keys)
                }
                None => RequestsToTheWindow::default(),
            },
            ActionOfVisualMode::Select(kind) => {
                if let Some(visual_mode) = &mut self.visual_mode {
                    visual_mode.select(kind);
                }
                RequestsToTheWindow::default()
            }
            ActionOfVisualMode::GoToTheOtherEnd => self.go_to_the_other_end_of_the_selection(),
            ActionOfVisualMode::CopyAndLeave => self.copy_the_selection_and_leave(),
            ActionOfVisualMode::OpenSearchBox => {
                self.typed_command = Some(TypedCommand::new(Sign::Search));
                RequestsToTheWindow::default()
            }
            ActionOfVisualMode::NextMatch => self.move_to_a_match(StepThroughTheMatches {
                direction: Direction::Forward,
                steps: StepCount(repeats),
            }),
            ActionOfVisualMode::PreviousMatch => self.move_to_a_match(StepThroughTheMatches {
                direction: Direction::Back,
                steps: StepCount(repeats),
            }),
            ActionOfVisualMode::Leave => {
                self.visual_mode = None;
                RequestsToTheWindow::default()
            }
            ActionOfVisualMode::OpenKeysBox => {
                self.open_the_keys_box();
                RequestsToTheWindow::default()
            }
        }
    }

    fn half_the_lines_of_a_page(&self) -> usize {
        self.settings_of_the_layout()
            .map_or(1, |settings| {
                rows_on_a_page(settings.text_size, &settings.page) / 2
            })
            .max(1)
    }

    pub(crate) fn turn_and_put_the_cursor_on_the_new_page(
        &mut self,
        direction: Direction,
        pages: PageCount,
    ) -> RequestsToTheWindow {
        let has_a_shown_page = self
            .open_book
            .as_ref()
            .is_some_and(|open_book| open_book.shown.is_some());
        if self.is_a_page_awaited() || !has_a_shown_page {
            return RequestsToTheWindow::default();
        }
        if let Some(visual_mode) = &mut self.visual_mode {
            visual_mode.cursor_to_land_on = Some(CursorToLandOn::FirstCharacterOfTheShownPage);
        }
        self.turn(direction, pages)
    }

    fn move_the_cursor(&mut self, motion: Motion, repeats: usize) -> RequestsToTheWindow {
        if self.is_a_page_awaited() {
            return RequestsToTheWindow::default();
        }
        let (Some(visual_mode), Some(open_book)) = (&mut self.visual_mode, &mut self.open_book)
        else {
            return RequestsToTheWindow::default();
        };
        let (Some(shown), Some(pages)) = (&open_book.shown, open_book.pages_of_the_shown_chapter())
        else {
            return RequestsToTheWindow::default();
        };
        let text = ShownText::of(&pages);
        let chapter = shown.chapter;
        let start_of_a_page_of_the_shown_chapter = |page: Option<&Page>| Place {
            chapter,
            characters_from_chapter_start: page.map_or(CharacterCount(0), |page| page.start),
        };
        let start_of_the_first_page = start_of_a_page_of_the_shown_chapter(pages.first());
        let start_of_the_last_page = start_of_a_page_of_the_shown_chapter(pages.last());
        let from = visual_mode.cursor.characters_from_chapter_start;
        let after_the_motion = match text.moved(from, motion, repeats) {
            Moved::To(cursor) => {
                visual_mode.put_the_cursor(chapter, &text, cursor);
                open_book.show_the_page_of_the_chapter_starting_at(cursor.start_of_its_page);
                AfterAMotion::Stay
            }
            Moved::PastTheEndOfTheChapter => {
                visual_mode.cursor_to_land_on = Some(CursorToLandOn::FirstCharacter);
                AfterAMotion::Turn {
                    from: start_of_the_last_page,
                    direction: Direction::Forward,
                }
            }
            Moved::BeforeTheStartOfTheChapter => {
                visual_mode.cursor_to_land_on =
                    Some(motion.cursor_to_land_on_in_the_previous_chapter());
                AfterAMotion::Turn {
                    from: start_of_the_first_page,
                    direction: Direction::Back,
                }
            }
        };
        match after_the_motion {
            AfterAMotion::Stay => RequestsToTheWindow::default(),
            AfterAMotion::Turn { from, direction } => self.ask(Question::PageSomePagesAway {
                from,
                pages: PageCount(1),
                direction,
            }),
        }
    }

    fn go_to_the_other_end_of_the_selection(&mut self) -> RequestsToTheWindow {
        let Some(visual_mode) = &mut self.visual_mode else {
            return RequestsToTheWindow::default();
        };
        let Some(selection) = &mut visual_mode.selection else {
            return RequestsToTheWindow::default();
        };
        std::mem::swap(&mut selection.other_end, &mut visual_mode.cursor);
        std::mem::swap(
            &mut selection.line_of_the_other_end,
            &mut visual_mode.line_of_the_cursor,
        );
        visual_mode.cursor_to_land_on = None;
        let cursor = visual_mode.cursor;
        self.go_to_place(cursor)
    }

    fn copy_the_selection_and_leave(&mut self) -> RequestsToTheWindow {
        let selected = self
            .visual_mode
            .take()
            .and_then(|visual_mode| visual_mode.ends_of_the_selection());
        let (Some(selected), Some(open_book)) = (selected, &mut self.open_book) else {
            return RequestsToTheWindow::default();
        };
        open_book.awaited_text_to_copy = Some(selected);
        self.copy_the_awaited_text()
    }

    pub(crate) fn copy_the_awaited_text(&mut self) -> RequestsToTheWindow {
        let Some(open_book) = &mut self.open_book else {
            return RequestsToTheWindow::default();
        };
        let Some(selected) = open_book.awaited_text_to_copy.take() else {
            return RequestsToTheWindow::default();
        };
        match open_book.laid_out_book.text_between(&selected) {
            Answer::Ready(text) => RequestsToTheWindow {
                text_to_copy: Some(text).filter(|text| !text.is_empty()),
                ..RequestsToTheWindow::default()
            },
            Answer::NotYet => {
                open_book.awaited_text_to_copy = Some(selected);
                RequestsToTheWindow::default()
            }
        }
    }

    fn is_the_page_under_a_box(&self) -> bool {
        self.typed_command.is_some() || self.kind_of_the_open_box().is_some()
    }

    pub(crate) fn press_the_mouse(
        &mut self,
        point: PointInTheWindow,
        count: PressCount,
    ) -> RequestsToTheWindow {
        self.press_of_the_mouse = None;
        self.drag = None;
        if self.is_the_page_under_a_box() {
            return RequestsToTheWindow::default();
        }
        self.press_of_the_mouse = Some(PressOfTheMouse {
            at: point,
            count,
            has_dragged: false,
        });
        if count == PRESSES_OF_A_DOUBLE_CLICK {
            self.select_the_word_at(point);
        }
        RequestsToTheWindow::default()
    }

    pub(crate) fn move_the_pressed_mouse(
        &mut self,
        point: PointInTheWindow,
    ) -> RequestsToTheWindow {
        let Some(press) = &mut self.press_of_the_mouse else {
            return RequestsToTheWindow::default();
        };
        let is_a_drag =
            press.count == PRESSES_OF_A_CLICK && (press.has_dragged || press.at != point);
        if !is_a_drag {
            return RequestsToTheWindow::default();
        }
        press.has_dragged = true;
        let pressed_at = press.at;
        self.drag_from_the_press_to(pressed_at, point);
        RequestsToTheWindow::default()
    }

    pub(crate) fn release_the_mouse(&mut self, point: PointInTheWindow) -> RequestsToTheWindow {
        match self.press_of_the_mouse.take() {
            Some(press) if press.count == PRESSES_OF_A_CLICK && !press.has_dragged => {
                self.click(point)
            }
            _ => RequestsToTheWindow::default(),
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
        let selected = shown.and_then(|shown| visual_mode.selected_in(shown.chapter));
        let clicked_characters = shown
            .and_then(|shown| word_at(&shown.page, point.left, point.top))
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
        if self.is_a_page_awaited() {
            return;
        }
        let Some(open_book) = &self.open_book else {
            return;
        };
        let (Some(shown), Some(pages)) = (&open_book.shown, open_book.pages_of_the_shown_chapter())
        else {
            return;
        };
        let word = word_at(&shown.page, point.left, point.top)
            .and_then(|word| word.characters_of_the_chapter.clone())
            .and_then(|of_word| ShownText::of(&pages).word_around(of_word.start));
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
        open_book.rest_the_cursor_of(&mut visual_mode);
        self.visual_mode = Some(visual_mode);
        self.leave_what_the_mouse_interrupts();
    }

    fn drag_from_the_press_to(
        &mut self,
        pressed_at: PointInTheWindow,
        dragged_to: PointInTheWindow,
    ) {
        if self.is_a_page_awaited() {
            return;
        }
        let Some(shown) = self
            .open_book
            .as_ref()
            .and_then(|open_book| open_book.shown.as_ref())
        else {
            return;
        };
        let nearest_word_to = |point: PointInTheWindow| {
            Some(PointOfAWord {
                word: word_nearest_to(&shown.page, point.left, point.top)?.clone(),
                left: point.left,
            })
        };
        let Some(newest) = nearest_word_to(dragged_to) else {
            return;
        };
        let drag = self.drag.get_or_insert_with(|| Drag {
            chapter: shown.chapter,
            character_of_the_press: None,
            asked_for: nearest_word_to(pressed_at),
            newest_not_asked_for: None,
        });
        drag.newest_not_asked_for = Some(newest);
        self.follow_the_drag();
    }

    pub(crate) fn follow_the_drag(&mut self) {
        if self.is_a_page_awaited() {
            return;
        }
        while let (Some(drag), Some(open_book)) = (&mut self.drag, &self.open_book) {
            let next = drag
                .asked_for
                .take()
                .or_else(|| drag.newest_not_asked_for.take());
            let Some(point) = next else {
                return;
            };
            let character = match open_book.laid_out_book.character_under(&point) {
                Answer::Ready(Some(character)) => character,
                Answer::Ready(None) => {
                    self.drag = None;
                    return;
                }
                Answer::NotYet => {
                    drag.asked_for = Some(point);
                    return;
                }
            };
            match drag.character_of_the_press {
                None => drag.character_of_the_press = Some(character),
                Some(character_of_the_press) => {
                    let chapter = drag.chapter;
                    self.select_by_character(chapter, character_of_the_press, character);
                }
            }
        }
    }
}
