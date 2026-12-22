use crate::TextDirection;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Name {
    pub text: String,
    pub text_direction: TextDirection,
}

impl Name {
    pub fn new(text: String, text_direction_from_book: Option<TextDirection>) -> Name {
        let text_direction = text_direction_from_book
            .or_else(|| TextDirection::by_first_letter(&text))
            .unwrap_or_default();
        Name {
            text,
            text_direction,
        }
    }
}

#[cfg(test)]
mod tests;
