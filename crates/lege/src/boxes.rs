use gpui::{Div, Hsla, ParentElement, SharedString, Styled, div, px, rems};
use session::{
    BookStrip, ContentsRow, FilePickerBox, FileRow, KeysBox, KeysBoxRow, KeysOfABinding,
    KindOfFile, Narrowing, PositionBox, RecentBookRow, RecentBooksBox, StateMark, TableOfContents,
    boxes,
};

use crate::icons::{ColoursOfAnIcon, Icon, drawn};
use crate::reader_window::{height_of_a_row, text_cursor};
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
const TEXT_SIZE_OF_A_MARK_IN_INTERFACE_TEXT_SIZES: f32 = 11.0 / 14.0;
const HALF_THE_WIDTH_OF_A_MARK: f32 = 3.0;
const SIGN_OF_PERCENT: char = '%';
const GAP_BETWEEN_AN_ICON_AND_A_NAME: f32 = 10.0;
const WHOLE_BOOK_IN_PERCENT: f32 = 100.0;
const WIDTH_OF_THE_KEYS_OF_A_ROW: f32 = 136.0;
const GAP_BETWEEN_TWO_KEYS: f32 = 6.0;
const HEIGHT_OF_THE_SQUARE_OF_A_KEY: f32 = 20.0;
const PADDING_AT_THE_SIDES_OF_A_KEY: f32 = 5.0;
const TEXT_SIZE_OF_A_KEY_IN_INTERFACE_TEXT_SIZES: f32 = 12.0 / 14.0;
const WORD_FOR_THE_LETTER_OF_A_MARK: &str = "letter";

pub(crate) fn box_over_the_dimmed_page(
    shown_box: boxes::View,
    colours: &Colours,
    window_width: gpui::Pixels,
) -> Div {
    let width = WIDTH_OF_A_BOX
        .min(f32::from(window_width) - 2.0 * LEAST_GAP_BETWEEN_A_BOX_AND_THE_WINDOW)
        .max(0.0);
    let width_inside = (width - 2.0 * (BORDER_OF_A_BOX + PADDING_AT_THE_SIDES_OF_A_BOX)).max(0.0);
    let parts = match shown_box {
        boxes::View::TableOfContents(table_of_contents) => {
            parts_of_the_table_of_contents(table_of_contents, colours, width_inside)
        }
        boxes::View::Position(position_box) => {
            parts_of_the_position_box(position_box, colours, width_inside)
        }
        boxes::View::RecentBooks(recent_books) => parts_of_recent_books(&recent_books, colours),
        boxes::View::FilePicker(file_picker) => parts_of_the_file_picker(&file_picker, colours),
        boxes::View::Keys(keys_box) => parts_of_the_keys_box(&keys_box, colours),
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
    table_of_contents: TableOfContents,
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

fn row_of_the_table_of_contents(row: &ContentsRow, colours: &Colours) -> Div {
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
                .child(SharedString::new(&row.name)),
        );
    if row.is_selected {
        row_of_the_box.bg(colours.selected_row)
    } else {
        row_of_the_box
    }
}

fn colours_of_an_icon(drawing: impl Into<Hsla>, colours: &Colours) -> ColoursOfAnIcon {
    ColoursOfAnIcon {
        drawing: drawing.into(),
        unfilled_ring: colours.hairline.into(),
        behind: colours.box_fill.into(),
    }
}

fn row_of_a_list(is_selected: bool, colours: &Colours) -> Div {
    let row_of_the_box = div()
        .flex()
        .items_center()
        .gap(px(GAP_BETWEEN_AN_ICON_AND_A_NAME))
        .h(height_of_a_row())
        .px(px(PADDING_AT_THE_SIDES_OF_A_BOX));
    if is_selected {
        row_of_the_box.bg(colours.selected_row)
    } else {
        row_of_the_box
    }
}

fn name_of_a_row(name: &str) -> Div {
    div()
        .flex_1()
        .min_w_0()
        .truncate()
        .child(SharedString::new(name))
}

fn line_of_the_narrowing(narrowing: &Narrowing, colours: &Colours) -> Div {
    let text_cursor_while_typing = narrowing.is_being_typed.then(|| text_cursor(colours));
    div()
        .flex()
        .items_center()
        .gap(px(GAP_BETWEEN_AN_ICON_AND_A_NAME))
        .h(height_of_a_row())
        .px(px(PADDING_AT_THE_SIDES_OF_A_BOX))
        .child(drawn(
            Icon::Search,
            colours_of_an_icon(colours.grey_text, colours),
        ))
        .child(
            div()
                .flex()
                .items_center()
                .child(SharedString::new(&narrowing.typed))
                .children(text_cursor_while_typing),
        )
}

fn row_of_recent_books(row: &RecentBookRow, colours: &Colours) -> Div {
    let (icon, colour) = match row.state_mark {
        StateMark::NotStarted => (Icon::EmptyRing, colours.accent),
        StateMark::ReadTo { percent } => (
            Icon::RingFilledTo {
                share: percent as f32 / WHOLE_BOOK_IN_PERCENT,
            },
            colours.accent,
        ),
        StateMark::Finished => (Icon::Check, colours.accent),
        StateMark::Moved => (Icon::DashedRing, colours.grey_text),
    };
    row_of_a_list(row.is_selected, colours)
        .child(name_of_a_row(&row.name))
        .child(drawn(icon, colours_of_an_icon(colour, colours)))
}

fn parts_of_recent_books(recent_books: &RecentBooksBox, colours: &Colours) -> Vec<Div> {
    let mut parts: Vec<Div> = recent_books
        .narrowing
        .as_ref()
        .map(|narrowing| line_of_the_narrowing(narrowing, colours))
        .into_iter()
        .collect();
    parts.extend(
        recent_books
            .shown_rows
            .iter()
            .map(|row| row_of_recent_books(row, colours)),
    );
    parts
}

fn row_of_the_file_picker(row: &FileRow, colours: &Colours) -> Div {
    let (icon, colour) = match row.kind {
        KindOfFile::Folder => (Icon::Folder, colours.grey_text),
        KindOfFile::Book => (Icon::Book, colours.book_icon),
    };
    row_of_a_list(row.is_selected, colours)
        .child(drawn(icon, colours_of_an_icon(colour, colours)))
        .child(name_of_a_row(&row.name))
}

fn parts_of_the_file_picker(file_picker: &FilePickerBox, colours: &Colours) -> Vec<Div> {
    let folder = div()
        .flex()
        .items_center()
        .h(height_of_a_row())
        .px(px(PADDING_AT_THE_SIDES_OF_A_BOX))
        .text_color(colours.grey_text)
        .child(name_of_a_row(&file_picker.folder));
    let mut parts = vec![folder];
    parts.extend(
        file_picker
            .narrowing
            .as_ref()
            .map(|narrowing| line_of_the_narrowing(narrowing, colours)),
    );
    parts.extend(
        file_picker
            .shown_rows
            .iter()
            .map(|row| row_of_the_file_picker(row, colours)),
    );
    parts
}

fn square_of_a_key(keys: &KeysOfABinding, colours: &Colours) -> Div {
    div()
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .h(px(HEIGHT_OF_THE_SQUARE_OF_A_KEY))
        .min_w(px(HEIGHT_OF_THE_SQUARE_OF_A_KEY))
        .px(px(PADDING_AT_THE_SIDES_OF_A_KEY))
        .border_1()
        .border_color(colours.hairline)
        .text_size(rems(TEXT_SIZE_OF_A_KEY_IN_INTERFACE_TEXT_SIZES))
        .child(SharedString::new(keys.in_the_square.as_str()))
}

fn row_of_the_keys_box(row: &KeysBoxRow, colours: &Colours) -> Div {
    let row_of_the_box = div()
        .flex()
        .items_center()
        .h(height_of_a_row())
        .px(px(PADDING_AT_THE_SIDES_OF_A_BOX));
    match row {
        KeysBoxRow::GroupName(name) => row_of_the_box
            .text_color(colours.grey_text)
            .child(SharedString::new(*name)),
        KeysBoxRow::Keys {
            keys,
            what_the_keys_do,
        } => {
            let squares_and_words = keys.iter().flat_map(|keys_of_a_binding| {
                let word_for_the_letter = keys_of_a_binding
                    .is_followed_by_the_letter_of_a_mark
                    .then(|| {
                        div()
                            .flex_none()
                            .text_color(colours.grey_text)
                            .child(WORD_FOR_THE_LETTER_OF_A_MARK)
                    });
                std::iter::once(square_of_a_key(keys_of_a_binding, colours))
                    .chain(word_for_the_letter)
            });
            row_of_the_box
                .child(
                    div()
                        .flex()
                        .flex_none()
                        .items_center()
                        .gap(px(GAP_BETWEEN_TWO_KEYS))
                        .w(px(WIDTH_OF_THE_KEYS_OF_A_ROW))
                        .children(squares_and_words),
                )
                .child(name_of_a_row(what_the_keys_do))
        }
    }
}

fn parts_of_the_keys_box(keys_box: &KeysBox, colours: &Colours) -> Vec<Div> {
    let mut parts: Vec<Div> = keys_box
        .narrowing
        .as_ref()
        .map(|narrowing| line_of_the_narrowing(narrowing, colours))
        .into_iter()
        .collect();
    parts.extend(
        keys_box
            .shown_rows
            .iter()
            .map(|row| row_of_the_keys_box(row, colours)),
    );
    parts
}

fn parts_of_the_position_box(
    position_box: PositionBox,
    colours: &Colours,
    width_inside: f32,
) -> Vec<Div> {
    let percent = div()
        .flex_none()
        .text_color(colours.grey_text)
        .child(SharedString::new(format!(
            "{}{SIGN_OF_PERCENT}",
            position_box.percent
        )));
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
        .child(percent);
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
            .text_size(rems(TEXT_SIZE_OF_A_MARK_IN_INTERFACE_TEXT_SIZES))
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
