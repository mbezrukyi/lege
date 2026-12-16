use content::{ChapterIndex, CharacterCount, Place};

use super::{MarkOnTheStrip, PieceIndex, PiecesOfTheBook};
use crate::chapter_lengths::ChapterLengths;

fn lengths(characters_of_each_chapter: &[usize]) -> ChapterLengths {
    ChapterLengths(
        characters_of_each_chapter
            .iter()
            .map(|characters| CharacterCount(*characters))
            .collect(),
    )
}

fn place(chapter: usize, characters: usize) -> Place {
    Place {
        chapter: ChapterIndex(chapter),
        characters_from_chapter_start: CharacterCount(characters),
    }
}

fn shares(pieces: &PiecesOfTheBook, chapter_lengths: &ChapterLengths) -> Vec<f32> {
    pieces
        .strip(chapter_lengths, place(0, 0), None, std::iter::empty())
        .pieces
        .iter()
        .map(|piece| piece.share_of_the_book)
        .collect()
}

#[test]
fn a_piece_is_as_long_as_the_chapters_from_its_start_to_the_next_piece() {
    let pieces = PiecesOfTheBook::starting_at(&[ChapterIndex(1), ChapterIndex(3)], 5);
    let chapter_lengths = lengths(&[10, 20, 30, 25, 15]);
    assert_eq!(shares(&pieces, &chapter_lengths), [0.6, 0.4]);
}

#[test]
fn the_chapters_before_the_first_piece_belong_to_it() {
    let pieces = PiecesOfTheBook::starting_at(&[ChapterIndex(2), ChapterIndex(3)], 4);
    assert_eq!(pieces.piece_holding(ChapterIndex(0)), PieceIndex(0));
    assert_eq!(pieces.piece_holding(ChapterIndex(3)), PieceIndex(1));
}

#[test]
fn pieces_are_equal_in_book_with_no_length() {
    let pieces = PiecesOfTheBook::one_for_each_chapter(4);
    assert_eq!(
        shares(&pieces, &lengths(&[0, 0, 0, 0])),
        [0.25, 0.25, 0.25, 0.25]
    );
}

#[test]
fn a_piece_of_only_chapters_with_no_length_has_no_share() {
    let pieces = PiecesOfTheBook::one_for_each_chapter(3);
    let chapter_lengths = lengths(&[50, 0, 50]);
    assert_eq!(shares(&pieces, &chapter_lengths), [0.5, 0.0, 0.5]);
}

#[test]
fn two_pieces_that_start_in_one_chapter_give_it_to_the_first() {
    let pieces = PiecesOfTheBook::starting_at(&[ChapterIndex(0), ChapterIndex(0)], 2);
    let chapter_lengths = lengths(&[10, 30]);
    assert_eq!(shares(&pieces, &chapter_lengths), [1.0, 0.0]);
}

#[test]
fn the_piece_of_the_place_and_the_selected_piece_are_told_apart() {
    let pieces = PiecesOfTheBook::one_for_each_chapter(3);
    let strip = pieces.strip(
        &lengths(&[10, 10, 10]),
        place(1, 0),
        Some(PieceIndex(2)),
        std::iter::empty(),
    );
    let holds_the_place: Vec<bool> = strip
        .pieces
        .iter()
        .map(|piece| piece.holds_the_place)
        .collect();
    let is_selected: Vec<bool> = strip.pieces.iter().map(|piece| piece.is_selected).collect();
    assert_eq!(holds_the_place, [false, true, false]);
    assert_eq!(is_selected, [false, false, true]);
}

#[test]
fn a_mark_sits_in_its_piece_as_far_as_its_place_is_into_it() {
    let pieces = PiecesOfTheBook::starting_at(&[ChapterIndex(0), ChapterIndex(1)], 3);
    let chapter_lengths = lengths(&[10, 30, 10]);
    let strip = pieces.strip(
        &chapter_lengths,
        place(0, 0),
        None,
        [('a', place(2, 5)), ('b', place(0, 0))].into_iter(),
    );
    assert_eq!(
        strip.marks,
        [
            MarkOnTheStrip {
                letter: 'a',
                piece: PieceIndex(1),
                share_of_the_piece: 0.875,
            },
            MarkOnTheStrip {
                letter: 'b',
                piece: PieceIndex(0),
                share_of_the_piece: 0.0,
            },
        ]
    );
}
