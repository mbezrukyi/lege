use super::Sign;
use crate::command::{Command, Takes, command_named, names_starting_with};

const COMMAND_SIGN: char = ':';
const SEARCH_SIGN: char = '/';
const WORDS_FOR_NO_SUCH_COMMAND: &str = "no such command";
const WORDS_FOR_UNEXPECTED_ARGUMENT: &str = "the command takes no argument";

#[derive(Debug)]
pub(crate) struct TypedCommand {
    sign: Sign,
    text_with_sign: String,
    tab_presses: usize,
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
            text_with_sign: String::from(match sign {
                Sign::Command => COMMAND_SIGN,
                Sign::Search => SEARCH_SIGN,
            }),
            tab_presses: 0,
        }
    }

    pub(crate) fn text(&self) -> &str {
        &self.text_with_sign
    }

    pub(crate) fn into_text(self) -> String {
        self.text_with_sign
    }

    pub(crate) fn has_only_its_sign(&self) -> bool {
        self.typed().is_empty()
    }

    pub(crate) fn type_character(&mut self, character: char) {
        self.text_with_sign.push(character);
        self.tab_presses = 0;
    }

    pub(crate) fn delete_last_character(&mut self) {
        if !self.has_only_its_sign() {
            self.text_with_sign.pop();
        }
        self.tab_presses = 0;
    }

    pub(crate) fn move_to_next_completion(&mut self) {
        self.tab_presses += 1;
    }

    pub(crate) fn completion(&self) -> &'static str {
        self.completed_name()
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
            None => (self.completed_name().unwrap_or(self.typed()), ""),
        };
        if name.is_empty() && argument.is_empty() {
            return Meaning::Nothing;
        }
        match command_named(name) {
            None => Meaning::Mistake(WORDS_FOR_NO_SUCH_COMMAND),
            Some(Takes::NoArgument(_)) if !argument.is_empty() => {
                Meaning::Mistake(WORDS_FOR_UNEXPECTED_ARGUMENT)
            }
            Some(Takes::NoArgument(command)) => Meaning::Command(command.clone()),
            Some(Takes::Argument(command_with)) => match command_with(argument) {
                Ok(command) => Meaning::Command(command),
                Err(reason) => Meaning::Mistake(reason),
            },
        }
    }

    fn typed(&self) -> &str {
        let sign_length = self.text_with_sign.chars().next().map_or(0, char::len_utf8);
        &self.text_with_sign[sign_length..]
    }

    fn completed_name(&self) -> Option<&'static str> {
        let typed = self.typed();
        if self.sign == Sign::Search || typed.contains(char::is_whitespace) {
            return None;
        }
        let names_to_pass = if typed.is_empty() {
            self.tab_presses.checked_sub(1)?
        } else {
            self.tab_presses
        };
        let name_count = names_starting_with(typed).count();
        if name_count == 0 {
            return None;
        }
        names_starting_with(typed).nth(names_to_pass % name_count)
    }
}
