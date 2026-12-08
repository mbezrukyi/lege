mod fixed_width_measurer;
mod hyphenation;
mod justification;
mod line_breaking;
mod pages;
mod pixels;

pub use fixed_width_measurer::FixedWidthMeasurer;
pub use pages::{Line, Page, PageSettings, Word, lay_out, page_holding};
pub use pixels::Pixels;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TextStyle {
    pub size: Pixels,
    pub is_italic: bool,
    pub is_bold: bool,
}

pub trait Measurer {
    fn width_of(&self, text: &str, style: TextStyle) -> Pixels;
}
