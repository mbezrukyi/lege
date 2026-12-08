use content::{CharacterCount, Span};

use crate::{Measurer, Pixels, TextStyle};

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct MeasuredPiece {
    pub(crate) text: String,
    pub(crate) style: TextStyle,
    pub(crate) width: Pixels,
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct UnbrokenWord {
    pub(crate) pieces: Vec<MeasuredPiece>,
    pub(crate) start: CharacterCount,
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct BrokenLine {
    pub(crate) pieces: Vec<(Pixels, MeasuredPiece)>,
    pub(crate) start: CharacterCount,
}

impl UnbrokenWord {
    fn width(&self) -> Pixels {
        self.pieces
            .iter()
            .fold(Pixels::ZERO, |width, piece| width + piece.width)
    }
}

pub(crate) fn words_of(
    spans: &[Span],
    size: Pixels,
    characters_before: CharacterCount,
    measurer: &dyn Measurer,
) -> Vec<UnbrokenWord> {
    let mut words: Vec<UnbrokenWord> = Vec::new();
    let mut is_word_open = false;
    let mut characters = characters_before.0;
    for span in spans {
        let style = TextStyle {
            size,
            is_italic: span.is_italic,
            is_bold: span.is_bold,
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
            let piece = MeasuredPiece {
                text: text.to_string(),
                style,
                width: measurer.width_of(text, style),
            };
            match words.last_mut() {
                Some(word) if is_word_open => word.pieces.push(piece),
                _ => words.push(UnbrokenWord {
                    pieces: vec![piece],
                    start: CharacterCount(characters),
                }),
            }
            is_word_open = true;
            characters += text.chars().count();
            rest = &rest[text_length..];
        }
    }
    words
}

pub(crate) fn break_into_lines(
    words: Vec<UnbrokenWord>,
    column_width: Pixels,
    first_line_indent: Pixels,
    space_width: Pixels,
) -> Vec<BrokenLine> {
    let mut lines: Vec<BrokenLine> = Vec::new();
    let mut pen = Pixels::ZERO;
    for word in words {
        let word_width = word.width();
        let fits_on_open_line = !lines.is_empty() && pen + space_width + word_width <= column_width;
        if fits_on_open_line {
            pen += space_width;
        } else {
            pen = if lines.is_empty() {
                first_line_indent
            } else {
                Pixels::ZERO
            };
            lines.push(BrokenLine {
                pieces: Vec::new(),
                start: word.start,
            });
        }
        if let Some(line) = lines.last_mut() {
            for piece in word.pieces {
                let width = piece.width;
                line.pieces.push((pen, piece));
                pen += width;
            }
        }
    }
    lines
}

#[cfg(test)]
mod tests;
