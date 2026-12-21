use gpui::{Div, ParentElement, Pixels, Styled, px};
use session::contents_box::{Row, View};

use super::{book_strip, row_name, selectable_row};
use crate::theme::Colours;

const LEVEL_INDENT: Pixels = px(16.0);

pub(super) fn parts(table_of_contents: &View, colours: &Colours, inner_width: Pixels) -> Vec<Div> {
    let mut parts = vec![book_strip::drawn(
        &table_of_contents.book_strip,
        colours,
        inner_width,
    )];
    parts.extend(
        table_of_contents
            .shown_rows
            .iter()
            .map(|row| drawn_row(row, colours)),
    );
    parts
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
