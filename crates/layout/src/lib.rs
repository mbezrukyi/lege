mod code;
mod direction;
mod fixed_width_measurer;
mod hyphenation;
mod justification;
mod line_breaking;
mod links;
mod marks;
mod pages;
mod pixels;
mod pointing;
mod table;

pub use fixed_width_measurer::FixedWidthMeasurer;
pub use links::{LinkOfThePage, link_at};
pub use marks::{Mark, marks_of};
pub use pages::{
    Line, Page, PageSettings, PlacedPicture, TextOfTheChapter, Word, column_width, lay_out,
    lay_out_notice, length_of, page_holding, texts_of,
};
pub use pixels::Pixels;
pub use pointing::{character_at, word_at, word_nearest_to};

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TextStyle {
    pub size: Pixels,
    pub is_italic: bool,
    pub is_bold: bool,
    pub typeface: Typeface,
    pub tone: Tone,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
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
}
