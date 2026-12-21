use gpui::{Div, ParentElement, Pixels, Rems, SharedString, Size, Styled, div, px, rems, size};
use session::position_box::View;

use super::book_edge;
use crate::theme::Colours;

const SIZE: Size<Pixels> = size(px(420.0), px(170.0));
const PERCENT_SIZE: Rems = rems(40.0 / 14.0);

pub(super) fn drawn(position_box: &View, colours: &Colours, widest: Pixels) -> Div {
    let percent = div()
        .text_size(PERCENT_SIZE)
        .child(SharedString::new(position_box.percent.to_string()));
    let chapter_name = div()
        .max_w_full()
        .truncate()
        .text_color(colours.grey_text)
        .child(SharedString::new(&position_box.chapter_name));
    let percent_and_chapter = div()
        .flex_1()
        .min_h_0()
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .child(percent)
        .child(chapter_name);
    let box_size = size(SIZE.width.min(widest), SIZE.height);
    book_edge::framed(
        percent_and_chapter,
        &position_box.book_edge,
        box_size,
        colours,
    )
}
