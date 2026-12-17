use content::{ChapterIndex, CharacterCount, Place};

use super::{PieceIndex, Pieces, ShownMark};
use crate::chapter_lengths::ChapterLengths;

fn lengths(character_counts: &[usize]) -> ChapterLengths {
    ChapterLengths(
        character_counts
            .iter()
            .map(|characters| CharacterCount(*characters))
            .collect(),
    )
}

fn place(chapter: usize, distance_from_chapter_start: usize) -> Place {
    Place {
        chapter: ChapterIndex(chapter),
        distance_from_chapter_start: CharacterCount(distance_from_chapter_start),
    }
}

fn shares(pieces: &Pieces, chapter_lengths: &ChapterLengths) -> Vec<f32> {
    pieces
        .strip(chapter_lengths, place(0, 0), None, std::iter::empty())
        .pieces
        .iter()
        .map(|piece| piece.book_share)
        .collect()
}

#[test]
fn piece_is_as_long_as_chapters_from_its_start_to_next_piece() {
    let pieces = Pieces::starting_at(&[ChapterIndex(1), ChapterIndex(3)], 5);
    let chapter_lengths = lengths(&[10, 20, 30, 25, 15]);
    assert_eq!(shares(&pieces, &chapter_lengths), [0.6, 0.4]);
}

#[test]
fn chapters_before_first_piece_belong_to_it() {
    let pieces = Pieces::starting_at(&[ChapterIndex(2), ChapterIndex(3)], 4);
    assert_eq!(pieces.piece_holding(ChapterIndex(0)), PieceIndex(0));
    assert_eq!(pieces.piece_holding(ChapterIndex(3)), PieceIndex(1));
}

#[test]
fn pieces_are_equal_in_book_with_no_length() {
    let pieces = Pieces::one_for_each_chapter(4);
    assert_eq!(
        shares(&pieces, &lengths(&[0, 0, 0, 0])),
        [0.25, 0.25, 0.25, 0.25]
    );
}

#[test]
fn piece_whose_chapters_have_no_length_has_no_share() {
    let pieces = Pieces::one_for_each_chapter(3);
    let chapter_lengths = lengths(&[50, 0, 50]);
    assert_eq!(shares(&pieces, &chapter_lengths), [0.5, 0.0, 0.5]);
}

#[test]
fn two_pieces_that_start_in_one_chapter_give_it_to_first() {
    let pieces = Pieces::starting_at(&[ChapterIndex(0), ChapterIndex(0)], 2);
    let chapter_lengths = lengths(&[10, 30]);
    assert_eq!(shares(&pieces, &chapter_lengths), [1.0, 0.0]);
}

#[test]
fn piece_holding_place_and_selected_piece_are_told_apart() {
    let pieces = Pieces::one_for_each_chapter(3);
    let strip = pieces.strip(
        &lengths(&[10, 10, 10]),
        place(1, 0),
        Some(PieceIndex(2)),
        std::iter::empty(),
    );
    let holds_place: Vec<bool> = strip.pieces.iter().map(|piece| piece.holds_place).collect();
    let is_selected: Vec<bool> = strip.pieces.iter().map(|piece| piece.is_selected).collect();
    assert_eq!(holds_place, [false, true, false]);
    assert_eq!(is_selected, [false, false, true]);
}

#[test]
fn mark_sits_in_its_piece_as_far_as_its_place_is_into_it() {
    let pieces = Pieces::starting_at(&[ChapterIndex(0), ChapterIndex(1)], 3);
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
            ShownMark {
                letter: 'a',
                piece: PieceIndex(1),
                piece_share: 0.875,
            },
            ShownMark {
                letter: 'b',
                piece: PieceIndex(0),
                piece_share: 0.0,
            },
        ]
    );
}
