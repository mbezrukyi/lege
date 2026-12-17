use std::ops::Range;

mod character_widths;
mod code;
mod direction;
mod fixed_width_measurer;
mod hyphenation;
mod justification;
mod line_breaking;
mod line_heights;
mod links;
mod marks;
mod pages;
mod pointing;
mod table;
mod text_sizes;

pub use character_widths::CharacterWidths;
pub use content::Pixels;
pub use fixed_width_measurer::FixedWidthMeasurer;
pub use line_heights::LineHeights;
pub use links::{LinkOfThePage, link_at};
pub use marks::{Mark, marks_of};
pub use pages::{
    Column, HorizontalRule, Line, Page, PageSettings, PlacedPicture, Word, column_of_window,
    lay_out, lay_out_notice, page_holding, rows_on_a_page,
};
pub use pointing::{character_at, word_at, word_nearest_to};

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

pub trait Measurer {
    fn width_of(&self, text: &str, style: TextStyle) -> Pixels;

    fn edges_of_characters(
        &self,
        text: &str,
        style: TextStyle,
        characters_of_the_text: Range<usize>,
    ) -> Range<Pixels> {
        edges_by_the_widths_of_the_text_before(self, text, style, characters_of_the_text)
    }
}

pub fn edges_by_the_widths_of_the_text_before<M: Measurer + ?Sized>(
    measurer: &M,
    text: &str,
    style: TextStyle,
    characters_of_the_text: Range<usize>,
) -> Range<Pixels> {
    let width_of_first = |character_count: usize| {
        let first_characters: String = text.chars().take(character_count).collect();
        measurer.width_of(&first_characters, style)
    };
    width_of_first(characters_of_the_text.start)..width_of_first(characters_of_the_text.end)
}
