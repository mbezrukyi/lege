use crate::text_sizes::TextSizes;
use crate::{Measurer, Pixels, TextStyle};

const CHARACTER_WIDTH: TextSizes = TextSizes(0.5);

#[derive(Debug, Clone, Copy, Default)]
pub struct FixedWidthMeasurer;

impl Measurer for FixedWidthMeasurer {
    fn width_of(&self, text: &str, style: TextStyle) -> Pixels {
        style.size * CHARACTER_WIDTH * text.chars().count() as f32
    }
}
