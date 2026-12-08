use crate::{Measurer, Pixels, TextStyle};

const CHARACTER_WIDTH_IN_TEXT_SIZES: f32 = 0.5;

#[derive(Debug, Clone, Copy, Default)]
pub struct FixedWidthMeasurer;

impl Measurer for FixedWidthMeasurer {
    fn width_of(&self, text: &str, style: TextStyle) -> Pixels {
        style.size * (text.chars().count() as f32 * CHARACTER_WIDTH_IN_TEXT_SIZES)
    }
}
