use crate::{FontMetrics, Measurer, Pixels, TextSizes, TextStyle};

const CHARACTER_WIDTH: TextSizes = TextSizes(0.5);
const ASCENT: TextSizes = TextSizes(0.8);
const DESCENT: TextSizes = TextSizes(0.2);
const X_HEIGHT: TextSizes = TextSizes(0.5);
const CAP_HEIGHT: TextSizes = TextSizes(0.7);

#[derive(Debug, Clone, Copy, Default)]
pub struct FixedWidthMeasurer;

impl Measurer for FixedWidthMeasurer {
    fn width_of(&self, text: &str, style: TextStyle) -> Pixels {
        style.size * CHARACTER_WIDTH * text.chars().count() as f32
    }

    fn font_metrics(&self, style: TextStyle) -> FontMetrics {
        FontMetrics {
            ascent: style.size * ASCENT,
            descent: style.size * DESCENT,
            x_height: style.size * X_HEIGHT,
            cap_height: style.size * CAP_HEIGHT,
        }
    }
}
