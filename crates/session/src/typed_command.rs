use crate::command::{Command, Takes, command_named, names_starting_with};

const SIGN_OF_A_COMMAND: char = ':';
const SIGN_OF_A_SEARCH: char = '/';
const WORDS_FOR_NO_SUCH_COMMAND: &str = "no such command";
const WORDS_FOR_A_COMMAND_THAT_TAKES_NO_ARGUMENT: &str = "the command takes no argument";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Sign {
    Command,
    Search,
}

pub(crate) struct TypedCommand {
    sign: Sign,
    text_after_its_sign: String,
    presses_of_tab: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Meaning {
    Nothing,
    Command(Command),
    Mistake(&'static str),
}

impl TypedCommand {
    pub(crate) fn new(sign: Sign) -> TypedCommand {
        TypedCommand {
            sign,
            text_after_its_sign: String::from(match sign {
                Sign::Command => SIGN_OF_A_COMMAND,
                Sign::Search => SIGN_OF_A_SEARCH,
            }),
            presses_of_tab: 0,
        }
    }

    pub(crate) fn text(&self) -> &str {
        &self.text_after_its_sign
    }

    pub(crate) fn into_text(self) -> String {
        self.text_after_its_sign
    }

    pub(crate) fn has_only_its_sign(&self) -> bool {
        self.typed().is_empty()
    }

    pub(crate) fn type_character(&mut self, character: char) {
        self.text_after_its_sign.push(character);
        self.presses_of_tab = 0;
    }

    pub(crate) fn delete_last_character(&mut self) {
        if !self.has_only_its_sign() {
            self.text_after_its_sign.pop();
        }
        self.presses_of_tab = 0;
    }

    pub(crate) fn walk_to_the_next_match(&mut self) {
        self.presses_of_tab += 1;
    }

    pub(crate) fn rest_of_the_name(&self) -> &'static str {
        self.matching_name()
            .map_or("", |name| &name[self.typed().len()..])
    }

    pub(crate) fn meaning(&self) -> Meaning {
        if self.sign == Sign::Search {
            return match self.typed() {
                "" => Meaning::Nothing,
                text => Meaning::Command(Command::Search(text.to_string())),
            };
        }
        let (name, argument) = match self.typed().split_once(char::is_whitespace) {
            Some((name, argument)) => (name, argument.trim()),
            None => (self.matching_name().unwrap_or(self.typed()), ""),
        };
        if name.is_empty() && argument.is_empty() {
            return Meaning::Nothing;
        }
        match command_named(name) {
            None => Meaning::Mistake(WORDS_FOR_NO_SUCH_COMMAND),
            Some(Takes::NoArgument(_)) if !argument.is_empty() => {
                Meaning::Mistake(WORDS_FOR_A_COMMAND_THAT_TAKES_NO_ARGUMENT)
            }
            Some(Takes::NoArgument(command)) => Meaning::Command(command.clone()),
            Some(Takes::Argument(command_with)) => match command_with(argument) {
                Ok(command) => Meaning::Command(command),
                Err(reason) => Meaning::Mistake(reason),
            },
        }
    }

    fn typed(&self) -> &str {
        let sign_length = self
            .text_after_its_sign
            .chars()
            .next()
            .map_or(0, char::len_utf8);
        &self.text_after_its_sign[sign_length..]
    }

    fn matching_name(&self) -> Option<&'static str> {
        let typed = self.typed();
        if self.sign == Sign::Search || typed.contains(char::is_whitespace) {
            return None;
        }
        let matches_to_pass = if typed.is_empty() {
            self.presses_of_tab.checked_sub(1)?
        } else {
            self.presses_of_tab
        };
        let match_count = names_starting_with(typed).count();
        if match_count == 0 {
            return None;
        }
        names_starting_with(typed).nth(matches_to_pass % match_count)
    }
}
