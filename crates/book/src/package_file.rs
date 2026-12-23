use std::iter;

use content::TextDirection;

use crate::tree::Tree;
use crate::with_single_spaces;

const TITLE: &str = "title";
const TEXT_DIRECTION_ATTRIBUTE: &str = "dir";

pub(crate) fn title_text_direction(package_file: &Tree, title: &str) -> Option<TextDirection> {
    let title = with_single_spaces(title);
    let element = package_file.elements().find(|id| {
        package_file.name(*id) == Some(TITLE)
            && with_single_spaces(&package_file.text_inside(*id)) == title
    })?;
    let nearest_attribute = iter::successors(Some(element), |id| package_file.node(*id).parent)
        .find_map(|id| package_file.attribute(id, TEXT_DIRECTION_ATTRIBUTE))?;
    match nearest_attribute {
        "ltr" => Some(TextDirection::LeftToRight),
        "rtl" => Some(TextDirection::RightToLeft),
        _ => None,
    }
}

#[cfg(test)]
mod tests;
