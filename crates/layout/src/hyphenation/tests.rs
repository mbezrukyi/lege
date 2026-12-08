use content::LanguageTag;

use super::{HyphenAtBreak, Hyphenator};

fn broken(word: &str, language: &str) -> String {
    let hyphenator = Hyphenator::for_language(Some(&LanguageTag(language.to_string())));
    let mut text = String::new();
    let mut offset_of_part = 0;
    for opportunity in hyphenator.break_opportunities(word) {
        text.push_str(&word[offset_of_part..opportunity.offset_in_word]);
        text.push(match opportunity.hyphen {
            HyphenAtBreak::Added => '|',
            HyphenAtBreak::AlreadyThere => '/',
        });
        offset_of_part = opportunity.offset_in_word;
    }
    text.push_str(&word[offset_of_part..]);
    text
}

#[test]
fn a_word_breaks_between_its_syllables() {
    assert_eq!(broken("extraordinarily", "en"), "ex|tra|or|di|nar|ily");
    assert_eq!(broken("Extraordinarily", "en-GB"), "Ex|tra|or|di|nar|ily");
}

#[test]
fn the_syllables_follow_the_language() {
    assert_eq!(broken("Wanderung", "de"), "Wan|de|rung");
    assert_ne!(broken("Wanderung", "en"), "Wan|de|rung");
}

#[test]
fn punctuation_around_a_word_stays_with_its_letters() {
    assert_eq!(
        broken("\u{201c}captain,\u{201d}", "en"),
        "\u{201c}cap|tain,\u{201d}"
    );
}

#[test]
fn a_compound_breaks_after_its_own_hyphen() {
    assert_eq!(broken("sea-captain", "en"), "sea-/cap|tain");
    assert_eq!(broken("-captain-", "en"), "-cap|tain-");
}

#[test]
fn a_web_address_breaks_after_a_slash() {
    assert_eq!(
        broken("example.org/books/logic", "tlh"),
        "example.org//books//logic"
    );
}

#[test]
fn a_soft_hyphen_is_a_break() {
    assert_eq!(broken("to\u{ad}do", "en"), "to\u{ad}|do");
}

#[test]
fn an_unknown_language_breaks_only_at_a_hyphen() {
    assert_eq!(broken("sea-captain", "tlh"), "sea-/captain");
    let no_language = Hyphenator::for_language(None);
    assert!(
        no_language
            .break_opportunities("extraordinarily")
            .is_empty()
    );
}
