mod book_strip;
mod contents;
mod file_picker;
mod keys_box;
mod opening;
mod position_box;
mod recent_books;

use gpui::{Div, Hsla, IntoElement, ParentElement, Pixels, SharedString, Styled, div, px};
use session::boxes::View;
use session::narrowed_rows::Narrowing;

use crate::command_box::text_cursor;
use crate::icons::{self, Icon};
use crate::shadow;
use crate::theme::Colours;
use crate::window::ROW_HEIGHT;

const WIDTH: Pixels = px(520.0);
const LEAST_WINDOW_GAP: Pixels = px(24.0);
const CORNER_RADIUS: Pixels = px(8.0);
const SIDE_PADDING: Pixels = px(16.0);
const VERTICAL_PADDING: Pixels = px(8.0);
const ICON_GAP: Pixels = px(10.0);
const SELECTABLE_ROW_INSET: Pixels = px(8.0);
const SELECTABLE_ROW_CORNER_RADIUS: Pixels = px(6.0);

pub(crate) fn drawn(
    shown_box: &View,
    colours: &Colours,
    window: &gpui::Window,
) -> impl IntoElement + use<> {
    let width = WIDTH
        .min(window.viewport_size().width - LEAST_WINDOW_GAP * 2.0)
        .max(Pixels::ZERO);
    let inner_width = (width - SIDE_PADDING * 2.0).max(Pixels::ZERO);
    let parts = match shown_box {
        View::TableOfContents(table_of_contents) => {
            contents::parts(table_of_contents, colours, inner_width)
        }
        View::Position(position_box) => position_box::parts(position_box, colours, inner_width),
        View::RecentBooks(recent_books) => recent_books::parts(recent_books, colours),
        View::FilePicker(file_picker) => file_picker::parts(file_picker, colours),
        View::Keys(keys_box) => keys_box::parts(keys_box, colours),
    };
    let opened_box = div()
        .w(width)
        .flex()
        .flex_col()
        .py(VERTICAL_PADDING)
        .bg(colours.box_fill)
        .rounded(CORNER_RADIUS)
        .shadow(shadow::wide(colours))
        .text_color(colours.text)
        .children(parts);
    let page_cover = div()
        .absolute()
        .inset_0()
        .flex()
        .items_center()
        .justify_center()
        .child(opening::rising(opened_box, window.scale_factor()));
    opening::dimming(page_cover, colours.page_dimming())
}

fn row() -> Div {
    div().flex().items_center().h(ROW_HEIGHT).px(SIDE_PADDING)
}

fn selectable_row(is_selected: bool, colours: &Colours) -> Div {
    let row = row()
        .mx(SELECTABLE_ROW_INSET)
        .px(SIDE_PADDING - SELECTABLE_ROW_INSET)
        .rounded(SELECTABLE_ROW_CORNER_RADIUS);
    if is_selected {
        row.bg(colours.selected_row)
    } else {
        row
    }
}

fn row_name(name: &str) -> Div {
    div()
        .flex_1()
        .min_w_0()
        .truncate()
        .child(SharedString::new(name))
}

fn narrowing_line(narrowing: &Narrowing, colours: &Colours) -> Div {
    let text_cursor_while_typing = narrowing.is_being_typed.then(|| text_cursor(colours));
    row()
        .gap(ICON_GAP)
        .child(icons::drawn(
            Icon::Search,
            icon_colours(colours.grey_text, colours),
        ))
        .child(
            div()
                .flex()
                .items_center()
                .child(SharedString::new(&narrowing.typed))
                .children(text_cursor_while_typing),
        )
}

fn icon_colours(drawing: impl Into<Hsla>, colours: &Colours) -> icons::Colours {
    icons::Colours {
        drawing: drawing.into(),
        unfilled_ring: colours.grey_fill.into(),
        behind: colours.box_fill.into(),
    }
}
