use std::ops::Range;

use content::{CharacterCount, LinkTarget};
use layout::LinkOfThePage;

const LETTERS_OF_LINK_LABELS: [char; 26] = [
    'a', 'b', 'c', 'd', 'e', 'f', 'g', 'h', 'i', 'j', 'k', 'l', 'm', 'n', 'o', 'p', 'q', 'r', 's',
    't', 'u', 'v', 'w', 'x', 'y', 'z',
];

#[derive(Debug, Clone, PartialEq)]
pub struct LinkLabel {
    pub letters: String,
    pub characters: Range<CharacterCount>,
    target: LinkTarget,
}

pub(crate) struct LinkLabels {
    labels: Vec<LinkLabel>,
    typed_letters: String,
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) enum AfterALetter {
    Follow(LinkTarget),
    MoreLettersToCome,
    NoLabelFits,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) struct LinkNumber(u64);

impl LinkNumber {
    pub(crate) fn next(self) -> LinkNumber {
        LinkNumber(self.0 + 1)
    }
}

impl LinkLabels {
    pub(crate) fn of(links: &[LinkOfThePage]) -> Option<LinkLabels> {
        if links.is_empty() {
            return None;
        }
        let letter_count = LETTERS_OF_LINK_LABELS.len();
        let has_one_letter_for_each_link = links.len() <= letter_count;
        let labels = links
            .iter()
            .take(letter_count * letter_count)
            .enumerate()
            .map(|(index, link)| LinkLabel {
                letters: if has_one_letter_for_each_link {
                    LETTERS_OF_LINK_LABELS[index].to_string()
                } else {
                    [
                        LETTERS_OF_LINK_LABELS[index / letter_count],
                        LETTERS_OF_LINK_LABELS[index % letter_count],
                    ]
                    .iter()
                    .collect()
                },
                characters: link.characters.clone(),
                target: link.target.clone(),
            })
            .collect();
        Some(LinkLabels {
            labels,
            typed_letters: String::new(),
        })
    }

    pub(crate) fn that_still_fit(&self) -> &[LinkLabel] {
        &self.labels
    }

    pub(crate) fn type_letter(&mut self, letter: char) -> AfterALetter {
        self.typed_letters.push(letter);
        self.labels
            .retain(|label| label.letters.starts_with(&self.typed_letters));
        let typed_label = self
            .labels
            .iter()
            .find(|label| label.letters == self.typed_letters);
        match typed_label {
            Some(label) => AfterALetter::Follow(label.target.clone()),
            None if self.labels.is_empty() => AfterALetter::NoLabelFits,
            None => AfterALetter::MoreLettersToCome,
        }
    }
}

#[cfg(test)]
mod tests;
