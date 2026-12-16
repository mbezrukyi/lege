use content::{ChapterIndex, CharacterCount};
use layout::TextOfTheChapter;

use super::SearchedText;

fn starts_of(searched: &str, text: &str) -> Vec<usize> {
    let texts = [TextOfTheChapter {
        start: CharacterCount(0),
        text: text.to_string(),
    }];
    SearchedText::of(searched)
        .unwrap()
        .matches_in(ChapterIndex(0), &texts)
        .iter()
        .map(|found| found.characters.start.0)
        .collect()
}

#[test]
fn text_in_lowercase_finds_any_case() {
    assert_eq!(
        starts_of("arrow", "The Arrow and an arrow, ARROW"),
        [4, 17, 24]
    );
}

#[test]
fn text_with_a_capital_finds_only_that_exact_case() {
    assert_eq!(starts_of("Arrow", "The Arrow and an arrow, ARROW"), [4]);
}

#[test]
fn the_text_is_plain_and_no_regular_expression() {
    assert_eq!(starts_of("a.c", "abc a.c"), [4]);
}

#[test]
fn a_match_counts_characters_and_not_bytes() {
    assert_eq!(starts_of("sand", "caf\u{e9}s and sand"), [10]);
}

#[test]
fn a_match_ends_where_the_text_ends() {
    let texts = [TextOfTheChapter {
        start: CharacterCount(100),
        text: "the quay".to_string(),
    }];
    let matches = SearchedText::of("quay")
        .unwrap()
        .matches_in(ChapterIndex(2), &texts);
    assert_eq!(matches.len(), 1);
    assert_eq!(matches[0].chapter, ChapterIndex(2));
    assert_eq!(
        matches[0].characters,
        CharacterCount(104)..CharacterCount(108)
    );
}

#[test]
fn no_match_runs_from_one_block_into_the_next() {
    let texts = [
        TextOfTheChapter {
            start: CharacterCount(0),
            text: "the quay".to_string(),
        },
        TextOfTheChapter {
            start: CharacterCount(8),
            text: "side".to_string(),
        },
    ];
    let matches = SearchedText::of("quayside")
        .unwrap()
        .matches_in(ChapterIndex(0), &texts);
    assert!(matches.is_empty());
}

#[test]
fn matches_do_not_overlap() {
    assert_eq!(starts_of("aa", "aaaaa"), [0, 2]);
}

#[test]
fn an_empty_text_is_searched_for_nothing() {
    assert_eq!(SearchedText::of(""), None);
}
