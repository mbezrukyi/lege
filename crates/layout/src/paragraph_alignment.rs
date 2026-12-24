use content::Alignment;

use crate::TextDirection;
use crate::justification::LineAlignment;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ParagraphAlignment {
    Justified,
    Uneven,
}

impl ParagraphAlignment {
    pub fn in_book(
        alignment: Alignment,
        text_direction: TextDirection,
    ) -> Option<ParagraphAlignment> {
        match (alignment, text_direction) {
            (Alignment::Justified, _) => Some(ParagraphAlignment::Justified),
            (Alignment::Start, _)
            | (Alignment::Left, TextDirection::LeftToRight)
            | (Alignment::Right, TextDirection::RightToLeft) => Some(ParagraphAlignment::Uneven),
            (Alignment::End | Alignment::Centred | Alignment::Left | Alignment::Right, _) => None,
        }
    }
}

pub(crate) fn line_alignment(
    in_book: Alignment,
    picked: Option<ParagraphAlignment>,
    text_direction: TextDirection,
) -> LineAlignment {
    match (
        ParagraphAlignment::in_book(in_book, text_direction).and(picked),
        in_book,
    ) {
        (Some(ParagraphAlignment::Justified), _) => LineAlignment::Justified,
        (Some(ParagraphAlignment::Uneven), _) => LineAlignment::Start,
        (None, Alignment::Start) => LineAlignment::Start,
        (None, Alignment::End) => LineAlignment::End,
        (None, Alignment::Left) => LineAlignment::Left,
        (None, Alignment::Right) => LineAlignment::Right,
        (None, Alignment::Centred) => LineAlignment::Centred,
        (None, Alignment::Justified) => LineAlignment::Justified,
    }
}
