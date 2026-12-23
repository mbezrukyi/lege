use std::ops::Range;

use content::LanguageTag;
use unicode_properties::{GeneralCategory, GeneralCategoryGroup, UnicodeGeneralCategory};

const SPACE: char = ' ';
const DUTCH: &str = "nl";
const DUTCH_LETTER_PAIR: &str = "ij";

pub(crate) fn first_letter_in(text: &str, language: Option<&LanguageTag>) -> Option<Range<usize>> {
    let start = text.find(|character| character != SPACE)?;
    let text = &text[start..];
    let end = match text.find(|character| !stands_before_letter(character)) {
        Some(letter) => letter + length_with_punctuation(&text[letter..], language),
        None => text.trim_end().len(),
    };
    (end > 0).then_some(start..start + end)
}

fn length_with_punctuation(text: &str, language: Option<&LanguageTag>) -> usize {
    let starts_with_pair = language.is_some_and(|tag| tag.language() == DUTCH)
        && text
            .get(..DUTCH_LETTER_PAIR.len())
            .is_some_and(|start| start.eq_ignore_ascii_case(DUTCH_LETTER_PAIR));
    let length = match starts_with_pair {
        true => DUTCH_LETTER_PAIR.len(),
        false => text.chars().next().map_or(0, char::len_utf8),
    };
    let after = &text[length..];
    let length_after = after.find(|character| !stands_after_letter(character));
    length + length_after.unwrap_or(after.len())
}

fn stands_before_letter(character: char) -> bool {
    character.general_category_group() == GeneralCategoryGroup::Punctuation
        || character.general_category() == GeneralCategory::SpaceSeparator
}

fn stands_after_letter(character: char) -> bool {
    let is_punctuation = matches!(
        character.general_category(),
        GeneralCategory::OpenPunctuation
            | GeneralCategory::ClosePunctuation
            | GeneralCategory::InitialPunctuation
            | GeneralCategory::FinalPunctuation
            | GeneralCategory::OtherPunctuation
    );
    is_punctuation || character.general_category_group() == GeneralCategoryGroup::Mark
}

#[cfg(test)]
mod tests;
