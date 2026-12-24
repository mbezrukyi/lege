mod typed_command;

use crate::Key;
use crate::command::Command;
use typed_command::{Meaning, TypedCommand};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Sign {
    Command,
    Search,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum View {
    Command {
        typed: String,
        completion: &'static str,
    },
    Error {
        typed: Option<String>,
        reason: String,
    },
    Message {
        words: &'static str,
    },
    Match {
        typed: String,
        number: usize,
        count: usize,
    },
}

#[derive(Debug, Default)]
pub(crate) struct CommandBox {
    typed_command: Option<TypedCommand>,
    shown: Option<View>,
}

impl CommandBox {
    pub(crate) fn open(&mut self, sign: Sign) {
        self.typed_command = Some(TypedCommand::new(sign));
    }

    pub(crate) fn is_taking_text(&self) -> bool {
        self.typed_command.is_some()
    }

    pub(crate) fn press(&mut self, key: Key) -> Option<(Command, String)> {
        let mut typed_command = self.typed_command.take()?;
        match key {
            Key::Escape => return None,
            Key::Enter => return self.enter(typed_command),
            Key::Backspace if typed_command.has_only_its_sign() => return None,
            Key::Backspace => typed_command.delete_last_character(),
            Key::Character(character) => typed_command.type_character(character),
            Key::Tab => typed_command.move_to_next_completion(),
            Key::Control(_) => {}
        }
        self.typed_command = Some(typed_command);
        None
    }

    fn enter(&mut self, typed_command: TypedCommand) -> Option<(Command, String)> {
        match typed_command.meaning() {
            Meaning::Nothing => None,
            Meaning::Command(command) => Some((command, typed_command.text_with_sign())),
            Meaning::Mistake(reason) => {
                self.show_error(reason, Some(typed_command.text_with_sign()));
                None
            }
        }
    }

    pub(crate) fn show_error(&mut self, reason: impl Into<String>, typed: Option<String>) {
        self.shown = Some(View::Error {
            typed,
            reason: reason.into(),
        });
    }

    pub(crate) fn show_message(&mut self, words: &'static str) {
        self.shown = Some(View::Message { words });
    }

    pub(crate) fn show_match(&mut self, typed: String, number: usize, count: usize) {
        self.shown = Some(View::Match {
            typed,
            number,
            count,
        });
    }

    pub(crate) fn clear(&mut self) {
        self.shown = None;
    }

    pub(crate) fn view(&self) -> Option<View> {
        match &self.typed_command {
            Some(typed_command) => Some(View::Command {
                typed: typed_command.text_with_sign(),
                completion: typed_command.completion(),
            }),
            None => self.shown.clone(),
        }
    }
}

#[cfg(test)]
mod tests;
