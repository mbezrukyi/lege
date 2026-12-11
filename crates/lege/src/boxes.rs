use gpui::{Div, ParentElement, SharedString, Styled, div, px};
use session::{BookStrip, ContentsRow, PositionBox, ShownBox, TableOfContents};

use crate::reader_window::height_of_a_row;
use crate::theme::Colours;

const WIDTH_OF_A_BOX: f32 = 520.0;
const LEAST_GAP_BETWEEN_A_BOX_AND_THE_WINDOW: f32 = 24.0;
const BORDER_OF_A_BOX: f32 = 1.0;
const CORNER_RADIUS_OF_A_BOX: f32 = 8.0;
const PADDING_AT_THE_SIDES_OF_A_BOX: f32 = 16.0;
const PADDING_ABOVE_AND_BELOW_A_BOX: f32 = 8.0;
const INDENT_OF_A_LEVEL: f32 = 16.0;
const HEIGHT_OF_THE_BOOK_STRIP: f32 = 8.0;
const GAP_AROUND_THE_BOOK_STRIP: f32 = 10.0;
const GAP_BETWEEN_TWO_PIECES: f32 = 2.0;
const WIDTH_OF_THE_THINNEST_PIECE: f32 = 3.0;
const HEIGHT_OF_THE_MARKS: f32 = 16.0;
const TEXT_SIZE_OF_A_MARK: f32 = 11.0;
const HALF_THE_WIDTH_OF_A_MARK: f32 = 3.0;
const SIGN_OF_PERCENT: char = '%';

pub(crate) fn box_over_the_dimmed_page(
    shown_box: ShownBox<'_>,
    colours: &Colours,
    window_width: gpui::Pixels,
) -> Div {
    let width = WIDTH_OF_A_BOX
        .min(f32::from(window_width) - 2.0 * LEAST_GAP_BETWEEN_A_BOX_AND_THE_WINDOW)
        .max(0.0);
    let width_inside = (width - 2.0 * (BORDER_OF_A_BOX + PADDING_AT_THE_SIDES_OF_A_BOX)).max(0.0);
    let parts = match shown_box {
        ShownBox::TableOfContents(table_of_contents) => {
            parts_of_the_table_of_contents(table_of_contents, colours, width_inside)
        }
        ShownBox::Position(position_box) => {
            parts_of_the_position_box(position_box, colours, width_inside)
        }
    };
    div()
        .absolute()
        .inset_0()
        .flex()
        .items_center()
        .justify_center()
        .bg(colours.dimming_of_the_page_under_a_box())
        .child(
            div()
                .w(px(width))
                .flex()
                .flex_col()
                .py(px(PADDING_ABOVE_AND_BELOW_A_BOX))
                .bg(colours.box_fill)
                .border_1()
                .border_color(colours.hairline)
                .rounded(px(CORNER_RADIUS_OF_A_BOX))
                .text_color(colours.text)
                .children(parts),
        )
}

fn parts_of_the_table_of_contents(
    table_of_contents: TableOfContents<'_>,
    colours: &Colours,
    width_inside: f32,
) -> Vec<Div> {
    let mut parts = vec![book_strip(
        &table_of_contents.book_strip,
        colours,
        width_inside,
    )];
    parts.extend(
        table_of_contents
            .shown_rows
            .iter()
            .map(|row| row_of_the_table_of_contents(row, colours)),
    );
    parts
}

fn row_of_the_table_of_contents(row: &ContentsRow<'_>, colours: &Colours) -> Div {
    let indent = INDENT_OF_A_LEVEL * row.level.0 as f32;
    let row_of_the_box = div()
        .flex()
        .items_center()
        .h(height_of_a_row())
        .pl(px(PADDING_AT_THE_SIDES_OF_A_BOX + indent))
        .pr(px(PADDING_AT_THE_SIDES_OF_A_BOX))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .truncate()
                .child(SharedString::new(row.name)),
        );
    if row.is_selected {
        row_of_the_box.bg(colours.selected_row)
    } else {
        row_of_the_box
    }
}

fn parts_of_the_position_box(
    position_box: PositionBox<'_>,
    colours: &Colours,
    width_inside: f32,
) -> Vec<Div> {
    let percent = position_box.percent.map(|percent| {
        div()
            .flex_none()
            .text_color(colours.grey_text)
            .child(SharedString::new(format!("{percent}{SIGN_OF_PERCENT}")))
    });
    let chapter_and_percent = div()
        .flex()
        .items_center()
        .justify_between()
        .gap(px(PADDING_AT_THE_SIDES_OF_A_BOX))
        .h(height_of_a_row())
        .px(px(PADDING_AT_THE_SIDES_OF_A_BOX))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .truncate()
                .child(SharedString::new(position_box.chapter_name)),
        )
        .children(percent);
    vec![
        chapter_and_percent,
        book_strip(&position_box.book_strip, colours, width_inside),
    ]
}

fn book_strip(book_strip: &BookStrip, colours: &Colours, width: f32) -> Div {
    let piece_count = book_strip.pieces.len().max(1) as f32;
    let is_room_for_gaps =
        piece_count * (WIDTH_OF_THE_THINNEST_PIECE + GAP_BETWEEN_TWO_PIECES) <= width;
    let gap = if is_room_for_gaps {
        GAP_BETWEEN_TWO_PIECES
    } else {
        0.0
    };
    let width_of_all_pieces = width - gap * (piece_count - 1.0);
    let width_of_the_thinnest_piece =
        WIDTH_OF_THE_THINNEST_PIECE.min(width_of_all_pieces / piece_count);
    let width_shared_by_length = width_of_all_pieces - piece_count * width_of_the_thinnest_piece;
    let width_of_each_piece: Vec<f32> = book_strip
        .pieces
        .iter()
        .map(|piece| width_of_the_thinnest_piece + piece.share_of_the_book * width_shared_by_length)
        .collect();
    let pieces =
        book_strip
            .pieces
            .iter()
            .zip(&width_of_each_piece)
            .map(|(piece, width_of_the_piece)| {
                let drawn_piece = div().flex_none().w(px(*width_of_the_piece)).h_full().bg(
                    if piece.holds_the_place {
                        colours.text
                    } else {
                        colours.hairline
                    },
                );
                if piece.is_selected {
                    drawn_piece.border_1().border_color(colours.accent)
                } else {
                    drawn_piece
                }
            });
    let marks = book_strip.marks.iter().map(|mark| {
        let left_of_the_piece: f32 = width_of_each_piece
            .iter()
            .take(mark.piece.0)
            .map(|width_of_the_piece| width_of_the_piece + gap)
            .sum();
        let width_of_the_piece = width_of_each_piece
            .get(mark.piece.0)
            .copied()
            .unwrap_or(0.0);
        let left = left_of_the_piece + mark.share_of_the_piece * width_of_the_piece;
        div()
            .absolute()
            .top_0()
            .left(px((left - HALF_THE_WIDTH_OF_A_MARK).max(0.0)))
            .child(SharedString::new(mark.letter.to_string()))
    });
    let letters_of_the_marks = (!book_strip.marks.is_empty()).then(|| {
        div()
            .relative()
            .h(px(HEIGHT_OF_THE_MARKS))
            .text_size(px(TEXT_SIZE_OF_A_MARK))
            .text_color(colours.accent)
            .children(marks)
    });
    div()
        .flex()
        .flex_col()
        .px(px(PADDING_AT_THE_SIDES_OF_A_BOX))
        .py(px(GAP_AROUND_THE_BOOK_STRIP))
        .children(letters_of_the_marks)
        .child(
            div()
                .flex()
                .gap(px(gap))
                .h(px(HEIGHT_OF_THE_BOOK_STRIP))
                .children(pieces),
        )
}
