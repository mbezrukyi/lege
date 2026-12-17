use gpui::{Div, ParentElement, Pixels, SharedString, Styled, div};
use session::position_box::View;

use super::{SIDE_PADDING, book_strip, row, row_name};
use crate::theme::Colours;

pub(super) fn parts(position_box: &View, colours: &Colours, inner_width: Pixels) -> Vec<Div> {
    let percent = div()
        .flex_none()
        .text_color(colours.grey_text)
        .child(SharedString::new(position_box.percent.to_string()));
    let chapter_and_percent = row()
        .justify_between()
        .gap(SIDE_PADDING)
        .child(row_name(&position_box.chapter_name))
        .child(percent);
    vec![
        chapter_and_percent,
        book_strip::drawn(&position_box.book_strip, colours, inner_width),
    ]
}
