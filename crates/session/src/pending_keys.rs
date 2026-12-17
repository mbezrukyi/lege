use crate::Key;
use crate::command::KEY_BEFORE_THE_MARK_TO_JUMP_TO;
use crate::keys_box::name_of;

const MOST_COUNT_DIGITS: usize = 5;

pub(crate) trait Binding {
    type Action;

    fn key_count(&self) -> usize;
    fn starts_with(&self, keys: &[Key]) -> bool;
    fn action(&self, keys: &[Key], count: Option<usize>) -> Option<Self::Action>;
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Pressed<Action> {
    Action {
        action: Action,
        count: Option<usize>,
        typed: String,
    },
    MoreKeysToCome,
    Nothing,
}

#[derive(Debug, Default)]
pub(crate) struct PendingKeys {
    count_digits: String,
    keys: Vec<Key>,
}

impl PendingKeys {
    pub(crate) fn press<'a, B: Binding + 'a>(
        &mut self,
        key: Key,
        bindings: impl IntoIterator<Item = &'a B>,
    ) -> Pressed<B::Action> {
        if key == Key::Escape {
            self.drop();
        }
        if self.takes_as_count_digit(key) {
            return Pressed::MoreKeysToCome;
        }
        self.keys.push(key);
        let mut are_more_keys_to_come = false;
        for binding in bindings {
            if !binding.starts_with(&self.keys) {
                continue;
            }
            if binding.key_count() == self.keys.len() {
                let count = self.count_digits.parse().ok();
                let action = binding.action(&self.keys, count);
                let typed = self.text();
                self.drop();
                return action.map_or(Pressed::Nothing, |action| Pressed::Action {
                    action,
                    count,
                    typed,
                });
            }
            are_more_keys_to_come = true;
        }
        if are_more_keys_to_come {
            return Pressed::MoreKeysToCome;
        }
        self.drop();
        Pressed::Nothing
    }

    pub(crate) fn drop(&mut self) {
        self.count_digits.clear();
        self.keys.clear();
    }

    pub(crate) fn text(&self) -> String {
        let mut text = self.count_digits.clone();
        for key in &self.keys {
            match key {
                Key::Character(_) | Key::Control(_) => text.push_str(&name_of(*key)),
                Key::Enter | Key::Tab | Key::Backspace | Key::Escape => {}
            }
        }
        text
    }

    pub(crate) fn is_awaiting_mark_to_jump_to(&self) -> bool {
        self.keys == [KEY_BEFORE_THE_MARK_TO_JUMP_TO]
    }

    fn takes_as_count_digit(&mut self, key: Key) -> bool {
        let Key::Character(digit) = key else {
            return false;
        };
        let starts_or_continues_count =
            digit.is_ascii_digit() && (digit != '0' || !self.count_digits.is_empty());
        if !self.keys.is_empty() || !starts_or_continues_count {
            return false;
        }
        if self.count_digits.len() < MOST_COUNT_DIGITS {
            self.count_digits.push(digit);
        }
        true
    }
}

#[cfg(test)]
mod tests;
