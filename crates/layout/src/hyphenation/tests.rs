use content::LanguageTag;

use super::{HyphenAtBreak, Hyphenator};

fn broken(word: &str, language: &str) -> String {
    let hyphenator = Hyphenator::for_language(Some(&LanguageTag(language.to_string())));
    let mut text = String::new();
    let mut part_offset = 0;
    for opportunity in hyphenator.break_opportunities(word) {
        text.push_str(&word[part_offset..opportunity.offset_in_word]);
        text.push(match opportunity.hyphen {
            HyphenAtBreak::Added => '|',
            HyphenAtBreak::AlreadyThere => '/',
            HyphenAtBreak::Absent => '^',
        });
        part_offset = opportunity.offset_in_word;
    }
    text.push_str(&word[part_offset..]);
    text
}

#[test]
fn word_breaks_between_syllables() {
    assert_eq!(broken("extraordinarily", "en"), "ex|tra|or|di|nar|ily");
    assert_eq!(broken("Extraordinarily", "en-GB"), "Ex|tra|or|di|nar|ily");
}

#[test]
fn syllables_follow_language() {
    assert_eq!(broken("Wanderung", "de"), "Wan|de|rung");
    assert_ne!(broken("Wanderung", "en"), "Wan|de|rung");
}

#[test]
fn punctuation_around_word_stays_with_letters() {
    assert_eq!(
        broken("\u{201c}captain,\u{201d}", "en"),
        "\u{201c}cap|tain,\u{201d}"
    );
}

#[test]
fn compound_breaks_after_its_own_hyphen() {
    assert_eq!(broken("sea-captain", "en"), "sea-/cap|tain");
    assert_eq!(broken("-captain-", "en"), "-cap|tain-");
}

#[test]
fn web_address_breaks_after_slash() {
    assert_eq!(
        broken("example.org/books/logic", "tlh"),
        "example.org//books//logic"
    );
}

#[test]
fn slash_before_digit_or_other_slash_is_no_break() {
    assert_eq!(broken("2006/2007", "en"), "2006/2007");
    assert_eq!(
        broken("https://example.org/2006/07/logic", "tlh"),
        "https:///example.org/2006/07//logic"
    );
}

#[test]
fn soft_hyphen_is_break() {
    assert_eq!(broken("to\u{ad}do", "en"), "to\u{ad}|do");
}

#[test]
fn unknown_language_breaks_only_at_hyphen() {
    assert_eq!(broken("sea-captain", "tlh"), "sea-/captain");
    let no_language = Hyphenator::for_language(None);
    assert!(
        no_language
            .break_opportunities("extraordinarily")
            .is_empty()
    );
}
