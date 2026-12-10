use std::collections::BTreeMap;

use content::Place;

const FIRST_LETTER: char = 'a';
const LAST_LETTER: char = 'z';

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct MarkLetter(char);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) struct SetOfMarkLetters {
    bit_of_each_letter: u32,
}

pub(crate) type Marks = BTreeMap<MarkLetter, Place>;

impl MarkLetter {
    pub(crate) fn of(character: char) -> Option<MarkLetter> {
        (FIRST_LETTER..=LAST_LETTER)
            .contains(&character)
            .then_some(MarkLetter(character))
    }

    pub(crate) fn only_character_of(text: &str) -> Option<MarkLetter> {
        let mut characters = text.chars();
        match (characters.next(), characters.next()) {
            (Some(character), None) => MarkLetter::of(character),
            _ => None,
        }
    }

    pub(crate) fn character(self) -> char {
        self.0
    }

    fn bit(self) -> u32 {
        1 << (u32::from(self.0) - u32::from(FIRST_LETTER))
    }
}

impl SetOfMarkLetters {
    pub(crate) fn insert(&mut self, letter: MarkLetter) {
        self.bit_of_each_letter |= letter.bit();
    }

    pub(crate) fn is_empty(self) -> bool {
        self.bit_of_each_letter == 0
    }

    pub(crate) fn contains(self, letter: MarkLetter) -> bool {
        self.bit_of_each_letter & letter.bit() != 0
    }
}
