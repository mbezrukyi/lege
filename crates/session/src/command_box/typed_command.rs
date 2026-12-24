use super::Sign;
use crate::command::{Command, Takes, command_named, names_starting_with};

const COMMAND_SIGN: char = ':';
const SEARCH_SIGN: char = '/';
const WORDS_FOR_NO_SUCH_COMMAND: &str = "no such command";
const WORDS_FOR_UNEXPECTED_ARGUMENT: &str = "the command takes no argument";

#[derive(Debug)]
pub(crate) struct TypedCommand {
    sign: Sign,
    typed: String,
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
            typed: String::new(),
            tab_presses: 0,
        }
    }

    pub(crate) fn text_with_sign(&self) -> String {
        let sign = match self.sign {
            Sign::Command => COMMAND_SIGN,
            Sign::Search => SEARCH_SIGN,
        };
        format!("{sign}{}", self.typed)
    }

    pub(crate) fn has_only_its_sign(&self) -> bool {
        self.typed.is_empty()
    }

    pub(crate) fn type_character(&mut self, character: char) {
        self.typed.push(character);
        self.tab_presses = 0;
    }

    pub(crate) fn delete_last_character(&mut self) {
        self.typed.pop();
        self.tab_presses = 0;
    }

    pub(crate) fn move_to_next_completion(&mut self) {
        self.tab_presses += 1;
    }

    pub(crate) fn completion(&self) -> &'static str {
        self.completed_name()
            .map_or("", |name| &name[self.typed.len()..])
    }

    pub(crate) fn meaning(&self) -> Meaning {
        if self.sign == Sign::Search {
            return match self.typed.as_str() {
                "" => Meaning::Nothing,
                text => Meaning::Command(Command::Search(text.to_string())),
            };
        }
        let (name, argument) = match self.typed.split_once(char::is_whitespace) {
            Some((name, argument)) => (name, argument.trim()),
            None => (self.completed_name().unwrap_or(&self.typed), ""),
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

    fn completed_name(&self) -> Option<&'static str> {
        if self.sign == Sign::Search || self.typed.contains(char::is_whitespace) {
            return None;
        }
        let names_to_pass = if self.typed.is_empty() {
            self.tab_presses.checked_sub(1)?
        } else {
            self.tab_presses
        };
        let name_count = names_starting_with(&self.typed).count();
        if name_count == 0 {
            return None;
        }
        names_starting_with(&self.typed).nth(names_to_pass % name_count)
    }
}
