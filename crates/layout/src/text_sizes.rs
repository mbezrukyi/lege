use std::ops::Mul;

use crate::Pixels;

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct TextSizes(pub(crate) f32);

impl Mul<TextSizes> for Pixels {
    type Output = Pixels;

    fn mul(self, TextSizes(factor): TextSizes) -> Pixels {
        self * factor
    }
}
