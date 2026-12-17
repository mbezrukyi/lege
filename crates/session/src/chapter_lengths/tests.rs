use content::{ChapterIndex, CharacterCount, Place};

use super::ChapterLengths;
use crate::percent::Percent;

fn lengths(character_counts: &[usize]) -> ChapterLengths {
    ChapterLengths(
        character_counts
            .iter()
            .copied()
            .map(CharacterCount)
            .collect(),
    )
}

fn place(chapter: usize, distance_from_chapter_start: usize) -> Place {
    Place {
        chapter: ChapterIndex(chapter),
        distance_from_chapter_start: CharacterCount(distance_from_chapter_start),
    }
}

fn place_at(lengths: &ChapterLengths, percent: usize) -> Place {
    lengths.place_at(Percent::of(percent).unwrap())
}

#[test]
fn percent_counts_characters_in_whole_book() {
    let lengths = lengths(&[100, 300, 600]);
    assert_eq!(place_at(&lengths, 0), place(0, 0));
    assert_eq!(place_at(&lengths, 5), place(0, 50));
    assert_eq!(place_at(&lengths, 10), place(1, 0));
    assert_eq!(place_at(&lengths, 25), place(1, 150));
    assert_eq!(place_at(&lengths, 70), place(2, 300));
    assert_eq!(place_at(&lengths, 100), place(2, 600));
}

#[test]
fn no_percent_falls_in_chapter_with_no_length() {
    let lengths = lengths(&[0, 100, 0, 100, 0]);
    assert_eq!(place_at(&lengths, 0), place(1, 0));
    assert_eq!(place_at(&lengths, 50), place(3, 0));
    assert_eq!(place_at(&lengths, 100), place(3, 100));
}

#[test]
fn book_with_no_length_has_every_percent_at_its_start() {
    assert_eq!(place_at(&lengths(&[0, 0]), 50), place(0, 0));
    assert_eq!(place_at(&lengths(&[]), 50), place(0, 0));
}
