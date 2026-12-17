use gpui::{Div, ParentElement, Pixels, SharedString, Styled, div, px};
use session::command_box::View;

use crate::theme::Colours;
use crate::window::{INTERFACE_TEXT_SIZE, ROW_HEIGHT};

pub(crate) const BOTTOM_GAP: Pixels = px(24.0);
const SIDE_PADDING: Pixels = px(12.0);
const LEAST_WIDTH: Pixels = px(280.0);
const TYPED_TEXT_GAP: Pixels = px(24.0);
const TEXT_CURSOR_WIDTH: Pixels = px(1.0);

pub(crate) fn drawn(command_box: View, colours: &Colours) -> Div {
    let words = match command_box {
        View::Command { typed, completion } => div()
            .flex()
            .items_center()
            .child(typed_text(&typed, colours))
            .child(text_cursor(colours))
            .child(
                div()
                    .text_color(colours.grey_text)
                    .child(SharedString::new(completion)),
            ),
        View::Message { words } => div()
            .text_color(colours.text)
            .child(SharedString::new(words)),
        View::Match {
            typed,
            number,
            count,
        } => div()
            .flex()
            .flex_1()
            .items_center()
            .justify_between()
            .gap(TYPED_TEXT_GAP)
            .child(typed_text(&typed, colours))
            .child(
                div()
                    .whitespace_nowrap()
                    .text_color(colours.grey_text)
                    .child(SharedString::from(format!("{number} of {count}"))),
            ),
        View::Error { typed, reason } => div()
            .flex()
            .flex_1()
            .items_center()
            .justify_between()
            .gap(TYPED_TEXT_GAP)
            .children(typed.map(|typed| typed_text(&typed, colours)))
            .child(
                div()
                    .text_color(colours.error)
                    .child(SharedString::new(reason)),
            ),
    };
    div()
        .absolute()
        .left_0()
        .right_0()
        .bottom(BOTTOM_GAP)
        .flex()
        .justify_center()
        .child(
            div()
                .flex()
                .items_center()
                .h(ROW_HEIGHT)
                .min_w(LEAST_WIDTH)
                .px(SIDE_PADDING)
                .bg(colours.box_fill)
                .border_1()
                .border_color(colours.hairline)
                .child(words),
        )
}

pub(crate) fn text_cursor(colours: &Colours) -> Div {
    div()
        .w(TEXT_CURSOR_WIDTH)
        .h(INTERFACE_TEXT_SIZE)
        .bg(colours.text)
}

fn typed_text(typed: &str, colours: &Colours) -> Div {
    div()
        .whitespace_nowrap()
        .text_color(colours.text)
        .child(SharedString::new(typed))
}
