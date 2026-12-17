use std::ops::Mul;

use crate::Pixels;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CharacterWidths(pub usize);

impl Mul<CharacterWidths> for Pixels {
    type Output = Pixels;

    fn mul(self, CharacterWidths(count): CharacterWidths) -> Pixels {
        self * count as f32
    }
}
