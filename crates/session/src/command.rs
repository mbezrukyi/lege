use crate::Key;
use crate::chapter_lengths::Percent;
use crate::mark::{MarkLetter, SetOfMarkLetters};

const WORDS_FOR_A_WRONG_PERCENT: &str = "a percent is a number from 0 to 100";
const WORDS_FOR_A_WRONG_MARK: &str = "a mark is a letter from a to z";
const WORDS_FOR_A_SEARCH_WITH_NO_TEXT: &str = "a search needs its text";
pub(crate) const KEY_BEFORE_THE_MARK_TO_JUMP_TO: Key = Key::Character('\'');

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Command {
    Back,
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
    OpenRecentBooks,
    Percent(Percent),
    PreviousChapter,
    PreviousMatch,
    PreviousPage,
    Quit,
    Return,
    Search(String),
    SetMark(MarkLetter),
    ShowLinkLabels,
    ShowPosition,
    Smaller,
    Start,
    SwitchTheme,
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

pub(crate) static COMMANDS_IN_ALPHABETICAL_ORDER: [NamedCommand; 26] = [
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
        name: "jump",
        takes: Takes::Argument(jump_to_mark),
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

struct Binding {
    keys: &'static [KeyOfBinding],
    runs: Runs,
}

const fn character(character: char) -> KeyOfBinding {
    KeyOfBinding::Exactly(Key::Character(character))
}

const fn control(character: char) -> KeyOfBinding {
    KeyOfBinding::Exactly(Key::Control(character))
}

static BINDINGS_OF_NORMAL_MODE: [Binding; 26] = [
    Binding {
        keys: &[character('j')],
        runs: Runs::Command(Command::NextPage),
    },
    Binding {
        keys: &[character('k')],
        runs: Runs::Command(Command::PreviousPage),
    },
    Binding {
        keys: &[character('g'), character('g')],
        runs: Runs::Command(Command::Start),
    },
    Binding {
        keys: &[character('G')],
        runs: Runs::Command(Command::End),
    },
    Binding {
        keys: &[character(']'), character(']')],
        runs: Runs::Command(Command::NextChapter),
    },
    Binding {
        keys: &[character('['), character('[')],
        runs: Runs::Command(Command::PreviousChapter),
    },
    Binding {
        keys: &[character('%')],
        runs: Runs::PercentOfTheCount,
    },
    Binding {
        keys: &[character('/')],
        runs: Runs::Command(Command::OpenSearchBox),
    },
    Binding {
        keys: &[character('n')],
        runs: Runs::Command(Command::NextMatch),
    },
    Binding {
        keys: &[character('N')],
        runs: Runs::Command(Command::PreviousMatch),
    },
    Binding {
        keys: &[character('f')],
        runs: Runs::Command(Command::ShowLinkLabels),
    },
    Binding {
        keys: &[control('o')],
        runs: Runs::Command(Command::Back),
    },
    Binding {
        keys: &[control('i')],
        runs: Runs::Command(Command::Forward),
    },
    Binding {
        keys: &[character('m'), KeyOfBinding::LetterOfAMark],
        runs: Runs::CommandOfTheLetter(Command::SetMark),
    },
    Binding {
        keys: &[
            KeyOfBinding::Exactly(KEY_BEFORE_THE_MARK_TO_JUMP_TO),
            KeyOfBinding::LetterOfAMark,
        ],
        runs: Runs::CommandOfTheLetter(Command::JumpToMark),
    },
    Binding {
        keys: &[character('\''), character('\'')],
        runs: Runs::Command(Command::Return),
    },
    Binding {
        keys: &[character('t')],
        runs: Runs::Command(Command::OpenContents),
    },
    Binding {
        keys: &[character('b')],
        runs: Runs::Command(Command::OpenRecentBooks),
    },
    Binding {
        keys: &[character('o')],
        runs: Runs::Command(Command::OpenFilePicker),
    },
    Binding {
        keys: &[control('g')],
        runs: Runs::Command(Command::ShowPosition),
    },
    Binding {
        keys: &[character(':')],
        runs: Runs::Command(Command::OpenCommandBox),
    },
    Binding {
        keys: &[character('+')],
        runs: Runs::Command(Command::Larger),
    },
    Binding {
        keys: &[character('-')],
        runs: Runs::Command(Command::Smaller),
    },
    Binding {
        keys: &[control('r')],
        runs: Runs::Command(Command::SwitchTheme),
    },
    Binding {
        keys: &[character('v')],
        runs: Runs::Command(Command::Visual),
    },
    Binding {
        keys: &[character('q')],
        runs: Runs::Command(Command::Quit),
    },
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Bound {
    Command(Command),
    MoreKeysToCome,
    Nothing,
}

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

impl Binding {
    fn starts_with(&self, keys: &[Key]) -> bool {
        keys.len() <= self.keys.len()
            && self
                .keys
                .iter()
                .zip(keys)
                .all(|(key_of_binding, key)| key_of_binding.fits(*key))
    }

    fn command(&self, keys: &[Key], count: Option<usize>) -> Option<Command> {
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

pub(crate) fn bound_in_normal_mode(keys: &[Key], count: Option<usize>) -> Bound {
    let mut bound = Bound::Nothing;
    for binding in &BINDINGS_OF_NORMAL_MODE {
        if !binding.starts_with(keys) {
            continue;
        }
        if binding.keys.len() == keys.len() {
            return binding
                .command(keys, count)
                .map_or(Bound::Nothing, Bound::Command);
        }
        bound = Bound::MoreKeysToCome;
    }
    bound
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
