use content::ChapterIndex;
use laid_out_book::{ChapterCount, Direction, PageCount};
use layout::wide_tables::Scroll;

use crate::command_box::Sign;
use crate::jump_list::{JumpList, StepCount};
use crate::keys_box::{BindingKeys, Group, ListedAs, ListedBinding, name_of};
use crate::mark::{MarkLetter, MarkLetters};
use crate::percent::{Percent, WORDS_FOR_WRONG_PERCENT};
use crate::setting::Setting;
use crate::{Key, Session, Theme, WindowRequests, pending_keys, search};

const WORDS_FOR_WRONG_MARK: &str = "a mark is a letter from a to z";
const WORDS_FOR_EMPTY_SEARCH: &str = "a search needs its text";
pub(crate) const KEY_BEFORE_MARK_TO_JUMP_TO: Key = Key::Character('\'');

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Command {
    Back,
    Clear,
    DeleteMarks(MarkLetters),
    End,
    Forward,
    JumpToMark(MarkLetter),
    Larger,
    NextChapter,
    NextMatch,
    NextPage,
    NextTableColumn,
    Open(String),
    OpenContents,
    OpenFilePicker,
    OpenKeysBox,
    OpenRecentBooks,
    OpenSettingsBox,
    Percent(Percent),
    PreviousChapter,
    PreviousMatch,
    PreviousPage,
    PreviousTableColumn,
    Quit,
    Reload,
    Return,
    Search(String),
    SetMark(MarkLetter),
    ShowLinkLabels,
    ShowPosition,
    Smaller,
    Start,
    SwitchTheme,
    ToggleFullscreen,
    Visual,
    OpenCommandBox,
    OpenSearchBox,
}

pub(crate) enum Takes {
    NoArgument(Command),
    Argument(fn(&str) -> Result<Command, &'static str>),
}

pub(crate) struct NamedCommand {
    pub(crate) name: &'static str,
    pub(crate) takes: Takes,
}

pub(crate) static COMMANDS_IN_ALPHABETICAL_ORDER: [NamedCommand; 32] = [
    NamedCommand {
        name: "back",
        takes: Takes::NoArgument(Command::Back),
    },
    NamedCommand {
        name: "contents",
        takes: Takes::NoArgument(Command::OpenContents),
    },
    NamedCommand {
        name: "delmarks",
        takes: Takes::Argument(delete_marks),
    },
    NamedCommand {
        name: "end",
        takes: Takes::NoArgument(Command::End),
    },
    NamedCommand {
        name: "forward",
        takes: Takes::NoArgument(Command::Forward),
    },
    NamedCommand {
        name: "fullscreen",
        takes: Takes::NoArgument(Command::ToggleFullscreen),
    },
    NamedCommand {
        name: "jump",
        takes: Takes::Argument(jump_to_mark),
    },
    NamedCommand {
        name: "keys",
        takes: Takes::NoArgument(Command::OpenKeysBox),
    },
    NamedCommand {
        name: "larger",
        takes: Takes::NoArgument(Command::Larger),
    },
    NamedCommand {
        name: "links",
        takes: Takes::NoArgument(Command::ShowLinkLabels),
    },
    NamedCommand {
        name: "mark",
        takes: Takes::Argument(set_mark),
    },
    NamedCommand {
        name: "next-chapter",
        takes: Takes::NoArgument(Command::NextChapter),
    },
    NamedCommand {
        name: "next-match",
        takes: Takes::NoArgument(Command::NextMatch),
    },
    NamedCommand {
        name: "next-page",
        takes: Takes::NoArgument(Command::NextPage),
    },
    NamedCommand {
        name: "next-table-column",
        takes: Takes::NoArgument(Command::NextTableColumn),
    },
    NamedCommand {
        name: "open",
        takes: Takes::Argument(open),
    },
    NamedCommand {
        name: "percent",
        takes: Takes::Argument(percent),
    },
    NamedCommand {
        name: "position",
        takes: Takes::NoArgument(Command::ShowPosition),
    },
    NamedCommand {
        name: "previous-chapter",
        takes: Takes::NoArgument(Command::PreviousChapter),
    },
    NamedCommand {
        name: "previous-match",
        takes: Takes::NoArgument(Command::PreviousMatch),
    },
    NamedCommand {
        name: "previous-page",
        takes: Takes::NoArgument(Command::PreviousPage),
    },
    NamedCommand {
        name: "previous-table-column",
        takes: Takes::NoArgument(Command::PreviousTableColumn),
    },
    NamedCommand {
        name: "quit",
        takes: Takes::NoArgument(Command::Quit),
    },
    NamedCommand {
        name: "recent",
        takes: Takes::NoArgument(Command::OpenRecentBooks),
    },
    NamedCommand {
        name: "reload",
        takes: Takes::NoArgument(Command::Reload),
    },
    NamedCommand {
        name: "return",
        takes: Takes::NoArgument(Command::Return),
    },
    NamedCommand {
        name: "search",
        takes: Takes::Argument(search),
    },
    NamedCommand {
        name: "settings",
        takes: Takes::NoArgument(Command::OpenSettingsBox),
    },
    NamedCommand {
        name: "smaller",
        takes: Takes::NoArgument(Command::Smaller),
    },
    NamedCommand {
        name: "start",
        takes: Takes::NoArgument(Command::Start),
    },
    NamedCommand {
        name: "theme",
        takes: Takes::NoArgument(Command::SwitchTheme),
    },
    NamedCommand {
        name: "visual",
        takes: Takes::NoArgument(Command::Visual),
    },
];

fn percent(argument: &str) -> Result<Command, &'static str> {
    argument
        .parse()
        .ok()
        .and_then(Percent::of)
        .map(Command::Percent)
        .ok_or(WORDS_FOR_WRONG_PERCENT)
}

fn search(argument: &str) -> Result<Command, &'static str> {
    if argument.is_empty() {
        return Err(WORDS_FOR_EMPTY_SEARCH);
    }
    Ok(Command::Search(argument.to_string()))
}

fn open(argument: &str) -> Result<Command, &'static str> {
    Ok(if argument.is_empty() {
        Command::OpenFilePicker
    } else {
        Command::Open(argument.to_string())
    })
}

fn set_mark(argument: &str) -> Result<Command, &'static str> {
    MarkLetter::only_character_of(argument)
        .map(Command::SetMark)
        .ok_or(WORDS_FOR_WRONG_MARK)
}

fn jump_to_mark(argument: &str) -> Result<Command, &'static str> {
    MarkLetter::only_character_of(argument)
        .map(Command::JumpToMark)
        .ok_or(WORDS_FOR_WRONG_MARK)
}

fn delete_marks(argument: &str) -> Result<Command, &'static str> {
    let mut letters = MarkLetters::default();
    for character in argument
        .chars()
        .filter(|character| !character.is_whitespace())
    {
        letters.insert(MarkLetter::of(character).ok_or(WORDS_FOR_WRONG_MARK)?);
    }
    if letters.is_empty() {
        return Err(WORDS_FOR_WRONG_MARK);
    }
    Ok(Command::DeleteMarks(letters))
}

#[derive(Clone, Copy)]
enum KeyPattern {
    Exactly(Key),
    AnyMarkLetter,
}

enum Runs {
    Command(Command),
    CommandWithLetter(fn(MarkLetter) -> Command),
    PercentFromCount,
}

pub(crate) struct Binding {
    keys: &'static [KeyPattern],
    runs: Runs,
    listed_as: ListedAs,
}

const fn listed(group: Group, effect: &'static str) -> ListedAs {
    ListedAs { group, effect }
}

pub(crate) const COUNT_SIGN: char = 'N';
const NEXT_AND_PREVIOUS_PAGE: ListedAs = listed(Group::Pages, "next, previous page");
pub(crate) const BOOK_START_AND_END: ListedAs = listed(Group::Pages, "start, end of the book");
pub(crate) const NEXT_AND_PREVIOUS_CHAPTER: ListedAs =
    listed(Group::Pages, "next, previous chapter");
pub(crate) const BOOK_PERCENT: ListedAs = listed(Group::Pages, "percent of the book");
const NEXT_AND_PREVIOUS_TABLE_COLUMN: ListedAs =
    listed(Group::Pages, "next, previous table column");
const SEARCH: ListedAs = listed(Group::Search, "search");
const NEXT_AND_PREVIOUS_MATCH: ListedAs = listed(Group::Search, "next, previous match");
const FOLLOW_LINK: ListedAs = listed(Group::Jumps, "follow a link");
const BACK_AND_FORWARD: ListedAs = listed(Group::Jumps, "back, forward");
const SET_MARK: ListedAs = listed(Group::Jumps, "set a mark");
const JUMP_TO_MARK: ListedAs = listed(Group::Jumps, "jump to a mark");
const BACK_TO_PLACE_BEFORE_JUMP: ListedAs =
    listed(Group::Jumps, "back to the place before the jump");
const TABLE_OF_CONTENTS: ListedAs = listed(Group::Boxes, "table of contents");
const RECENT_BOOKS: ListedAs = listed(Group::Boxes, "recent books");
const OPEN_BOOK: ListedAs = listed(Group::Boxes, "open a book");
const SETTINGS: ListedAs = listed(Group::Boxes, "settings");
pub(crate) const POSITION: ListedAs = listed(Group::Boxes, "position");
const COMMAND: ListedAs = listed(Group::Boxes, "command");
const KEYS: ListedAs = listed(Group::Boxes, "keys");
pub(crate) const LARGER_AND_SMALLER_TEXT: ListedAs = listed(Group::Look, "larger, smaller text");
pub(crate) const SWITCH_THEME: ListedAs = listed(Group::Look, "switch the theme");
pub(crate) const FULLSCREEN: ListedAs = listed(Group::Look, "fullscreen");
const VISUAL_MODE: ListedAs = listed(Group::Other, "visual mode");
const CLEAR: ListedAs = listed(Group::Other, "clear");
const QUIT: ListedAs = listed(Group::Other, "quit");

const fn character(character: char) -> KeyPattern {
    KeyPattern::Exactly(Key::Character(character))
}

const fn control(character: char) -> KeyPattern {
    KeyPattern::Exactly(Key::Control(character))
}

pub(crate) static NORMAL_MODE_BINDINGS: [Binding; 32] = [
    Binding {
        keys: &[character('j')],
        runs: Runs::Command(Command::NextPage),
        listed_as: NEXT_AND_PREVIOUS_PAGE,
    },
    Binding {
        keys: &[character('k')],
        runs: Runs::Command(Command::PreviousPage),
        listed_as: NEXT_AND_PREVIOUS_PAGE,
    },
    Binding {
        keys: &[character('g'), character('g')],
        runs: Runs::Command(Command::Start),
        listed_as: BOOK_START_AND_END,
    },
    Binding {
        keys: &[character('G')],
        runs: Runs::Command(Command::End),
        listed_as: BOOK_START_AND_END,
    },
    Binding {
        keys: &[character(']'), character(']')],
        runs: Runs::Command(Command::NextChapter),
        listed_as: NEXT_AND_PREVIOUS_CHAPTER,
    },
    Binding {
        keys: &[character('['), character('[')],
        runs: Runs::Command(Command::PreviousChapter),
        listed_as: NEXT_AND_PREVIOUS_CHAPTER,
    },
    Binding {
        keys: &[character('%')],
        runs: Runs::PercentFromCount,
        listed_as: BOOK_PERCENT,
    },
    Binding {
        keys: &[character('l')],
        runs: Runs::Command(Command::NextTableColumn),
        listed_as: NEXT_AND_PREVIOUS_TABLE_COLUMN,
    },
    Binding {
        keys: &[character('h')],
        runs: Runs::Command(Command::PreviousTableColumn),
        listed_as: NEXT_AND_PREVIOUS_TABLE_COLUMN,
    },
    Binding {
        keys: &[character('/')],
        runs: Runs::Command(Command::OpenSearchBox),
        listed_as: SEARCH,
    },
    Binding {
        keys: &[character('n')],
        runs: Runs::Command(Command::NextMatch),
        listed_as: NEXT_AND_PREVIOUS_MATCH,
    },
    Binding {
        keys: &[character('N')],
        runs: Runs::Command(Command::PreviousMatch),
        listed_as: NEXT_AND_PREVIOUS_MATCH,
    },
    Binding {
        keys: &[character('f')],
        runs: Runs::Command(Command::ShowLinkLabels),
        listed_as: FOLLOW_LINK,
    },
    Binding {
        keys: &[control('o')],
        runs: Runs::Command(Command::Back),
        listed_as: BACK_AND_FORWARD,
    },
    Binding {
        keys: &[control('i')],
        runs: Runs::Command(Command::Forward),
        listed_as: BACK_AND_FORWARD,
    },
    Binding {
        keys: &[character('m'), KeyPattern::AnyMarkLetter],
        runs: Runs::CommandWithLetter(Command::SetMark),
        listed_as: SET_MARK,
    },
    Binding {
        keys: &[
            KeyPattern::Exactly(KEY_BEFORE_MARK_TO_JUMP_TO),
            KeyPattern::AnyMarkLetter,
        ],
        runs: Runs::CommandWithLetter(Command::JumpToMark),
        listed_as: JUMP_TO_MARK,
    },
    Binding {
        keys: &[character('\''), character('\'')],
        runs: Runs::Command(Command::Return),
        listed_as: BACK_TO_PLACE_BEFORE_JUMP,
    },
    Binding {
        keys: &[character('t')],
        runs: Runs::Command(Command::OpenContents),
        listed_as: TABLE_OF_CONTENTS,
    },
    Binding {
        keys: &[character('b')],
        runs: Runs::Command(Command::OpenRecentBooks),
        listed_as: RECENT_BOOKS,
    },
    Binding {
        keys: &[character('o')],
        runs: Runs::Command(Command::OpenFilePicker),
        listed_as: OPEN_BOOK,
    },
    Binding {
        keys: &[character('s')],
        runs: Runs::Command(Command::OpenSettingsBox),
        listed_as: SETTINGS,
    },
    Binding {
        keys: &[control('g')],
        runs: Runs::Command(Command::ShowPosition),
        listed_as: POSITION,
    },
    Binding {
        keys: &[character(':')],
        runs: Runs::Command(Command::OpenCommandBox),
        listed_as: COMMAND,
    },
    Binding {
        keys: &[character('?')],
        runs: Runs::Command(Command::OpenKeysBox),
        listed_as: KEYS,
    },
    Binding {
        keys: &[character('+')],
        runs: Runs::Command(Command::Larger),
        listed_as: LARGER_AND_SMALLER_TEXT,
    },
    Binding {
        keys: &[character('-')],
        runs: Runs::Command(Command::Smaller),
        listed_as: LARGER_AND_SMALLER_TEXT,
    },
    Binding {
        keys: &[control('r')],
        runs: Runs::Command(Command::SwitchTheme),
        listed_as: SWITCH_THEME,
    },
    Binding {
        keys: &[character('F')],
        runs: Runs::Command(Command::ToggleFullscreen),
        listed_as: FULLSCREEN,
    },
    Binding {
        keys: &[character('v')],
        runs: Runs::Command(Command::Visual),
        listed_as: VISUAL_MODE,
    },
    Binding {
        keys: &[KeyPattern::Exactly(Key::Escape)],
        runs: Runs::Command(Command::Clear),
        listed_as: CLEAR,
    },
    Binding {
        keys: &[character('q')],
        runs: Runs::Command(Command::Quit),
        listed_as: QUIT,
    },
];

impl KeyPattern {
    fn fits(self, key: Key) -> bool {
        match self {
            KeyPattern::Exactly(expected) => expected == key,
            KeyPattern::AnyMarkLetter => mark_letter(key).is_some(),
        }
    }
}

fn mark_letter(key: Key) -> Option<MarkLetter> {
    match key {
        Key::Character(character) => MarkLetter::of(character),
        Key::Control(_) | Key::Enter | Key::Tab | Key::Backspace | Key::Escape => None,
    }
}

impl pending_keys::Binding for Binding {
    type Action = Command;

    fn key_count(&self) -> usize {
        self.keys.len()
    }

    fn starts_with(&self, keys: &[Key]) -> bool {
        keys.len() <= self.keys.len()
            && self
                .keys
                .iter()
                .zip(keys)
                .all(|(pattern, key)| pattern.fits(*key))
    }

    fn action(&self, keys: &[Key], count: Option<usize>) -> Option<Command> {
        match &self.runs {
            Runs::Command(command) => Some(command.clone()),
            Runs::CommandWithLetter(command_with) => keys
                .iter()
                .zip(self.keys)
                .find(|(_, pattern)| matches!(pattern, KeyPattern::AnyMarkLetter))
                .and_then(|(key, _)| mark_letter(*key))
                .map(command_with),
            Runs::PercentFromCount => count.and_then(Percent::of).map(Command::Percent),
        }
    }
}

impl Binding {
    fn listed(&self) -> ListedBinding {
        let mut square_text = String::new();
        if matches!(self.runs, Runs::PercentFromCount) {
            square_text.push(COUNT_SIGN);
        }
        let mut is_followed_by_mark_letter = false;
        for pattern in self.keys {
            match pattern {
                KeyPattern::Exactly(key) => square_text.push_str(&name_of(*key)),
                KeyPattern::AnyMarkLetter => is_followed_by_mark_letter = true,
            }
        }
        ListedBinding {
            keys: BindingKeys {
                square_text,
                is_followed_by_mark_letter,
            },
            listed_as: self.listed_as,
        }
    }
}

pub(crate) fn listed_normal_mode_bindings() -> impl Iterator<Item = ListedBinding> {
    NORMAL_MODE_BINDINGS.iter().map(Binding::listed)
}

pub(crate) fn names_starting_with(typed_name: &str) -> impl Iterator<Item = &'static str> {
    COMMANDS_IN_ALPHABETICAL_ORDER
        .iter()
        .map(|named| named.name)
        .filter(move |name| name.starts_with(typed_name))
}

pub(crate) fn command_named(name: &str) -> Option<&'static Takes> {
    COMMANDS_IN_ALPHABETICAL_ORDER
        .iter()
        .find(|named| named.name == name)
        .map(|named| &named.takes)
}

impl Session {
    pub(crate) fn press_in_command_mode(&mut self, key: Key) -> WindowRequests {
        match self.command_box.press(key) {
            Some((command, typed)) => self.run_or_show_mistake(command, None, typed),
            None => WindowRequests::default(),
        }
    }

    pub(crate) fn run_or_show_mistake(
        &mut self,
        command: Command,
        count: Option<usize>,
        typed: String,
    ) -> WindowRequests {
        let done = self.run(command, count, &typed);
        self.requests_or_shown_mistake(done, typed)
    }

    pub(crate) fn requests_or_shown_mistake(
        &mut self,
        done: Result<WindowRequests, &'static str>,
        typed: String,
    ) -> WindowRequests {
        done.unwrap_or_else(|reason| {
            self.command_box
                .show_error(reason, Some(typed).filter(|typed| !typed.is_empty()));
            WindowRequests::default()
        })
    }

    fn run(
        &mut self,
        command: Command,
        count: Option<usize>,
        typed: &str,
    ) -> Result<WindowRequests, &'static str> {
        let repeats = count.unwrap_or(1);
        Ok(match command {
            Command::NextPage => self.turn(Direction::Forward, PageCount(repeats)),
            Command::PreviousPage => self.turn(Direction::Back, PageCount(repeats)),
            Command::NextTableColumn => {
                self.scroll_wide_tables(&Scroll::ToTableColumnAtRight { times: repeats })
            }
            Command::PreviousTableColumn => {
                self.scroll_wide_tables(&Scroll::ToTableColumnAtLeft { times: repeats })
            }
            Command::Start | Command::End if count.is_some() => WindowRequests::default(),
            Command::Start => self.jump_to_start_of(ChapterIndex(0)),
            Command::End => self.jump_to_book_end(),
            Command::NextChapter => {
                self.jump_to_another_chapter(Direction::Forward, ChapterCount(repeats))
            }
            Command::PreviousChapter => {
                self.jump_to_another_chapter(Direction::Back, ChapterCount(repeats))
            }
            Command::Percent(percent) => self.jump_to_percent(percent),
            Command::Back => self.go_through_jump_list(JumpList::go_back, StepCount(repeats)),
            Command::Forward => self.go_through_jump_list(JumpList::go_forward, StepCount(repeats)),
            Command::Return => self.return_to_place_before_last_jump(),
            Command::SetMark(letter) => {
                if let Some(open_book) = &mut self.open_book {
                    open_book.marks.insert(letter, open_book.place);
                }
                WindowRequests::default()
            }
            Command::JumpToMark(letter) => self.jump_to_mark(letter)?,
            Command::DeleteMarks(letters) => {
                if let Some(open_book) = &mut self.open_book {
                    open_book
                        .marks
                        .retain(|letter, _| !letters.contains(*letter));
                }
                WindowRequests::default()
            }
            Command::OpenContents => {
                self.open_contents_box();
                WindowRequests::default()
            }
            Command::OpenRecentBooks => {
                self.open_recent_books();
                WindowRequests::default()
            }
            Command::OpenFilePicker => {
                self.open_file_picker();
                WindowRequests::default()
            }
            Command::OpenSettingsBox => {
                self.open_settings_box();
                WindowRequests::default()
            }
            Command::OpenKeysBox => {
                self.open_keys_box();
                WindowRequests::default()
            }
            Command::Clear => {
                if let Some(open_book) = &mut self.open_book
                    && let Some(search) = &mut open_book.search
                {
                    search.remove_highlights();
                }
                WindowRequests::default()
            }
            Command::Open(typed_path) => self.open_typed_path(&typed_path)?,
            Command::ShowLinkLabels => {
                self.show_link_labels();
                WindowRequests::default()
            }
            Command::ShowPosition => {
                self.boxes.show_position_box();
                WindowRequests::default()
            }
            Command::Larger => self.step_setting(
                Setting::TextSize,
                search::Step {
                    direction: Direction::Forward,
                    count: StepCount(1),
                },
            ),
            Command::Smaller => self.step_setting(
                Setting::TextSize,
                search::Step {
                    direction: Direction::Back,
                    count: StepCount(1),
                },
            ),
            Command::SwitchTheme => self.switch_theme(),
            Command::ToggleFullscreen => WindowRequests {
                should_toggle_fullscreen: true,
                ..WindowRequests::default()
            },
            Command::Reload => self.reload_config_file(),
            Command::Visual => {
                self.enter_visual_mode();
                WindowRequests::default()
            }
            Command::OpenCommandBox => {
                self.command_box.open(Sign::Command);
                WindowRequests::default()
            }
            Command::OpenSearchBox => {
                self.command_box.open(Sign::Search);
                WindowRequests::default()
            }
            Command::Search(text) => self.start_search(&text, typed),
            Command::NextMatch => self.step_through_matches(search::Step {
                direction: Direction::Forward,
                count: StepCount(repeats),
            }),
            Command::PreviousMatch => self.step_through_matches(search::Step {
                direction: Direction::Back,
                count: StepCount(repeats),
            }),
            Command::Quit => WindowRequests {
                should_quit: true,
                ..WindowRequests::default()
            },
        })
    }

    fn switch_theme(&mut self) -> WindowRequests {
        self.config.change(|settings| {
            settings.theme = match settings.theme {
                Theme::Dark => Theme::Light,
                Theme::Light => Theme::Dark,
            };
        });
        WindowRequests::default()
    }
}

#[cfg(test)]
mod tests;
