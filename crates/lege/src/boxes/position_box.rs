use content::Name;
use gpui::{Div, ParentElement, Pixels, Rems, SharedString, Size, Styled, div, px, rems, size};
use session::Percent;
use session::mark_list;
use session::position_box::{Inside, View};

use super::directed_name::characters_of;
use super::{ICON_GAP, book_edge, row, row_name};
use crate::theme::Colours;
use crate::window::ROW_HEIGHT;

const SIZE: Size<Pixels> = size(px(420.0), px(170.0));
const MARK_LIST_WIDTH: Pixels = px(552.0);
const PERCENT_SIZE: Rems = rems(40.0 / 14.0);
const PALE_ROW_OPACITY: f32 = 0.3;

pub(super) fn drawn(position_box: &View, colours: &Colours, widest: Pixels) -> Div {
    let (inside, box_size) = match &position_box.inside {
        Inside::Place {
            percent,
            chapter_name,
        } => (
            drawn_place(*percent, chapter_name, colours),
            size(SIZE.width.min(widest), SIZE.height),
        ),
        Inside::Marks(mark_list) => (
            drawn_mark_list(mark_list, colours),
            size(
                MARK_LIST_WIDTH.min(widest),
                ROW_HEIGHT * mark_list.shown_rows.len() + book_edge::padding() * 2.0,
            ),
        ),
    };
    book_edge::framed(inside, &position_box.book_edge, box_size, colours)
}

fn drawn_place(percent: Percent, chapter_name: &Name, colours: &Colours) -> Div {
    let percent = div()
        .text_size(PERCENT_SIZE)
        .child(SharedString::new(percent.to_string()));
    let chapter_name = div()
        .max_w_full()
        .truncate()
        .text_color(colours.grey_text)
        .child(SharedString::from(characters_of(chapter_name)));
    div()
        .flex_1()
        .min_h_0()
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .child(percent)
        .child(chapter_name)
}

fn drawn_mark_list(mark_list: &mark_list::View, colours: &Colours) -> Div {
    let last_row = mark_list.shown_rows.len().saturating_sub(1);
    div()
        .flex()
        .flex_col()
        .children(
            mark_list
                .shown_rows
                .iter()
                .enumerate()
                .map(|(index, shown_row)| {
                    let is_pale = (index == 0 && mark_list.hides_rows_above)
                        || (index == last_row && mark_list.hides_rows_below);
                    drawn_row(shown_row, is_pale, colours)
                }),
        )
}

fn drawn_row(shown_row: &mark_list::Row, is_pale: bool, colours: &Colours) -> Div {
    let percent = div()
        .flex_none()
        .text_color(colours.grey_text)
        .child(SharedString::new(shown_row.percent.to_string()));
    let drawn = row()
        .gap(ICON_GAP)
        .child(book_edge::mark_circle(shown_row.letter, colours))
        .child(row_name(&characters_of(&shown_row.chapter_name)))
        .child(percent);
    if is_pale {
        drawn.opacity(PALE_ROW_OPACITY)
    } else {
        drawn
    }
}
