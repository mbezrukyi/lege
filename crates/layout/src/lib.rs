use std::ops::Range;

mod cell_areas;
mod character_widths;
mod content_width;
mod decorated_runs;
mod decoration;
mod embedding_levels;
mod fixed_width_measurer;
#[cfg(test)]
mod hebrew_letters;
pub mod highlights;
mod hyphenation;
mod justification;
mod line_box;
mod line_breaking;
mod line_heights;
mod line_spacing;
pub mod links;
mod long_words;
pub mod pages;
pub mod painting;
mod paragraph_alignment;
mod picture_size;
mod table;
pub mod wide_tables;

pub use character_widths::CharacterWidths;
pub use content::{FontSetting, FontWeight, Pixels, TextDirection, TextSizes, Typeface};
pub use fixed_width_measurer::FixedWidthMeasurer;
pub use line_heights::LineHeights;
pub use line_spacing::{LINE_SPACING_WHERE_BOOK_SETS_NONE, LineSpacing};
pub use long_words::LongWords;
pub use paragraph_alignment::ParagraphAlignment;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TextStyle {
    pub size: Pixels,
    pub is_italic: bool,
    pub weight: FontWeight,
    pub typeface: Typeface,
    pub tone: Tone,
    pub text_direction: TextDirection,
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
            weight: FontWeight::NORMAL,
            typeface: Typeface::READING,
            tone: Tone::Text,
            text_direction: TextDirection::LeftToRight,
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

    fn font_name_of(
        &self,
        _text: &str,
        _style: TextStyle,
        _setting: FontSetting,
    ) -> Option<String> {
        None
    }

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
