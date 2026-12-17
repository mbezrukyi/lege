use std::ops::Range;

use content::{AnchorName, ChapterIndex, CharacterCount, LinkTarget};
use layout::LinkOfThePage;

use crate::{Key, RequestsToTheWindow, Session};

const LETTERS_OF_LINK_LABELS: [char; 26] = [
    'a', 'b', 'c', 'd', 'e', 'f', 'g', 'h', 'i', 'j', 'k', 'l', 'm', 'n', 'o', 'p', 'q', 'r', 's',
    't', 'u', 'v', 'w', 'x', 'y', 'z',
];
const WORDS_FOR_A_LINK_WITH_NO_TARGET: &str = "the link's target is not in the book";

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

impl Session {
    pub(crate) fn press_in_link_mode(&mut self, key: Key) -> RequestsToTheWindow {
        let Some(mut link_labels) = self.link_labels.take() else {
            return RequestsToTheWindow::default();
        };
        let Key::Character(letter) = key else {
            return RequestsToTheWindow::default();
        };
        match link_labels.type_letter(letter) {
            AfterALetter::Follow(target) => self.follow(target),
            AfterALetter::MoreLettersToCome => {
                self.link_labels = Some(link_labels);
                RequestsToTheWindow::default()
            }
            AfterALetter::NoLabelFits => RequestsToTheWindow::default(),
        }
    }

    pub(crate) fn show_link_labels(&mut self) {
        let links_of_the_shown_page = self
            .open_book
            .as_ref()
            .and_then(|open_book| open_book.shown.as_ref())
            .map_or(&[][..], |shown| &shown.page.links);
        self.link_labels = LinkLabels::of(links_of_the_shown_page);
    }

    pub(crate) fn follow(&mut self, target: LinkTarget) -> RequestsToTheWindow {
        match target {
            LinkTarget::Web(web_address) => RequestsToTheWindow {
                web_address_to_open: Some(web_address),
                ..RequestsToTheWindow::default()
            },
            LinkTarget::InBook {
                chapter,
                anchor: None,
            } => self.jump_to_the_start_of(chapter),
            LinkTarget::InBook {
                chapter,
                anchor: Some(anchor),
            } => self.look_for_the_anchor(chapter, anchor),
            LinkTarget::Missing => {
                self.show_that_the_link_has_no_target();
                RequestsToTheWindow::default()
            }
        }
    }

    fn show_that_the_link_has_no_target(&mut self) {
        self.command_box
            .show_error(WORDS_FOR_A_LINK_WITH_NO_TARGET, None);
    }

    fn look_for_the_anchor(
        &mut self,
        chapter: ChapterIndex,
        anchor: AnchorName,
    ) -> RequestsToTheWindow {
        let Some(open_book) = &self.open_book else {
            return RequestsToTheWindow::default();
        };
        match open_book.laid_out_book.place_of_anchor(chapter, &anchor) {
            Some(place) => self.jump_to_place(place),
            None => {
                self.show_that_the_link_has_no_target();
                self.stay_on_the_place()
            }
        }
    }
}

#[cfg(test)]
mod tests;
