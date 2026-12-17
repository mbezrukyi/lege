use content::{ChapterIndex, CharacterCount, Place};

use crate::chapter_lengths::ChapterLengths;

#[derive(Debug, Clone, PartialEq)]
pub struct BookStrip {
    pub pieces: Vec<Piece>,
    pub marks: Vec<ShownMark>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Piece {
    pub book_share: f32,
    pub holds_place: bool,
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

pub(crate) struct Pieces {
    chapter_pieces: Vec<PieceIndex>,
    piece_count: usize,
}

impl Pieces {
    pub(crate) fn one_for_each_chapter(chapter_count: usize) -> Pieces {
        Pieces {
            chapter_pieces: (0..chapter_count).map(PieceIndex).collect(),
            piece_count: chapter_count,
        }
    }

    pub(crate) fn starting_at(first_chapters: &[ChapterIndex], chapter_count: usize) -> Pieces {
        let chapter_pieces = (0..chapter_count)
            .map(|chapter| {
                let mut piece_holding_chapter = PieceIndex(0);
                let mut latest_start: Option<ChapterIndex> = None;
                for (piece, first_chapter) in first_chapters.iter().enumerate() {
                    let starts_later = latest_start.is_none_or(|start| *first_chapter > start);
                    if first_chapter.0 <= chapter && starts_later {
                        latest_start = Some(*first_chapter);
                        piece_holding_chapter = PieceIndex(piece);
                    }
                }
                piece_holding_chapter
            })
            .collect();
        Pieces {
            chapter_pieces,
            piece_count: first_chapters.len(),
        }
    }

    pub(crate) fn piece_holding(&self, chapter: ChapterIndex) -> PieceIndex {
        self.chapter_pieces
            .get(chapter.0)
            .copied()
            .unwrap_or(PieceIndex(self.piece_count.saturating_sub(1)))
    }

    pub(crate) fn strip(
        &self,
        chapter_lengths: &ChapterLengths,
        place: Place,
        selected: Option<PieceIndex>,
        marks: impl Iterator<Item = (char, Place)>,
    ) -> BookStrip {
        let piece_lengths = self.piece_lengths(chapter_lengths);
        let book_length: CharacterCount = piece_lengths.iter().copied().sum();
        let piece_holding_place = self.piece_holding(place.chapter);
        let pieces = piece_lengths
            .iter()
            .enumerate()
            .map(|(piece, length)| Piece {
                book_share: if book_length == CharacterCount(0) {
                    1.0 / self.piece_count.max(1) as f32
                } else {
                    length.0 as f32 / book_length.0 as f32
                },
                holds_place: PieceIndex(piece) == piece_holding_place,
                is_selected: Some(PieceIndex(piece)) == selected,
            })
            .collect();
        let marks = marks
            .map(|(letter, mark_place)| {
                let piece = self.piece_holding(mark_place.chapter);
                let piece_length = piece_lengths.get(piece.0).copied().unwrap_or_default();
                let distance_into_piece = self.distance_into_piece(chapter_lengths, mark_place);
                ShownMark {
                    letter,
                    piece,
                    piece_share: if piece_length == CharacterCount(0) {
                        0.0
                    } else {
                        distance_into_piece.min(piece_length).0 as f32 / piece_length.0 as f32
                    },
                }
            })
            .collect();
        BookStrip { pieces, marks }
    }

    fn piece_lengths(&self, chapter_lengths: &ChapterLengths) -> Vec<CharacterCount> {
        let mut piece_lengths = vec![CharacterCount(0); self.piece_count];
        for (piece, chapter_length) in self.chapter_pieces.iter().zip(&chapter_lengths.0) {
            if let Some(piece_length) = piece_lengths.get_mut(piece.0) {
                *piece_length += *chapter_length;
            }
        }
        piece_lengths
    }

    fn distance_into_piece(
        &self,
        chapter_lengths: &ChapterLengths,
        place: Place,
    ) -> CharacterCount {
        let piece = self.piece_holding(place.chapter);
        let earlier_chapters_length: CharacterCount = self
            .chapter_pieces
            .iter()
            .zip(&chapter_lengths.0)
            .take(place.chapter.0)
            .filter(|(chapter_piece, _)| **chapter_piece == piece)
            .map(|(_, length)| *length)
            .sum();
        let chapter_length = chapter_lengths
            .0
            .get(place.chapter.0)
            .copied()
            .unwrap_or_default();
        earlier_chapters_length + place.distance_from_chapter_start.min(chapter_length)
    }
}

#[cfg(test)]
mod tests;
