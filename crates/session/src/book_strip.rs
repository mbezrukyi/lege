use content::{ChapterIndex, Place};

use crate::chapter_lengths::ChapterLengths;

#[derive(Debug, Clone, PartialEq)]
pub struct BookStrip {
    pub pieces: Vec<Piece>,
    pub marks: Vec<MarkOnTheStrip>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Piece {
    pub share_of_the_book: f32,
    pub holds_the_place: bool,
    pub is_selected: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MarkOnTheStrip {
    pub letter: char,
    pub piece: PieceIndex,
    pub share_of_the_piece: f32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PieceIndex(pub usize);

pub(crate) struct PiecesOfTheBook {
    piece_of_each_chapter: Vec<PieceIndex>,
    piece_count: usize,
}

impl PiecesOfTheBook {
    pub(crate) fn one_for_each_chapter(chapter_count: usize) -> PiecesOfTheBook {
        PiecesOfTheBook {
            piece_of_each_chapter: (0..chapter_count).map(PieceIndex).collect(),
            piece_count: chapter_count,
        }
    }

    pub(crate) fn starting_at(
        first_chapter_of_each_piece: &[ChapterIndex],
        chapter_count: usize,
    ) -> PiecesOfTheBook {
        let piece_of_each_chapter = (0..chapter_count)
            .map(|chapter| {
                let mut piece_holding_the_chapter = PieceIndex(0);
                let mut latest_start: Option<ChapterIndex> = None;
                for (piece, first_chapter) in first_chapter_of_each_piece.iter().enumerate() {
                    let starts_later = latest_start.is_none_or(|start| *first_chapter > start);
                    if first_chapter.0 <= chapter && starts_later {
                        latest_start = Some(*first_chapter);
                        piece_holding_the_chapter = PieceIndex(piece);
                    }
                }
                piece_holding_the_chapter
            })
            .collect();
        PiecesOfTheBook {
            piece_of_each_chapter,
            piece_count: first_chapter_of_each_piece.len(),
        }
    }

    pub(crate) fn piece_holding(&self, chapter: ChapterIndex) -> PieceIndex {
        self.piece_of_each_chapter
            .get(chapter.0)
            .copied()
            .unwrap_or(PieceIndex(self.piece_count.saturating_sub(1)))
    }

    pub(crate) fn strip(
        &self,
        chapter_lengths: Option<&ChapterLengths>,
        place: Place,
        selected: Option<PieceIndex>,
        marks: impl Iterator<Item = (char, Place)>,
    ) -> BookStrip {
        let length_of_each_piece = self.length_of_each_piece(chapter_lengths);
        let length_of_the_book: usize = length_of_each_piece.iter().sum();
        let piece_holding_the_place = self.piece_holding(place.chapter);
        let pieces = length_of_each_piece
            .iter()
            .enumerate()
            .map(|(piece, length)| Piece {
                share_of_the_book: if length_of_the_book == 0 {
                    1.0 / self.piece_count.max(1) as f32
                } else {
                    *length as f32 / length_of_the_book as f32
                },
                holds_the_place: PieceIndex(piece) == piece_holding_the_place,
                is_selected: Some(PieceIndex(piece)) == selected,
            })
            .collect();
        let marks = marks
            .map(|(letter, place_of_the_mark)| {
                let piece = self.piece_holding(place_of_the_mark.chapter);
                let length_of_the_piece = length_of_each_piece.get(piece.0).copied().unwrap_or(0);
                let characters_before_the_mark =
                    self.characters_into_its_piece(chapter_lengths, place_of_the_mark);
                MarkOnTheStrip {
                    letter,
                    piece,
                    share_of_the_piece: if length_of_the_piece == 0 {
                        0.0
                    } else {
                        characters_before_the_mark.min(length_of_the_piece) as f32
                            / length_of_the_piece as f32
                    },
                }
            })
            .collect();
        BookStrip { pieces, marks }
    }

    fn length_of_each_piece(&self, chapter_lengths: Option<&ChapterLengths>) -> Vec<usize> {
        let mut length_of_each_piece = vec![0; self.piece_count];
        let Some(chapter_lengths) = chapter_lengths else {
            return length_of_each_piece;
        };
        for (piece, length) in self.piece_of_each_chapter.iter().zip(&chapter_lengths.0) {
            if let Some(length_of_the_piece) = length_of_each_piece.get_mut(piece.0) {
                *length_of_the_piece += length.0;
            }
        }
        length_of_each_piece
    }

    fn characters_into_its_piece(
        &self,
        chapter_lengths: Option<&ChapterLengths>,
        place: Place,
    ) -> usize {
        let Some(chapter_lengths) = chapter_lengths else {
            return 0;
        };
        let piece = self.piece_holding(place.chapter);
        let characters_in_earlier_chapters: usize = self
            .piece_of_each_chapter
            .iter()
            .zip(&chapter_lengths.0)
            .take(place.chapter.0)
            .filter(|(piece_of_the_chapter, _)| **piece_of_the_chapter == piece)
            .map(|(_, length)| length.0)
            .sum();
        let length_of_the_chapter = chapter_lengths
            .0
            .get(place.chapter.0)
            .map_or(0, |length| length.0);
        characters_in_earlier_chapters
            + place
                .characters_from_chapter_start
                .0
                .min(length_of_the_chapter)
    }
}

#[cfg(test)]
mod tests;
