mod book_edge;
mod contents;
mod directed_name;
mod file_picker;
mod keys_box;
mod opening;
mod position_box;
mod recent_books;
mod settings_box;

use gpui::{Div, Hsla, IntoElement, ParentElement, Pixels, SharedString, Styled, div, px};
use session::boxes::View;
use session::narrowed_rows::Narrowing;

use crate::command_box::text_cursor;
use crate::icons::{self, Icon};
use crate::shadow;
use crate::theme::Colours;
use crate::window::{PageLook, ROW_HEIGHT};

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
    page_look: &PageLook,
    window: &gpui::Window,
) -> impl IntoElement + use<> {
    let colours = &page_look.colours;
    let most_within = |length: Pixels| (length - LEAST_WINDOW_GAP * 2.0).max(Pixels::ZERO);
    let widest = most_within(window.viewport_size().width);
    let highest = most_within(window.viewport_size().height);
    let opened_box = match shown_box {
        View::TableOfContents(table_of_contents) => {
            contents::drawn(table_of_contents, colours, widest)
        }
        View::Position(position_box) => position_box::drawn(position_box, colours, widest),
        View::RecentBooks(recent_books) => {
            list_box(recent_books::parts(recent_books, colours), colours, widest)
        }
        View::FilePicker(file_picker) => {
            list_box(file_picker::parts(file_picker, colours), colours, widest)
        }
        View::Settings(settings_box) => settings_box::drawn(settings_box, page_look, highest),
        View::Keys(keys_box) => list_box(keys_box::parts(keys_box, colours), colours, widest),
    };
    let page_cover = div()
        .absolute()
        .inset_0()
        .flex()
        .items_center()
        .justify_center()
        .child(opening::rising(opened_box, window.scale_factor()));
    opening::dimming(page_cover, colours.page_dimming())
}

fn list_box(parts: Vec<Div>, colours: &Colours, widest: Pixels) -> Div {
    plain_box(WIDTH.min(widest), colours)
        .py(VERTICAL_PADDING)
        .children(parts)
}

fn plain_box(width: Pixels, colours: &Colours) -> Div {
    div()
        .w(width)
        .flex()
        .flex_col()
        .bg(colours.box_fill)
        .rounded(CORNER_RADIUS)
        .shadow(shadow::wide(colours))
        .text_color(colours.text)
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
    row()
        .gap(ICON_GAP)
        .child(icons::drawn(
            Icon::Search,
            icon_colours(colours.grey_text, colours),
        ))
        .child(narrowing_text(narrowing, colours))
}

fn narrowing_text(narrowing: &Narrowing, colours: &Colours) -> Div {
    let text_cursor_while_typing = narrowing.is_being_typed.then(|| text_cursor(colours));
    div()
        .flex()
        .items_center()
        .child(SharedString::new(&narrowing.typed))
        .children(text_cursor_while_typing)
}

fn icon_colours(drawing: impl Into<Hsla>, colours: &Colours) -> icons::Colours {
    icons::Colours {
        drawing: drawing.into(),
        unfilled_ring: colours.grey_fill.into(),
        behind: colours.box_fill.into(),
    }
}
