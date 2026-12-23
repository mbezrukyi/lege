use content::{Name, TextDirection};

const LEFT_TO_RIGHT_MARK: char = '\u{200e}';
const RIGHT_TO_LEFT_MARK: char = '\u{200f}';

pub(super) fn characters_of(name: &Name) -> String {
    let directional_mark = match name.text_direction {
        TextDirection::LeftToRight => LEFT_TO_RIGHT_MARK,
        TextDirection::RightToLeft => RIGHT_TO_LEFT_MARK,
    };
    format!("{directional_mark}{}", name.text)
}

#[cfg(test)]
mod tests;
