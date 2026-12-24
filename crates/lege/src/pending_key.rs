use gpui::{Div, ParentElement, Rems, SharedString, Styled, div, rems};

use crate::command_box;
use crate::shadow;
use crate::theme::Colours;
use crate::window::ROW_HEIGHT;

const RIGHT_GAP: Rems = rems(24.0);
const SIDE_PADDING: Rems = rems(8.0);

pub(crate) fn drawn(pending_key_and_count: &str, colours: &Colours, window: &gpui::Window) -> Div {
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
        .shadow(shadow::narrow(colours, window))
        .text_color(colours.text)
        .child(SharedString::new(pending_key_and_count))
}
