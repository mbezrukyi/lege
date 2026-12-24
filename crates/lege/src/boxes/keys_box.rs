use std::iter;

use gpui::{Div, ParentElement, Pixels, Rems, SharedString, Styled, div, rems};
use session::keys_box::{BindingKeys, Row, View};

use super::{narrowing_line, row, row_name};
use crate::theme::Colours;

const KEYS_WIDTH: Rems = rems(136.0);
const KEY_GAP: Rems = rems(6.0);
const SQUARE_HEIGHT: Rems = rems(20.0);
const SQUARE_PADDING: Rems = rems(5.0);
const SQUARE_CORNER_RADIUS: Rems = rems(4.0);
const SQUARE_TEXT_SIZE: Rems = rems(12.0);
const MARK_LETTER_WORD: &str = "letter";

pub(super) fn parts(keys_box: &View, cut_off_side: Pixels, colours: &Colours) -> Vec<Div> {
    let mut parts: Vec<Div> = keys_box
        .narrowing
        .as_ref()
        .map(|narrowing| narrowing_line(narrowing, cut_off_side, colours))
        .into_iter()
        .collect();
    parts.extend(
        keys_box
            .shown_rows
            .iter()
            .map(|row| drawn_row(row, colours)),
    );
    parts
}

pub(super) fn drawn_row(shown_row: &Row, colours: &Colours) -> Div {
    match shown_row {
        Row::GroupName(name) => row()
            .text_color(colours.grey_text)
            .child(SharedString::new(*name)),
        Row::Keys { keys, effect } => {
            let squares_and_words = keys.iter().flat_map(|binding_keys| {
                let mark_letter_word = binding_keys.is_followed_by_mark_letter.then(|| {
                    div()
                        .flex_none()
                        .text_color(colours.grey_text)
                        .child(MARK_LETTER_WORD)
                });
                iter::once(square(binding_keys, colours)).chain(mark_letter_word)
            });
            row()
                .child(
                    div()
                        .flex()
                        .flex_none()
                        .items_center()
                        .gap(KEY_GAP)
                        .w(KEYS_WIDTH)
                        .children(squares_and_words),
                )
                .child(row_name(effect))
        }
    }
}

fn square(keys: &BindingKeys, colours: &Colours) -> Div {
    div()
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .h(SQUARE_HEIGHT)
        .min_w(SQUARE_HEIGHT)
        .px(SQUARE_PADDING)
        .bg(colours.grey_fill)
        .rounded(SQUARE_CORNER_RADIUS)
        .text_size(SQUARE_TEXT_SIZE)
        .child(SharedString::new(keys.square_text.as_str()))
}
