use gpui::{Div, ParentElement, Rems, SharedString, Styled, div, rems};
use session::command_box::View;

use crate::boxes::room_in_window;
use crate::shadow;
use crate::theme::Colours;
use crate::window::{INTERFACE_TEXT_SIZE, ROW_HEIGHT, snapped};

pub(crate) const BOTTOM_GAP: Rems = rems(24.0);
const SIDE_PADDING: Rems = rems(12.0);
const VERTICAL_PADDING: Rems = rems(2.0);
const LEAST_WIDTH: Rems = rems(280.0);
const TYPED_TEXT_GAP: Rems = rems(24.0);
const TEXT_CURSOR_WIDTH: Rems = rems(1.0);

pub(crate) fn drawn(command_box: View, colours: &Colours, window: &gpui::Window) -> Div {
    let window_size = window.viewport_size();
    let widest = room_in_window(window_size.width);
    let highest = window_size.height - snapped(BOTTOM_GAP, window);
    let highest_words = highest - snapped(VERTICAL_PADDING, window) * 2.0;
    let words = match command_box {
        View::Command { typed, completion } => {
            let typed_and_completion = div()
                .flex()
                .flex_none()
                .items_center()
                .mr_auto()
                .child(typed_text(&typed, colours))
                .child(text_cursor(colours))
                .child(
                    div()
                        .whitespace_nowrap()
                        .text_color(colours.grey_text)
                        .child(SharedString::new(completion)),
                );
            div()
                .flex()
                .justify_end()
                .overflow_hidden()
                .child(typed_and_completion)
        }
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
            .child(shortened(typed_text(&typed, colours)))
            .child(
                div()
                    .flex_none()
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
            .children(typed.map(|typed| shortened(typed_text(&typed, colours))))
            .child(
                div()
                    .max_h(highest_words)
                    .overflow_hidden()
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
                .min_h(ROW_HEIGHT)
                .min_w(snapped(LEAST_WIDTH, window).min(widest))
                .max_w(widest)
                .px(SIDE_PADDING)
                .py(VERTICAL_PADDING)
                .bg(colours.box_fill)
                .shadow(shadow::narrow(colours, window))
                .child(words.min_w_0()),
        )
}

pub(crate) fn text_cursor(colours: &Colours) -> Div {
    div()
        .w(TEXT_CURSOR_WIDTH)
        .h(INTERFACE_TEXT_SIZE)
        .bg(colours.text)
}

fn shortened(typed_text: Div) -> Div {
    typed_text.flex_1().min_w_0().truncate()
}

fn typed_text(typed: &str, colours: &Colours) -> Div {
    div()
        .whitespace_nowrap()
        .text_color(colours.text)
        .child(SharedString::new(typed))
}
