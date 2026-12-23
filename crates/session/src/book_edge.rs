use std::ops::Range;

use book::ContentsLevel;
use content::{ChapterIndex, CharacterCount, Place};

use crate::chapter_lengths::ChapterLengths;

#[derive(Debug, Clone, PartialEq)]
pub struct BookEdge {
    pub pieces: Vec<Piece>,
    pub marks: Vec<ShownMark>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Piece {
    pub book_share: f32,
    pub read_share: f32,
    pub is_selected: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ShownMark {
    pub letter: char,
    pub piece: PieceIndex,
    pub piece_share: f32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PieceIndex(pub usize);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct EntryPlace {
    pub(crate) level: ContentsLevel,
    pub(crate) place: Option<Place>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct EntryPiece {
    level: ContentsLevel,
    piece: Option<PieceIndex>,
}

pub(crate) struct Pieces {
    starts: Vec<CharacterCount>,
    book_length: CharacterCount,
    entries: Vec<EntryPiece>,
}

fn share(part: CharacterCount, whole: CharacterCount) -> f32 {
    if whole == CharacterCount(0) {
        0.0
    } else {
        part.0 as f32 / whole.0 as f32
    }
}

impl Pieces {
    pub(crate) fn of(entry_places: &[EntryPlace], chapter_lengths: &ChapterLengths) -> Pieces {
        let mut piece_places: Vec<Place> = entry_places
            .iter()
            .filter_map(|entry| entry.place)
            .collect();
        if piece_places.is_empty() {
            piece_places = (0..chapter_lengths.0.len())
                .map(|chapter| Place {
                    chapter: ChapterIndex(chapter),
                    distance_from_chapter_start: CharacterCount(0),
                })
                .collect();
        }
        piece_places.sort();
        piece_places.dedup();
        let entries = entry_places
            .iter()
            .map(|entry| EntryPiece {
                level: entry.level,
                piece: entry
                    .place
                    .and_then(|place| piece_places.binary_search(&place).ok())
                    .map(PieceIndex),
            })
            .collect();
        let mut starts: Vec<CharacterCount> = piece_places
            .iter()
            .map(|place| chapter_lengths.distance_from_book_start(*place))
            .collect();
        if let Some(first_start) = starts.first_mut() {
            *first_start = CharacterCount(0);
        }
        Pieces {
            starts,
            book_length: chapter_lengths.book_length(),
            entries,
        }
    }

    pub(crate) fn edge(
        &self,
        chapter_lengths: &ChapterLengths,
        read_to: Place,
        selected_entry: Option<usize>,
        marks: impl Iterator<Item = (char, Place)>,
    ) -> BookEdge {
        let read_distance = chapter_lengths.distance_from_book_start(read_to);
        let mut is_selected = vec![false; self.starts.len()];
        let selected_entries =
            selected_entry.map_or(&[][..], |entry| self.entry_with_entries_below(entry));
        for piece in selected_entries.iter().filter_map(|entry| entry.piece) {
            is_selected[piece.0] = true;
        }
        let equal_share = 1.0 / self.starts.len().max(1) as f32;
        let pieces = self
            .spans()
            .zip(is_selected)
            .map(|(span, is_selected)| Piece {
                book_share: if self.book_length == CharacterCount(0) {
                    equal_share
                } else {
                    share(length_of(&span), self.book_length)
                },
                read_share: if read_distance >= span.end {
                    1.0
                } else {
                    share(distance_into(&span, read_distance), length_of(&span))
                },
                is_selected,
            })
            .collect();
        let marks = marks
            .map(|(letter, place)| {
                let distance = chapter_lengths.distance_from_book_start(place);
                let piece = self.piece_holding(distance);
                let span = self.spans().nth(piece.0).unwrap_or_default();
                ShownMark {
                    letter,
                    piece,
                    piece_share: share(distance_into(&span, distance), length_of(&span)),
                }
            })
            .collect();
        BookEdge { pieces, marks }
    }

    fn entry_with_entries_below(&self, index: usize) -> &[EntryPiece] {
        let Some(entry) = self
            .entries
            .get(index)
            .filter(|entry| entry.piece.is_some())
        else {
            return &[];
        };
        let entries_below = self
            .entries
            .iter()
            .skip(index + 1)
            .take_while(|below| below.level > entry.level)
            .count();
        &self.entries[index..=index + entries_below]
    }

    fn spans(&self) -> impl Iterator<Item = Range<CharacterCount>> + '_ {
        let ends = self
            .starts
            .iter()
            .skip(1)
            .copied()
            .chain(std::iter::once(self.book_length));
        self.starts
            .iter()
            .copied()
            .zip(ends)
            .map(|(start, end)| start..end)
    }

    fn piece_holding(&self, distance: CharacterCount) -> PieceIndex {
        let pieces_started = self.starts.partition_point(|start| *start <= distance);
        PieceIndex(pieces_started.saturating_sub(1))
    }
}

fn length_of(span: &Range<CharacterCount>) -> CharacterCount {
    CharacterCount(span.end.0.saturating_sub(span.start.0))
}

fn distance_into(span: &Range<CharacterCount>, distance: CharacterCount) -> CharacterCount {
    CharacterCount(distance.min(span.end).0.saturating_sub(span.start.0))
}

#[cfg(test)]
mod tests;
