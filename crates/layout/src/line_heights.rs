use std::ops::Mul;

use crate::Pixels;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LineHeights(pub f32);

impl Mul<LineHeights> for Pixels {
    type Output = Pixels;

    fn mul(self, LineHeights(factor): LineHeights) -> Pixels {
        self * factor
    }
}
