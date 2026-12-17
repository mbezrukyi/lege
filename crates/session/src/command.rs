use content::ChapterIndex;
use laid_out_book::{ChapterCount, Direction, PageCount};

use crate::chapter_lengths::Percent;
use crate::command_box::Sign;
use crate::jump_list::{JumpList, StepCount};
use crate::keys_box::{Group, KeysOfABinding, ListedAs, ListedBinding, name_of};
use crate::laying_out::TEXT_SIZE_STEP;
use crate::mark::{MarkLetter, SetOfMarkLetters};
use crate::{Key, RequestsToTheWindow, Session, Theme, pending_keys, search};

const WORDS_FOR_A_WRONG_PERCENT: &str = "a percent is a number from 0 to 100";
const WORDS_FOR_A_WRONG_MARK: &str = "a mark is a letter from a to z";
const WORDS_FOR_A_SEARCH_WITH_NO_TEXT: &str = "a search needs its text";
pub(crate) const KEY_BEFORE_THE_MARK_TO_JUMP_TO: Key = Key::Character('\'');

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Command {
    Back,
    Clear,
    DeleteMarks(SetOfMarkLetters),
    End,
    Forward,
    JumpToMark(MarkLetter),
    Larger,
    NextChapter,
    NextMatch,
    NextPage,
    Open(String),
    OpenContents,
    OpenFilePicker,
    OpenKeysBox,
    OpenRecentBooks,
    Percent(Percent),
    PreviousChapter,
    PreviousMatch,
    PreviousPage,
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

pub(crate) static COMMANDS_IN_ALPHABETICAL_ORDER: [NamedCommand; 29] = [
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
        .ok_or(WORDS_FOR_A_WRONG_PERCENT)
}

fn search(argument: &str) -> Result<Command, &'static str> {
    if argument.is_empty() {
        return Err(WORDS_FOR_A_SEARCH_WITH_NO_TEXT);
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
        .ok_or(WORDS_FOR_A_WRONG_MARK)
}

fn jump_to_mark(argument: &str) -> Result<Command, &'static str> {
    MarkLetter::only_character_of(argument)
        .map(Command::JumpToMark)
        .ok_or(WORDS_FOR_A_WRONG_MARK)
}

fn delete_marks(argument: &str) -> Result<Command, &'static str> {
    let mut letters = SetOfMarkLetters::default();
    for character in argument
        .chars()
        .filter(|character| !character.is_whitespace())
    {
        letters.insert(MarkLetter::of(character).ok_or(WORDS_FOR_A_WRONG_MARK)?);
    }
    if letters.is_empty() {
        return Err(WORDS_FOR_A_WRONG_MARK);
    }
    Ok(Command::DeleteMarks(letters))
}

#[derive(Clone, Copy)]
enum KeyOfBinding {
    Exactly(Key),
    LetterOfAMark,
}

enum Runs {
    Command(Command),
    CommandOfTheLetter(fn(MarkLetter) -> Command),
    PercentOfTheCount,
}

pub(crate) struct Binding {
    keys: &'static [KeyOfBinding],
    runs: Runs,
    listed_as: ListedAs,
}

const fn listed(group: Group, what_the_keys_do: &'static str) -> ListedAs {
    ListedAs {
        group,
        what_the_keys_do,
    }
}

pub(crate) const SIGN_OF_A_COUNT: char = 'N';
const NEXT_AND_PREVIOUS_PAGE: ListedAs = listed(Group::Pages, "next, previous page");
pub(crate) const START_AND_END_OF_THE_BOOK: ListedAs =
    listed(Group::Pages, "start, end of the book");
pub(crate) const NEXT_AND_PREVIOUS_CHAPTER: ListedAs =
    listed(Group::Pages, "next, previous chapter");
pub(crate) const PERCENT_OF_THE_BOOK: ListedAs = listed(Group::Pages, "percent of the book");
const SEARCH: ListedAs = listed(Group::Search, "search");
const NEXT_AND_PREVIOUS_MATCH: ListedAs = listed(Group::Search, "next, previous match");
const FOLLOW_A_LINK: ListedAs = listed(Group::Jumps, "follow a link");
const BACK_AND_FORWARD: ListedAs = listed(Group::Jumps, "back, forward");
const SET_A_MARK: ListedAs = listed(Group::Jumps, "set a mark");
const JUMP_TO_A_MARK: ListedAs = listed(Group::Jumps, "jump to a mark");
const BACK_TO_THE_PLACE_BEFORE_THE_JUMP: ListedAs =
    listed(Group::Jumps, "back to the place before the jump");
const TABLE_OF_CONTENTS: ListedAs = listed(Group::Boxes, "table of contents");
const RECENT_BOOKS: ListedAs = listed(Group::Boxes, "recent books");
const OPEN_BOOK: ListedAs = listed(Group::Boxes, "open a book");
pub(crate) const POSITION: ListedAs = listed(Group::Boxes, "position");
const COMMAND: ListedAs = listed(Group::Boxes, "command");
const KEYS: ListedAs = listed(Group::Boxes, "keys");
pub(crate) const LARGER_AND_SMALLER_TEXT: ListedAs = listed(Group::Look, "larger, smaller text");
pub(crate) const SWITCH_THE_THEME: ListedAs = listed(Group::Look, "switch the theme");
pub(crate) const FULLSCREEN: ListedAs = listed(Group::Look, "fullscreen");
const VISUAL_MODE: ListedAs = listed(Group::Other, "visual mode");
const CLEAR: ListedAs = listed(Group::Other, "clear");
const QUIT: ListedAs = listed(Group::Other, "quit");

const fn character(character: char) -> KeyOfBinding {
    KeyOfBinding::Exactly(Key::Character(character))
}

const fn control(character: char) -> KeyOfBinding {
    KeyOfBinding::Exactly(Key::Control(character))
}

pub(crate) static BINDINGS_OF_NORMAL_MODE: [Binding; 29] = [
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
        listed_as: START_AND_END_OF_THE_BOOK,
    },
    Binding {
        keys: &[character('G')],
        runs: Runs::Command(Command::End),
        listed_as: START_AND_END_OF_THE_BOOK,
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
        runs: Runs::PercentOfTheCount,
        listed_as: PERCENT_OF_THE_BOOK,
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
        listed_as: FOLLOW_A_LINK,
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
        keys: &[character('m'), KeyOfBinding::LetterOfAMark],
        runs: Runs::CommandOfTheLetter(Command::SetMark),
        listed_as: SET_A_MARK,
    },
    Binding {
        keys: &[
            KeyOfBinding::Exactly(KEY_BEFORE_THE_MARK_TO_JUMP_TO),
            KeyOfBinding::LetterOfAMark,
        ],
        runs: Runs::CommandOfTheLetter(Command::JumpToMark),
        listed_as: JUMP_TO_A_MARK,
    },
    Binding {
        keys: &[character('\''), character('\'')],
        runs: Runs::Command(Command::Return),
        listed_as: BACK_TO_THE_PLACE_BEFORE_THE_JUMP,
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
        listed_as: SWITCH_THE_THEME,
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
        keys: &[KeyOfBinding::Exactly(Key::Escape)],
        runs: Runs::Command(Command::Clear),
        listed_as: CLEAR,
    },
    Binding {
        keys: &[character('q')],
        runs: Runs::Command(Command::Quit),
        listed_as: QUIT,
    },
];

impl KeyOfBinding {
    fn fits(self, key: Key) -> bool {
        match self {
            KeyOfBinding::Exactly(key_of_binding) => key_of_binding == key,
            KeyOfBinding::LetterOfAMark => letter_of_a_mark(key).is_some(),
        }
    }
}

fn letter_of_a_mark(key: Key) -> Option<MarkLetter> {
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
                .all(|(key_of_binding, key)| key_of_binding.fits(*key))
    }

    fn action(&self, keys: &[Key], count: Option<usize>) -> Option<Command> {
        match &self.runs {
            Runs::Command(command) => Some(command.clone()),
            Runs::CommandOfTheLetter(command_of) => keys
                .iter()
                .zip(self.keys)
                .find(|(_, key_of_binding)| matches!(key_of_binding, KeyOfBinding::LetterOfAMark))
                .and_then(|(key, _)| letter_of_a_mark(*key))
                .map(command_of),
            Runs::PercentOfTheCount => count.and_then(Percent::of).map(Command::Percent),
        }
    }
}

impl Binding {
    fn listed(&self) -> ListedBinding {
        let mut in_the_square = String::new();
        if matches!(self.runs, Runs::PercentOfTheCount) {
            in_the_square.push(SIGN_OF_A_COUNT);
        }
        let mut is_followed_by_the_letter_of_a_mark = false;
        for key_of_binding in self.keys {
            match key_of_binding {
                KeyOfBinding::Exactly(key) => in_the_square.push_str(&name_of(*key)),
                KeyOfBinding::LetterOfAMark => is_followed_by_the_letter_of_a_mark = true,
            }
        }
        ListedBinding {
            keys: KeysOfABinding {
                in_the_square,
                is_followed_by_the_letter_of_a_mark,
            },
            listed_as: self.listed_as,
        }
    }
}

pub(crate) fn listed_bindings_of_normal_mode() -> impl Iterator<Item = ListedBinding> {
    BINDINGS_OF_NORMAL_MODE.iter().map(Binding::listed)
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
    pub(crate) fn press_in_command_mode(&mut self, key: Key) -> RequestsToTheWindow {
        match self.command_box.press(key) {
            Some((command, typed)) => self.run_or_show_the_mistake(command, None, typed),
            None => RequestsToTheWindow::default(),
        }
    }

    pub(crate) fn run_or_show_the_mistake(
        &mut self,
        command: Command,
        count: Option<usize>,
        typed: String,
    ) -> RequestsToTheWindow {
        let done = self.run(command, count, &typed);
        self.requests_or_shown_mistake(done, typed)
    }

    pub(crate) fn requests_or_shown_mistake(
        &mut self,
        done: Result<RequestsToTheWindow, &'static str>,
        typed: String,
    ) -> RequestsToTheWindow {
        done.unwrap_or_else(|reason| {
            self.command_box
                .show_error(reason, Some(typed).filter(|typed| !typed.is_empty()));
            RequestsToTheWindow::default()
        })
    }

    fn run(
        &mut self,
        command: Command,
        count: Option<usize>,
        typed: &str,
    ) -> Result<RequestsToTheWindow, &'static str> {
        let repeats = count.unwrap_or(1);
        Ok(match command {
            Command::NextPage => self.turn(Direction::Forward, PageCount(repeats)),
            Command::PreviousPage => self.turn(Direction::Back, PageCount(repeats)),
            Command::Start | Command::End if count.is_some() => RequestsToTheWindow::default(),
            Command::Start => self.jump_to_the_start_of(ChapterIndex(0)),
            Command::End => self.jump_to_the_end_of_the_book(),
            Command::NextChapter => {
                self.jump_to_another_chapter(Direction::Forward, ChapterCount(repeats))
            }
            Command::PreviousChapter => {
                self.jump_to_another_chapter(Direction::Back, ChapterCount(repeats))
            }
            Command::Percent(percent) => self.jump_to_percent(percent),
            Command::Back => self.go_through_the_jump_list(JumpList::go_back, StepCount(repeats)),
            Command::Forward => {
                self.go_through_the_jump_list(JumpList::go_forward, StepCount(repeats))
            }
            Command::Return => self.return_to_place_before_last_jump(),
            Command::SetMark(letter) => {
                if let Some(open_book) = &mut self.open_book {
                    open_book.marks.insert(letter, open_book.place);
                }
                RequestsToTheWindow::default()
            }
            Command::JumpToMark(letter) => self.jump_to_mark(letter)?,
            Command::DeleteMarks(letters) => {
                if let Some(open_book) = &mut self.open_book {
                    open_book
                        .marks
                        .retain(|letter, _| !letters.contains(*letter));
                }
                RequestsToTheWindow::default()
            }
            Command::OpenContents => {
                self.open_contents_box();
                RequestsToTheWindow::default()
            }
            Command::OpenRecentBooks => {
                self.open_recent_books();
                RequestsToTheWindow::default()
            }
            Command::OpenFilePicker => {
                self.open_file_picker();
                RequestsToTheWindow::default()
            }
            Command::OpenKeysBox => {
                self.open_keys_box();
                RequestsToTheWindow::default()
            }
            Command::Clear => {
                if let Some(open_book) = &mut self.open_book
                    && let Some(search) = &mut open_book.search
                {
                    search.unmark();
                }
                RequestsToTheWindow::default()
            }
            Command::Open(typed_path) => self.open_the_typed_path(&typed_path)?,
            Command::ShowLinkLabels => {
                self.show_link_labels();
                RequestsToTheWindow::default()
            }
            Command::ShowPosition => {
                self.boxes.show_position_box();
                RequestsToTheWindow::default()
            }
            Command::Larger => self.change_text_size(self.text_size + TEXT_SIZE_STEP),
            Command::Smaller => self.change_text_size(self.text_size - TEXT_SIZE_STEP),
            Command::SwitchTheme => self.switch_theme(),
            Command::ToggleFullscreen => RequestsToTheWindow {
                should_toggle_fullscreen: true,
                ..RequestsToTheWindow::default()
            },
            Command::Reload => self.reload_the_config_file(),
            Command::Visual => {
                self.enter_visual_mode();
                RequestsToTheWindow::default()
            }
            Command::OpenCommandBox => {
                self.command_box.open(Sign::Command);
                RequestsToTheWindow::default()
            }
            Command::OpenSearchBox => {
                self.command_box.open(Sign::Search);
                RequestsToTheWindow::default()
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
            Command::Quit => RequestsToTheWindow {
                should_quit: true,
                ..RequestsToTheWindow::default()
            },
        })
    }

    fn switch_theme(&mut self) -> RequestsToTheWindow {
        self.theme = match self.theme {
            Theme::Dark => Theme::Light,
            Theme::Light => Theme::Dark,
        };
        RequestsToTheWindow::default()
    }
}

#[cfg(test)]
mod tests;
