use super::Style;
use super::code::Code;
use crate::fonts::GenericFamily;

const TITLE_AND_CELL_ELEMENTS: [&str; 10] = [
    "h1", "h2", "h3", "h4", "h5", "h6", "hgroup", "caption", "td", "th",
];

impl Style {
    pub fn is_paragraph(&self) -> bool {
        let is_code = self.code_around == Some(Code::Block)
            || self.font_families.generic == Some(GenericFamily::Monospace);
        !self.is_in_title_or_cell && !is_code
    }

    pub(super) fn with_title_or_cell(mut self, element_name: &str) -> Style {
        self.is_in_title_or_cell |= TITLE_AND_CELL_ELEMENTS.contains(&element_name);
        self
    }
}
