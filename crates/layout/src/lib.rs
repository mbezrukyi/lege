use std::ops::Range;

mod cell_areas;
mod character_widths;
mod content_width;
mod direction;
mod fixed_width_measurer;
pub mod highlights;
mod hyphenation;
mod justification;
mod line_box;
mod line_breaking;
mod line_heights;
pub mod links;
pub mod pages;
mod picture_size;
mod table;
pub mod wide_tables;

pub use character_widths::CharacterWidths;
pub use content::{Pixels, TextSizes};
pub use fixed_width_measurer::FixedWidthMeasurer;
pub use line_heights::LineHeights;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TextStyle {
    pub size: Pixels,
    pub is_italic: bool,
    pub is_bold: bool,
    pub typeface: Typeface,
    pub tone: Tone,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum Typeface {
    #[default]
    Reading,
    Code,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Tone {
    #[default]
    Text,
    Grey,
}

impl TextStyle {
    pub const fn reading(size: Pixels) -> TextStyle {
        TextStyle {
            size,
            is_italic: false,
            is_bold: false,
            typeface: Typeface::Reading,
            tone: Tone::Text,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FontMetrics {
    pub ascent: Pixels,
    pub descent: Pixels,
    pub x_height: Pixels,
    pub cap_height: Pixels,
}

pub trait Measurer {
    fn width_of(&self, text: &str, style: TextStyle) -> Pixels;

    fn font_metrics(&self, style: TextStyle) -> FontMetrics;

    fn character_edges(
        &self,
        text: &str,
        style: TextStyle,
        characters: Range<usize>,
    ) -> Range<Pixels> {
        edges_by_preceding_text_width(self, text, style, characters)
    }
}

pub fn edges_by_preceding_text_width<M: Measurer + ?Sized>(
    measurer: &M,
    text: &str,
    style: TextStyle,
    characters: Range<usize>,
) -> Range<Pixels> {
    let width_before = |character_count: usize| {
        let first_characters: String = text.chars().take(character_count).collect();
        measurer.width_of(&first_characters, style)
    };
    width_before(characters.start)..width_before(characters.end)
}
