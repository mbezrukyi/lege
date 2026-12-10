use content::{ChapterIndex, CharacterCount, Place};

use super::{ChapterLengths, Percent};

fn lengths(of_chapters: &[usize]) -> ChapterLengths {
    ChapterLengths(of_chapters.iter().copied().map(CharacterCount).collect())
}

fn place(chapter: usize, characters: usize) -> Place {
    Place {
        chapter: ChapterIndex(chapter),
        characters_from_chapter_start: CharacterCount(characters),
    }
}

fn place_at(lengths: &ChapterLengths, percent: usize) -> Place {
    lengths.place_at(Percent::of(percent).unwrap())
}

#[test]
fn a_percent_is_a_number_up_to_100() {
    assert!(Percent::of(0).is_some());
    assert!(Percent::of(100).is_some());
    assert!(Percent::of(101).is_none());
}

#[test]
fn a_percent_is_counted_in_the_characters_of_the_whole_book() {
    let lengths = lengths(&[100, 300, 600]);
    assert_eq!(place_at(&lengths, 0), place(0, 0));
    assert_eq!(place_at(&lengths, 5), place(0, 50));
    assert_eq!(place_at(&lengths, 10), place(1, 0));
    assert_eq!(place_at(&lengths, 25), place(1, 150));
    assert_eq!(place_at(&lengths, 70), place(2, 300));
    assert_eq!(place_at(&lengths, 100), place(2, 600));
}

#[test]
fn a_chapter_with_no_length_is_never_the_place_of_a_percent() {
    let lengths = lengths(&[0, 100, 0, 100, 0]);
    assert_eq!(place_at(&lengths, 0), place(1, 0));
    assert_eq!(place_at(&lengths, 50), place(3, 0));
    assert_eq!(place_at(&lengths, 100), place(3, 100));
}

#[test]
fn a_book_with_no_length_has_every_percent_at_its_start() {
    assert_eq!(place_at(&lengths(&[0, 0]), 50), place(0, 0));
    assert_eq!(place_at(&lengths(&[]), 50), place(0, 0));
}
