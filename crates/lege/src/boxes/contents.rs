use gpui::{Div, ParentElement, Pixels, Size, Styled, div, px, size};
use session::contents_box::{Row, View};

use super::{book_edge, row_name, selectable_row};
use crate::theme::Colours;
use crate::window::ROW_HEIGHT;

const WIDTH: Pixels = px(552.0);
const LEVEL_INDENT: Pixels = px(16.0);

pub(super) fn drawn(table_of_contents: &View, colours: &Colours, widest: Pixels) -> Div {
    let rows = div().flex().flex_col().children(
        table_of_contents
            .shown_rows
            .iter()
            .map(|row| drawn_row(row, colours)),
    );
    let box_size: Size<Pixels> = size(
        WIDTH.min(widest),
        ROW_HEIGHT * table_of_contents.shown_rows.len() + book_edge::padding() * 2.0,
    );
    book_edge::framed(rows, &table_of_contents.book_edge, box_size, colours)
}

fn drawn_row(row: &Row, colours: &Colours) -> Div {
    let name = row_name(&row.name).pl(LEVEL_INDENT * row.level.0);
    let name = if row.leads_to_chapter {
        name
    } else {
        name.text_color(colours.grey_text)
    };
    selectable_row(row.is_selected, colours).child(name)
}
