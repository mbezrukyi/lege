mod book_edge;
mod contents;
mod directed_name;
mod file_picker;
mod keys_box;
mod opening;
mod position_box;
mod recent_books;
mod settings_box;

use gpui::{
    Div, Hsla, IntoElement, ParentElement, Pixels, Rems, SharedString, Styled, div, px, rems,
};
use session::boxes::View;
use session::narrowed_rows::Narrowing;

use crate::command_box::text_cursor;
use crate::icons::{self, Icon};
use crate::shadow;
use crate::theme::Colours;
use crate::window::{PageLook, ROW_HEIGHT, snapped};

const WIDTH: Rems = rems(520.0);
const LEAST_WINDOW_GAP: Pixels = px(24.0);
const CORNER_RADIUS: Rems = rems(8.0);
const SIDE_PADDING: Rems = rems(16.0);
const VERTICAL_PADDING: Rems = rems(8.0);
const ICON_GAP: Rems = rems(10.0);
const SELECTABLE_ROW_INSET: Rems = rems(8.0);
const SELECTABLE_ROW_CORNER_RADIUS: Rems = rems(6.0);

pub(crate) fn drawn(
    shown_box: &View,
    page_look: &PageLook,
    window: &gpui::Window,
) -> impl IntoElement + use<> {
    let colours = &page_look.colours;
    let most_within = |length: Pixels| (length - LEAST_WINDOW_GAP * 2.0).max(Pixels::ZERO);
    let widest = most_within(window.viewport_size().width);
    let highest = most_within(window.viewport_size().height);
    let list_box = |parts: Vec<Div>| {
        plain_box(snapped(WIDTH, window).min(widest), colours, window)
            .py(VERTICAL_PADDING)
            .children(parts)
    };
    let opened_box = match shown_box {
        View::TableOfContents(table_of_contents) => {
            contents::drawn(table_of_contents, colours, widest, window)
        }
        View::Position(position_box) => position_box::drawn(position_box, colours, widest, window),
        View::RecentBooks(recent_books) => list_box(recent_books::parts(recent_books, colours)),
        View::FilePicker(file_picker) => list_box(file_picker::parts(file_picker, colours)),
        View::Settings(settings_box) => {
            settings_box::drawn(settings_box, page_look, highest, window)
        }
        View::Keys(keys_box) => list_box(keys_box::parts(keys_box, colours)),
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

fn plain_box(width: Pixels, colours: &Colours, window: &gpui::Window) -> Div {
    div()
        .w(width)
        .flex()
        .flex_col()
        .bg(colours.box_fill)
        .rounded(CORNER_RADIUS)
        .shadow(shadow::wide(colours, window))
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
    let text = div()
        .flex()
        .flex_none()
        .items_center()
        .mr_auto()
        .whitespace_nowrap()
        .child(SharedString::new(&narrowing.typed))
        .children(text_cursor_while_typing);
    div()
        .flex_1()
        .min_w_0()
        .overflow_hidden()
        .flex()
        .justify_end()
        .child(text)
}

fn icon_colours(drawing: impl Into<Hsla>, colours: &Colours) -> icons::Colours {
    icons::Colours {
        drawing: drawing.into(),
        unfilled_ring: colours.grey_fill.into(),
        behind: colours.box_fill.into(),
    }
}
