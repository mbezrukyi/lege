use std::collections::VecDeque;
use std::ops::Range;

use content::{CharacterCount, Span};

use crate::hyphenation::{BreakOpportunity, HyphenAtBreak, Hyphenator};
use crate::{Measurer, Pixels, TextStyle};

const HYPHEN: char = '-';

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct MeasuredPiece {
    pub(crate) text: String,
    pub(crate) style: TextStyle,
    pub(crate) width: Pixels,
    pub(crate) characters_of_the_chapter: Range<CharacterCount>,
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct UnbrokenWord {
    pub(crate) pieces: Vec<MeasuredPiece>,
    pub(crate) start: CharacterCount,
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct BrokenLine {
    pub(crate) words: Vec<UnbrokenWord>,
    pub(crate) is_last_of_block: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct LineWidths {
    pub(crate) first: Pixels,
    pub(crate) rest: Pixels,
}

#[derive(Clone, Copy)]
pub(crate) struct LineBreaker<'a> {
    pub(crate) measurer: &'a dyn Measurer,
    pub(crate) hyphenator: Hyphenator,
}

impl MeasuredPiece {
    fn measured(
        text: String,
        style: TextStyle,
        characters_of_the_chapter: Range<CharacterCount>,
        measurer: &dyn Measurer,
    ) -> MeasuredPiece {
        MeasuredPiece {
            width: measurer.width_of(&text, style),
            text,
            style,
            characters_of_the_chapter,
        }
    }
}

impl UnbrokenWord {
    pub(crate) fn width(&self) -> Pixels {
        self.pieces
            .iter()
            .fold(Pixels::ZERO, |width, piece| width + piece.width)
    }

    pub(crate) fn text(&self) -> String {
        self.pieces
            .iter()
            .map(|piece| piece.text.as_str())
            .collect()
    }
}

impl LineBreaker<'_> {
    pub(crate) fn words_of(
        &self,
        spans: &[Span],
        style_of_block: TextStyle,
        characters_before: CharacterCount,
    ) -> Vec<UnbrokenWord> {
        let mut words: Vec<UnbrokenWord> = Vec::new();
        let mut is_word_open = false;
        let mut characters = characters_before.0;
        for span in spans {
            let style = TextStyle {
                is_italic: span.is_italic,
                is_bold: span.is_bold,
                ..style_of_block
            };
            let mut rest = span.text.as_str();
            while !rest.is_empty() {
                let space_length = rest.len() - rest.trim_start_matches(' ').len();
                if space_length > 0 {
                    is_word_open = false;
                    characters += space_length;
                    rest = &rest[space_length..];
                    continue;
                }
                let text_length = rest.find(' ').unwrap_or(rest.len());
                let text = &rest[..text_length];
                let characters_after = characters + text.chars().count();
                let piece = MeasuredPiece::measured(
                    text.to_string(),
                    style,
                    CharacterCount(characters)..CharacterCount(characters_after),
                    self.measurer,
                );
                match words.last_mut() {
                    Some(word) if is_word_open => word.pieces.push(piece),
                    _ => words.push(UnbrokenWord {
                        pieces: vec![piece],
                        start: CharacterCount(characters),
                    }),
                }
                is_word_open = true;
                characters = characters_after;
                rest = &rest[text_length..];
            }
        }
        words
    }

    pub(crate) fn break_into_lines(
        &self,
        words: Vec<UnbrokenWord>,
        widths: LineWidths,
        space_width: Pixels,
    ) -> Vec<BrokenLine> {
        let mut lines: Vec<BrokenLine> = Vec::new();
        let mut open_words: Vec<UnbrokenWord> = Vec::new();
        let mut open_width = Pixels::ZERO;
        let mut waiting_words = VecDeque::from(words);
        while let Some(word) = waiting_words.pop_front() {
            let line_width = if lines.is_empty() {
                widths.first
            } else {
                widths.rest
            };
            let width_before_word = if open_words.is_empty() {
                Pixels::ZERO
            } else {
                open_width + space_width
            };
            let room = line_width - width_before_word;
            let word_width = word.width();
            if word_width <= room {
                open_width = width_before_word + word_width;
                open_words.push(word);
                continue;
            }
            match self.split_to_fit(&word, room) {
                Some((head, tail)) => {
                    open_words.push(head);
                    waiting_words.push_front(tail);
                }
                None if open_words.is_empty() => open_words.push(word),
                None => waiting_words.push_front(word),
            }
            lines.push(BrokenLine {
                words: std::mem::take(&mut open_words),
                is_last_of_block: false,
            });
            open_width = Pixels::ZERO;
        }
        if !open_words.is_empty() {
            lines.push(BrokenLine {
                words: open_words,
                is_last_of_block: false,
            });
        }
        if let Some(last) = lines.last_mut() {
            last.is_last_of_block = true;
        }
        lines
    }

    fn split_to_fit(
        &self,
        word: &UnbrokenWord,
        room: Pixels,
    ) -> Option<(UnbrokenWord, UnbrokenWord)> {
        let text = word.text();
        self.hyphenator
            .break_opportunities(&text)
            .into_iter()
            .rev()
            .find_map(|opportunity| {
                let head = self.head_of(word, opportunity);
                (head.width() <= room).then(|| (head, self.tail_of(word, &text, opportunity)))
            })
    }

    fn head_of(&self, word: &UnbrokenWord, opportunity: BreakOpportunity) -> UnbrokenWord {
        let mut pieces: Vec<MeasuredPiece> = Vec::new();
        let mut offset_of_piece = 0;
        for piece in &word.pieces {
            if offset_of_piece >= opportunity.offset_in_word {
                break;
            }
            let length_in_head = opportunity.offset_in_word - offset_of_piece;
            let is_last_of_head = length_in_head <= piece.text.len();
            let is_whole = length_in_head >= piece.text.len();
            let needs_hyphen = is_last_of_head && opportunity.hyphen == HyphenAtBreak::Added;
            if is_whole && !needs_hyphen {
                pieces.push(piece.clone());
            } else {
                let mut text = piece.text[..length_in_head.min(piece.text.len())].to_string();
                let start = piece.characters_of_the_chapter.start;
                let end = CharacterCount(start.0 + text.chars().count());
                if needs_hyphen {
                    text.push(HYPHEN);
                }
                pieces.push(MeasuredPiece::measured(
                    text,
                    piece.style,
                    start..end,
                    self.measurer,
                ));
            }
            offset_of_piece += piece.text.len();
        }
        UnbrokenWord {
            pieces,
            start: word.start,
        }
    }

    fn tail_of(
        &self,
        word: &UnbrokenWord,
        text_of_word: &str,
        opportunity: BreakOpportunity,
    ) -> UnbrokenWord {
        let mut pieces: Vec<MeasuredPiece> = Vec::new();
        let mut offset_of_piece = 0;
        for piece in &word.pieces {
            let end_of_piece = offset_of_piece + piece.text.len();
            if offset_of_piece >= opportunity.offset_in_word {
                pieces.push(piece.clone());
            } else if end_of_piece > opportunity.offset_in_word {
                let offset_in_piece = opportunity.offset_in_word - offset_of_piece;
                let characters_in_head = piece.text[..offset_in_piece].chars().count();
                let characters = &piece.characters_of_the_chapter;
                pieces.push(MeasuredPiece::measured(
                    piece.text[offset_in_piece..].to_string(),
                    piece.style,
                    CharacterCount(characters.start.0 + characters_in_head)..characters.end,
                    self.measurer,
                ));
            }
            offset_of_piece = end_of_piece;
        }
        let characters_in_head = text_of_word[..opportunity.offset_in_word].chars().count();
        UnbrokenWord {
            pieces,
            start: CharacterCount(word.start.0 + characters_in_head),
        }
    }
}

#[cfg(test)]
mod tests;
