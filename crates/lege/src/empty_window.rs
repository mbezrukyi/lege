use gpui::{Div, ParentElement, Pixels, Styled, div, px};
use session::KeyHint;

use crate::theme::Colours;
use crate::window::ROW_HEIGHT;

const KEY_WIDTH: Pixels = px(28.0);

pub(crate) fn drawn(hints: &[KeyHint], colours: &Colours) -> Div {
    let rows = hints.iter().map(|hint| {
        div()
            .flex()
            .items_center()
            .h(ROW_HEIGHT)
            .child(div().w(KEY_WIDTH).text_color(colours.text).child(hint.key))
            .child(div().text_color(colours.grey_text).child(hint.effect))
    });
    div()
        .absolute()
        .inset_0()
        .flex()
        .items_center()
        .justify_center()
        .child(div().flex().flex_col().children(rows))
}
