use gpui::{Div, ParentElement, Pixels, Rems, SharedString, Styled, div, px, rems};
use session::BookStrip;

use super::SIDE_PADDING;
use crate::theme::Colours;

const HEIGHT: Pixels = px(8.0);
const VERTICAL_PADDING: Pixels = px(10.0);
const PIECE_GAP: Pixels = px(2.0);
const LEAST_PIECE_WIDTH: Pixels = px(3.0);
const MARKS_HEIGHT: Pixels = px(16.0);
const MARK_LETTER_SIZE: Rems = rems(11.0 / 14.0);
const HALF_MARK_WIDTH: Pixels = px(3.0);

pub(super) fn drawn(book_strip: &BookStrip, colours: &Colours, width: Pixels) -> Div {
    let piece_count = book_strip.pieces.len().max(1) as f32;
    let is_room_for_gaps = (LEAST_PIECE_WIDTH + PIECE_GAP) * piece_count <= width;
    let gap = if is_room_for_gaps {
        PIECE_GAP
    } else {
        Pixels::ZERO
    };
    let pieces_width = width - gap * (piece_count - 1.0);
    let least_piece_width = LEAST_PIECE_WIDTH.min(pieces_width / piece_count);
    let width_shared_by_length = pieces_width - least_piece_width * piece_count;
    let piece_widths: Vec<Pixels> = book_strip
        .pieces
        .iter()
        .map(|piece| least_piece_width + width_shared_by_length * piece.book_share)
        .collect();
    let pieces = book_strip
        .pieces
        .iter()
        .zip(&piece_widths)
        .map(|(piece, piece_width)| {
            let drawn_piece = div()
                .flex_none()
                .w(*piece_width)
                .h_full()
                .bg(if piece.holds_place {
                    colours.text
                } else {
                    colours.grey_fill
                });
            if piece.is_selected {
                drawn_piece.border_1().border_color(colours.accent)
            } else {
                drawn_piece
            }
        });
    let marks = book_strip.marks.iter().map(|mark| {
        let piece_left: Pixels = piece_widths
            .iter()
            .take(mark.piece.0)
            .map(|piece_width| *piece_width + gap)
            .sum();
        let piece_width = piece_widths
            .get(mark.piece.0)
            .copied()
            .unwrap_or(Pixels::ZERO);
        let left = piece_left + piece_width * mark.piece_share;
        div()
            .absolute()
            .top_0()
            .left((left - HALF_MARK_WIDTH).max(Pixels::ZERO))
            .child(SharedString::new(mark.letter.to_string()))
    });
    let mark_letters = (!book_strip.marks.is_empty()).then(|| {
        div()
            .relative()
            .h(MARKS_HEIGHT)
            .text_size(MARK_LETTER_SIZE)
            .text_color(colours.accent)
            .children(marks)
    });
    div()
        .flex()
        .flex_col()
        .px(SIDE_PADDING)
        .py(VERTICAL_PADDING)
        .children(mark_letters)
        .child(div().flex().gap(gap).h(HEIGHT).children(pieces))
}
