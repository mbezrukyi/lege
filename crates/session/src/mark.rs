use std::collections::BTreeMap;

use content::Place;

const FIRST_LETTER: char = 'a';
const LAST_LETTER: char = 'z';

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct MarkLetter(char);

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
}
