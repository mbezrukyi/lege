use std::ops::Mul;

use content::LineHeight;

use crate::Pixels;

pub const LINE_SPACING_WHERE_BOOK_SETS_NONE: f32 = 1.45;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum LineSpacing {
    WhereBookSetsNone(f32),
    InEveryBook(f32),
}

impl LineSpacing {
    pub(crate) fn row_factor(self) -> f32 {
        match self {
            LineSpacing::WhereBookSetsNone(factor) => factor,
            LineSpacing::InEveryBook(_) => LINE_SPACING_WHERE_BOOK_SETS_NONE,
        }
    }

    pub(crate) fn block_line_height(self, given: LineHeight) -> LineHeight {
        match self {
            LineSpacing::WhereBookSetsNone(_) => given,
            LineSpacing::InEveryBook(factor) => LineHeight::Factor(factor),
        }
    }

    pub(crate) fn part_line_height(
        self,
        given: LineHeight,
        given_for_block: LineHeight,
    ) -> LineHeight {
        match given == LineHeight::Normal || given == given_for_block {
            true => self.block_line_height(given_for_block),
            false => given,
        }
    }

    pub(crate) fn where_book_sets_none(self) -> LineSpacing {
        match self {
            LineSpacing::WhereBookSetsNone(factor) | LineSpacing::InEveryBook(factor) => {
                LineSpacing::WhereBookSetsNone(factor)
            }
        }
    }
}

impl Mul<LineSpacing> for Pixels {
    type Output = Pixels;

    fn mul(self, line_spacing: LineSpacing) -> Pixels {
        match line_spacing {
            LineSpacing::WhereBookSetsNone(factor) | LineSpacing::InEveryBook(factor) => {
                self * factor
            }
        }
    }
}
