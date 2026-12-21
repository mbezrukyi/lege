use book::ContentsLevel;
use content::{ChapterIndex, CharacterCount, Place};

use super::{BookEdge, EntryPlace, PieceIndex, Pieces, ShownMark};
use crate::chapter_lengths::ChapterLengths;

const BOOK_START: Place = Place {
    chapter: ChapterIndex(0),
    distance_from_chapter_start: CharacterCount(0),
};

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

fn entry(level: usize, place: Place) -> EntryPlace {
    EntryPlace {
        level: ContentsLevel(level),
        place: Some(place),
    }
}

fn entry_with_no_chapter(level: usize) -> EntryPlace {
    EntryPlace {
        level: ContentsLevel(level),
        place: None,
    }
}

fn edge(
    entries: &[EntryPlace],
    chapter_lengths: &ChapterLengths,
    read_to: Place,
    selected_entry: Option<usize>,
) -> BookEdge {
    Pieces::of(entries, chapter_lengths).edge(
        chapter_lengths,
        read_to,
        selected_entry,
        std::iter::empty(),
    )
}

fn shares(book_edge: &BookEdge) -> Vec<f32> {
    book_edge
        .pieces
        .iter()
        .map(|piece| piece.book_share)
        .collect()
}

fn read_shares(book_edge: &BookEdge) -> Vec<f32> {
    book_edge
        .pieces
        .iter()
        .map(|piece| piece.read_share)
        .collect()
}

fn selected_pieces(book_edge: &BookEdge) -> Vec<usize> {
    book_edge
        .pieces
        .iter()
        .enumerate()
        .filter(|(_, piece)| piece.is_selected)
        .map(|(index, _)| index)
        .collect()
}

#[test]
fn every_entry_of_any_level_has_piece_as_long_as_text_from_it_to_next_entry() {
    let entries = [
        entry(0, place(0, 0)),
        entry(1, place(1, 0)),
        entry(2, place(1, 40)),
        entry(1, place(2, 0)),
        entry(0, place(3, 0)),
    ];
    let book_edge = edge(&entries, &lengths(&[10, 50, 30, 10]), BOOK_START, None);
    assert_eq!(shares(&book_edge), [0.1, 0.4, 0.1, 0.3, 0.1]);
}

#[test]
fn selected_entry_is_selected_with_entries_below_it_and_not_with_next_one_at_its_level() {
    let entries = [
        entry(0, place(0, 0)),
        entry(1, place(1, 0)),
        entry(2, place(1, 40)),
        entry(1, place(2, 0)),
        entry(0, place(3, 0)),
    ];
    let chapter_lengths = lengths(&[10, 50, 30, 10]);
    let selected_with_entry = |selected| {
        selected_pieces(&edge(
            &entries,
            &chapter_lengths,
            BOOK_START,
            Some(selected),
        ))
    };
    assert_eq!(selected_with_entry(0), [0, 1, 2, 3]);
    assert_eq!(selected_with_entry(1), [1, 2]);
    assert_eq!(selected_with_entry(2), [2]);
    assert_eq!(selected_with_entry(4), [4]);
}

#[test]
fn entry_that_holds_all_others_has_only_text_up_to_next_entry_and_is_selected_with_all() {
    let entries = [
        entry(0, place(0, 0)),
        entry(1, place(1, 0)),
        entry(1, place(2, 0)),
        entry(1, place(3, 0)),
    ];
    let chapter_lengths = lengths(&[5, 40, 40, 15]);
    let book_edge = edge(&entries, &chapter_lengths, BOOK_START, Some(0));
    assert_eq!(shares(&book_edge), [0.05, 0.4, 0.4, 0.15]);
    assert_eq!(selected_pieces(&book_edge), [0, 1, 2, 3]);
}

#[test]
fn pieces_stand_in_order_of_text_when_entries_are_listed_in_another_order() {
    let entries = [
        entry(0, place(2, 0)),
        entry(0, place(0, 0)),
        entry(0, place(1, 0)),
    ];
    let chapter_lengths = lengths(&[20, 30, 50]);
    let book_edge = edge(&entries, &chapter_lengths, BOOK_START, Some(0));
    assert_eq!(shares(&book_edge), [0.2, 0.3, 0.5]);
    assert_eq!(selected_pieces(&book_edge), [2]);
}

#[test]
fn entries_that_start_at_one_place_share_one_piece() {
    let entries = [
        entry(0, place(0, 0)),
        entry(0, place(1, 0)),
        entry(1, place(1, 0)),
        entry(0, place(2, 0)),
    ];
    let chapter_lengths = lengths(&[20, 30, 50]);
    assert_eq!(
        shares(&edge(&entries, &chapter_lengths, BOOK_START, None)),
        [0.2, 0.3, 0.5]
    );
    for selected in [1, 2] {
        let book_edge = edge(&entries, &chapter_lengths, BOOK_START, Some(selected));
        assert_eq!(selected_pieces(&book_edge), [1], "entry {selected}");
    }
}

#[test]
fn entry_that_leads_to_no_chapter_has_no_piece_and_selects_none() {
    let entries = [
        entry(0, place(0, 0)),
        entry_with_no_chapter(0),
        entry_with_no_chapter(1),
        entry(0, place(1, 0)),
    ];
    let chapter_lengths = lengths(&[40, 60]);
    assert_eq!(
        shares(&edge(&entries, &chapter_lengths, BOOK_START, None)),
        [0.4, 0.6]
    );
    for selected in [1, 2] {
        let book_edge = edge(&entries, &chapter_lengths, BOOK_START, Some(selected));
        assert_eq!(
            selected_pieces(&book_edge),
            [] as [usize; 0],
            "entry {selected}"
        );
    }
}

#[test]
fn book_with_no_table_of_contents_or_no_entry_that_leads_to_chapter_has_piece_for_each_chapter() {
    let chapter_lengths = lengths(&[25, 25, 50]);
    let no_entries = edge(&[], &chapter_lengths, BOOK_START, None);
    let no_entry_with_chapter = edge(
        &[entry_with_no_chapter(0), entry_with_no_chapter(1)],
        &chapter_lengths,
        BOOK_START,
        Some(0),
    );
    assert_eq!(shares(&no_entries), [0.25, 0.25, 0.5]);
    assert_eq!(shares(&no_entry_with_chapter), [0.25, 0.25, 0.5]);
    assert_eq!(selected_pieces(&no_entry_with_chapter), [] as [usize; 0]);
}

#[test]
fn text_before_first_entry_belongs_to_first_piece() {
    let entries = [entry(0, place(1, 10)), entry(0, place(2, 0))];
    let book_edge = edge(&entries, &lengths(&[10, 30, 60]), BOOK_START, None);
    assert_eq!(shares(&book_edge), [0.4, 0.6]);
}

#[test]
fn pieces_before_place_are_read_and_piece_holding_it_is_read_up_to_it() {
    let entries = [
        entry(0, place(0, 0)),
        entry(0, place(1, 0)),
        entry(0, place(2, 0)),
    ];
    let chapter_lengths = lengths(&[20, 40, 40]);
    let book_edge = edge(&entries, &chapter_lengths, place(1, 10), None);
    assert_eq!(read_shares(&book_edge), [1.0, 0.25, 0.0]);
    let read_to_end = edge(&entries, &chapter_lengths, place(2, 40), None);
    assert_eq!(read_shares(&read_to_end), [1.0, 1.0, 1.0]);
}

#[test]
fn single_entry_shows_how_far_book_is_read() {
    let entries = [entry(0, place(0, 0))];
    let book_edge = edge(&entries, &lengths(&[30, 70]), place(1, 10), Some(0));
    assert_eq!(read_shares(&book_edge), [0.4]);
    assert_eq!(selected_pieces(&book_edge), [0]);
}

#[test]
fn piece_whose_text_is_empty_has_no_share_and_is_read_once_place_reaches_it() {
    let chapter_lengths = lengths(&[50, 0, 50]);
    let book_edge = edge(&[], &chapter_lengths, place(2, 0), None);
    assert_eq!(shares(&book_edge), [0.5, 0.0, 0.5]);
    assert_eq!(read_shares(&book_edge), [1.0, 1.0, 0.0]);
}

#[test]
fn pieces_are_equal_in_book_with_no_length() {
    let book_edge = edge(&[], &lengths(&[0, 0, 0, 0]), BOOK_START, None);
    assert_eq!(shares(&book_edge), [0.25, 0.25, 0.25, 0.25]);
}

#[test]
fn mark_sits_in_its_piece_as_far_as_its_place_is_into_it() {
    let entries = [entry(0, place(0, 0)), entry(0, place(1, 0))];
    let chapter_lengths = lengths(&[10, 30, 10]);
    let book_edge = Pieces::of(&entries, &chapter_lengths).edge(
        &chapter_lengths,
        BOOK_START,
        None,
        [('a', place(2, 5)), ('b', place(0, 0))].into_iter(),
    );
    assert_eq!(
        book_edge.marks,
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
