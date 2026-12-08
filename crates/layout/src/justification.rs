use crate::Pixels;
use crate::line_breaking::BrokenLine;
use crate::pages::Word;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum LineAlignment {
    Justified,
    Start,
    Centred,
    End,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct LineFrame {
    pub(crate) left: Pixels,
    pub(crate) width: Pixels,
}

pub(crate) fn place_words(
    line: BrokenLine,
    frame: LineFrame,
    alignment: LineAlignment,
    space_width: Pixels,
) -> Vec<Word> {
    let gap_count = line.words.len().saturating_sub(1);
    let natural_width = line
        .words
        .iter()
        .fold(space_width * gap_count as f32, |width, word| {
            width + word.width()
        });
    let spare_width = (frame.width - natural_width).max(Pixels::ZERO);
    let is_stretched =
        alignment == LineAlignment::Justified && !line.is_last_of_block && gap_count > 0;
    let gap_width = if is_stretched {
        space_width + spare_width / gap_count as f32
    } else {
        space_width
    };
    let mut pen = match alignment {
        LineAlignment::Justified | LineAlignment::Start => frame.left,
        LineAlignment::Centred => frame.left + spare_width / 2.0,
        LineAlignment::End => frame.left + spare_width,
    };
    let mut placed = Vec::new();
    for word in line.words {
        for piece in word.pieces {
            placed.push(Word {
                left: pen,
                width: piece.width,
                text: piece.text,
                style: piece.style,
            });
            pen += piece.width;
        }
        pen += gap_width;
    }
    placed
}

#[cfg(test)]
mod tests;
