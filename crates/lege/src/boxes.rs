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
use session::{InterfaceScale, boxes};

use crate::command_box::text_cursor;
use crate::icons::{self, Icon};
use crate::shadow;
use crate::theme::Colours;
use crate::window::{PageLook, ROW_HEIGHT};

const WIDTH: Rems = rems(520.0);
const CORNER_RADIUS: Rems = rems(8.0);
const SIDE_PADDING: Rems = rems(16.0);
const VERTICAL_PADDING: Rems = rems(8.0);
const ICON_GAP: Rems = rems(10.0);
const SELECTABLE_ROW_INSET: Rems = rems(8.0);
const SELECTABLE_ROW_CORNER_RADIUS: Rems = rems(6.0);

pub(crate) fn drawn(
    shown_box: &View,
    interface_scale: InterfaceScale,
    page_look: &PageLook,
    window: &gpui::Window,
) -> impl IntoElement + use<> {
    let colours = &page_look.colours;
    let window_size = window.viewport_size();
    let width_up_to = |widest: Rems| {
        let window_width = layout::Pixels(window_size.width.into());
        let widest = layout::Pixels(widest.0);
        let width = boxes::width_in_window(widest, window_width, interface_scale);
        window.pixel_snap(px(width.0))
    };
    let box_width = match shown_box {
        View::TableOfContents(_) => width_up_to(contents::WIDTH),
        View::Position(position_box) => width_up_to(position_box::widest(position_box)),
        View::Settings(settings_box) => px(settings_box.width.0),
        View::RecentBooks(_) | View::FilePicker(_) | View::Keys(_) => width_up_to(WIDTH),
    };
    let cut_off_side = ((box_width - window_size.width) / 2.0).max(Pixels::ZERO);
    let list_box = |parts: Vec<Div>| {
        plain_box(box_width, colours, window)
            .py(VERTICAL_PADDING)
            .children(parts)
    };
    let opened_box = match shown_box {
        View::TableOfContents(table_of_contents) => {
            contents::drawn(table_of_contents, box_width, colours, window)
        }
        View::Position(position_box) => {
            position_box::drawn(position_box, box_width, colours, window)
        }
        View::RecentBooks(recent_books) => {
            list_box(recent_books::parts(recent_books, cut_off_side, colours))
        }
        View::FilePicker(file_picker) => {
            list_box(file_picker::parts(file_picker, cut_off_side, colours))
        }
        View::Settings(settings_box) => {
            settings_box::drawn(settings_box, box_width, cut_off_side, page_look, window)
        }
        View::Keys(keys_box) => list_box(keys_box::parts(keys_box, cut_off_side, colours)),
    };
    let page_cover = div()
        .absolute()
        .inset_0()
        .flex()
        .items_center()
        .justify_center()
        .child(opening::rising(
            opened_box.flex_none(),
            window.scale_factor(),
        ));
    opening::dimming(page_cover, colours.page_dimming())
}

pub(crate) fn room_in_window(window_length: Pixels) -> Pixels {
    px(boxes::room_in_window(layout::Pixels(window_length.into())).0)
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

fn narrowing_line(narrowing: &Narrowing, cut_off_side: Pixels, colours: &Colours) -> Div {
    let line = row()
        .gap(ICON_GAP)
        .child(icons::drawn(
            Icon::Search,
            icon_colours(colours.grey_text, colours),
        ))
        .child(narrowing_text(narrowing, colours));
    div().px(cut_off_side).child(line)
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
