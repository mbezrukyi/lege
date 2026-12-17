use gpui::{Div, ParentElement, Pixels, SharedString, Styled, div, px};

use crate::command_box;
use crate::shadow;
use crate::theme::Colours;
use crate::window::ROW_HEIGHT;

const RIGHT_GAP: Pixels = px(24.0);
const SIDE_PADDING: Pixels = px(8.0);

pub(crate) fn drawn(pending_key_and_count: &str, colours: &Colours) -> Div {
    div()
        .absolute()
        .right(RIGHT_GAP)
        .bottom(command_box::BOTTOM_GAP)
        .flex()
        .items_center()
        .justify_center()
        .h(ROW_HEIGHT)
        .min_w(ROW_HEIGHT)
        .px(SIDE_PADDING)
        .bg(colours.box_fill)
        .shadow(shadow::narrow(colours))
        .text_color(colours.text)
        .child(SharedString::new(pending_key_and_count))
}
