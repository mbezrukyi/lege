use std::sync::Arc;
use std::thread;
use std::time::Duration;

use content::{BlockText, ChapterIndex, CharacterCount, Place, TextPiece};

use super::{BookSearch, Match, Matches, SearchedText};
use crate::ChapterCount;

const TIME_FOR_WAIT_TO_END: Duration = Duration::from_millis(20);

fn letters(start: usize, text: &str) -> BlockText {
    BlockText {
        start: CharacterCount(start),
        pieces: vec![TextPiece::Letters(text.to_string())],
    }
}

fn starts_in(searched: &str, texts: &[BlockText]) -> Vec<usize> {
    SearchedText::of(searched)
        .unwrap()
        .matches_in(ChapterIndex(0), texts)
        .iter()
        .map(|found| found.characters.start.0)
        .collect()
}

fn starts_of(searched: &str, text: &str) -> Vec<usize> {
    starts_in(searched, &[letters(0, text)])
}

#[test]
fn no_match_runs_across_picture() {
    let formula = BlockText {
        start: CharacterCount(0),
        pieces: vec![
            TextPiece::Letters("a".to_string()),
            TextPiece::Picture {
                description: String::new(),
            },
            TextPiece::Letters("b".to_string()),
        ],
    };
    assert_eq!(
        starts_in("ab", std::slice::from_ref(&formula)),
        Vec::<usize>::new()
    );
    assert_eq!(starts_in("b", &[formula]), [2]);
}

#[test]
fn search_never_finds_description_of_picture() {
    let sentence = BlockText {
        start: CharacterCount(0),
        pieces: vec![
            TextPiece::Letters("through ".to_string()),
            TextPiece::Picture {
                description: "terra over terror".to_string(),
            },
            TextPiece::Letters(", a terror".to_string()),
        ],
    };
    assert_eq!(starts_in("terror", &[sentence]), [13]);
}

#[test]
fn text_in_lowercase_finds_any_case() {
    assert_eq!(
        starts_of("arrow", "The Arrow and an arrow, ARROW"),
        [4, 17, 24]
    );
}

#[test]
fn text_with_capital_finds_only_that_exact_case() {
    assert_eq!(starts_of("Arrow", "The Arrow and an arrow, ARROW"), [4]);
}

#[test]
fn text_is_plain_and_no_regular_expression() {
    assert_eq!(starts_of("a.c", "abc a.c"), [4]);
}

#[test]
fn match_counts_characters_and_not_bytes() {
    assert_eq!(starts_of("sand", "caf\u{e9}s and sand"), [10]);
}

#[test]
fn match_ends_where_text_ends() {
    let texts = [letters(100, "the quay")];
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
fn no_match_runs_from_one_block_into_next() {
    let texts = [letters(0, "the quay"), letters(8, "side")];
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
fn empty_text_is_searched_for_nothing() {
    assert_eq!(SearchedText::of(""), None);
}

fn match_at(chapter: usize, start: usize) -> Match {
    Match {
        chapter: ChapterIndex(chapter),
        characters: CharacterCount(start)..CharacterCount(start + 4),
    }
}

fn matches_by_chapter(by_chapter: Vec<Vec<Match>>) -> Matches {
    Matches {
        by_chapter: by_chapter.into_iter().map(Arc::from).collect(),
    }
}

fn place(chapter: usize, distance_from_chapter_start: usize) -> Place {
    Place {
        chapter: ChapterIndex(chapter),
        distance_from_chapter_start: CharacterCount(distance_from_chapter_start),
    }
}

fn matches_in_first_and_last_chapter() -> Matches {
    matches_by_chapter(vec![
        vec![match_at(0, 10)],
        vec![],
        vec![match_at(2, 5), match_at(2, 50)],
    ])
}

#[test]
fn first_match_from_place_is_first_at_or_after_it() {
    let matches = matches_in_first_and_last_chapter();
    assert_eq!(matches.first_from(place(0, 10)), Some(&match_at(0, 10)));
    assert_eq!(matches.first_from(place(0, 11)), Some(&match_at(2, 5)));
    assert_eq!(matches.first_from(place(1, 0)), Some(&match_at(2, 5)));
    assert_eq!(matches.first_from(place(2, 6)), Some(&match_at(2, 50)));
}

#[test]
fn first_match_from_place_after_every_match_is_first_in_book() {
    let matches = matches_in_first_and_last_chapter();
    assert_eq!(matches.first_from(place(2, 51)), Some(&match_at(0, 10)));
}

#[test]
fn search_with_no_match_has_no_first_match() {
    let matches = matches_by_chapter(vec![vec![], vec![]]);
    assert_eq!(matches.first_from(place(0, 0)), None);
}

#[test]
fn every_match_waits_for_chapter_in_work() {
    let search = BookSearch::of(SearchedText::of("quay").unwrap(), ChapterCount(2));
    let in_work = search.take_chapter_to_search().unwrap();
    let other = search.take_chapter_to_search().unwrap();
    assert_eq!(search.take_chapter_to_search(), None);
    search.hold(other, Arc::from([]));
    thread::scope(|scope| {
        let every_match = scope.spawn(|| search.wait_for_every_chapter());
        thread::sleep(TIME_FOR_WAIT_TO_END);
        assert!(!every_match.is_finished());
        search.hold(in_work, Arc::from([match_at(0, 0)]));
        assert_eq!(every_match.join().unwrap().count(), 1);
    });
}
