use content::LanguageTag;

use super::first_letter_in;

fn first_letter(text: &str) -> Option<&str> {
    first_letter_in(text, None).map(|letter| &text[letter])
}

fn first_letter_in_language<'a>(text: &'a str, language: &str) -> Option<&'a str> {
    let language = LanguageTag(language.to_string());
    first_letter_in(text, Some(&language)).map(|letter| &text[letter])
}

#[test]
fn letter_digit_or_sign_is_first_letter() {
    assert_eq!(first_letter("Call me"), Some("C"));
    assert_eq!(first_letter("  Call me"), Some("C"));
    assert_eq!(first_letter("67 million"), Some("6"));
    assert_eq!(first_letter("$5 bill"), Some("$"));
}

#[test]
fn punctuation_around_letter_belongs_to_it() {
    assert_eq!(
        first_letter("\u{201c}C.\u{201d}all"),
        Some("\u{201c}C.\u{201d}")
    );
    assert_eq!(first_letter("A \u{201c}dog\u{201d}"), Some("A"));
    assert_eq!(first_letter("C. S. Lewis"), Some("C."));
    assert_eq!(first_letter("\u{2014}Call me"), Some("\u{2014}C"));
    assert_eq!(first_letter("X-rays"), Some("X"));
}

#[test]
fn space_between_punctuation_and_letter_belongs_to_letter() {
    assert_eq!(first_letter("\u{ab}\u{a0}Longtemps"), Some("\u{ab}\u{a0}L"));
    assert_eq!(first_letter(". . . and then"), Some(". . . a"));
}

#[test]
fn mark_stays_with_its_letter() {
    assert_eq!(first_letter("e\u{301}cole"), Some("e\u{301}"));
}

#[test]
fn text_with_no_letter_gives_its_punctuation_or_nothing() {
    assert_eq!(first_letter("\u{201c}"), Some("\u{201c}"));
    assert_eq!(first_letter("\u{201c} "), Some("\u{201c}"));
    assert_eq!(first_letter("\u{a0} "), None);
    assert_eq!(first_letter(""), None);
}

#[test]
fn ij_is_one_letter_in_dutch() {
    assert_eq!(first_letter_in_language("IJsland", "nl-BE"), Some("IJ"));
    assert_eq!(
        first_letter_in_language("\u{2018}ijs", "NL"),
        Some("\u{2018}ij")
    );
    assert_eq!(first_letter_in_language("IJsland", "en"), Some("I"));
    assert_eq!(first_letter_in_language("Ik", "nl"), Some("I"));
    assert_eq!(first_letter_in_language("\u{e9}n", "nl"), Some("\u{e9}"));
}
