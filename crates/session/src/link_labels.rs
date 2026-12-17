use std::ops::Range;

use content::{AnchorName, ChapterIndex, CharacterCount, LinkTarget};
use layout::links::Link;

use crate::{Key, Session, WindowRequests};

const LETTERS: [char; 26] = [
    'a', 'b', 'c', 'd', 'e', 'f', 'g', 'h', 'i', 'j', 'k', 'l', 'm', 'n', 'o', 'p', 'q', 'r', 's',
    't', 'u', 'v', 'w', 'x', 'y', 'z',
];
const WORDS_FOR_MISSING_LINK_TARGET: &str = "the link's target is not in the book";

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
pub(crate) enum AfterLetter {
    Follow(LinkTarget),
    MoreLettersToCome,
    NoLabelFits,
}

impl LinkLabels {
    pub(crate) fn of(links: &[Link]) -> Option<LinkLabels> {
        if links.is_empty() {
            return None;
        }
        let letter_count = LETTERS.len();
        let has_one_letter_for_each_link = links.len() <= letter_count;
        let labels = links
            .iter()
            .take(letter_count * letter_count)
            .enumerate()
            .map(|(index, link)| LinkLabel {
                letters: if has_one_letter_for_each_link {
                    LETTERS[index].to_string()
                } else {
                    [LETTERS[index / letter_count], LETTERS[index % letter_count]]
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

    pub(crate) fn type_letter(&mut self, letter: char) -> AfterLetter {
        self.typed_letters.push(letter);
        self.labels
            .retain(|label| label.letters.starts_with(&self.typed_letters));
        let typed_label = self
            .labels
            .iter()
            .find(|label| label.letters == self.typed_letters);
        match typed_label {
            Some(label) => AfterLetter::Follow(label.target.clone()),
            None if self.labels.is_empty() => AfterLetter::NoLabelFits,
            None => AfterLetter::MoreLettersToCome,
        }
    }
}

impl Session {
    pub(crate) fn press_in_link_mode(&mut self, key: Key) -> WindowRequests {
        let Some(mut link_labels) = self.link_labels.take() else {
            return WindowRequests::default();
        };
        let Key::Character(letter) = key else {
            return WindowRequests::default();
        };
        match link_labels.type_letter(letter) {
            AfterLetter::Follow(target) => self.follow(target),
            AfterLetter::MoreLettersToCome => {
                self.link_labels = Some(link_labels);
                WindowRequests::default()
            }
            AfterLetter::NoLabelFits => WindowRequests::default(),
        }
    }

    pub(crate) fn show_link_labels(&mut self) {
        let links = self
            .open_book
            .as_ref()
            .and_then(|open_book| open_book.shown.as_ref())
            .map_or(&[][..], |shown| &shown.page.links);
        self.link_labels = LinkLabels::of(links);
    }

    pub(crate) fn follow(&mut self, target: LinkTarget) -> WindowRequests {
        match target {
            LinkTarget::Web(web_address) => WindowRequests {
                web_address_to_open: Some(web_address),
                ..WindowRequests::default()
            },
            LinkTarget::InBook {
                chapter,
                anchor: None,
            } => self.jump_to_start_of(chapter),
            LinkTarget::InBook {
                chapter,
                anchor: Some(anchor),
            } => self.jump_to_anchor(chapter, anchor),
            LinkTarget::Missing => {
                self.show_missing_link_target();
                WindowRequests::default()
            }
        }
    }

    fn show_missing_link_target(&mut self) {
        self.command_box
            .show_error(WORDS_FOR_MISSING_LINK_TARGET, None);
    }

    fn jump_to_anchor(&mut self, chapter: ChapterIndex, anchor: AnchorName) -> WindowRequests {
        let Some(open_book) = &self.open_book else {
            return WindowRequests::default();
        };
        match open_book.laid_out_book.anchor_place(chapter, &anchor) {
            Some(place) => self.jump_to_place(place),
            None => {
                self.show_missing_link_target();
                self.stay_on_place()
            }
        }
    }
}

#[cfg(test)]
mod tests;
