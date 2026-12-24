use gpui::{Div, ParentElement, Pixels, Styled};
use session::file_picker::{FileKind, Row, View};

use super::{ICON_GAP, icon_colours, narrowing_line, row, row_name, selectable_row};
use crate::icons::{self, Icon};
use crate::theme::Colours;

pub(super) fn parts(file_picker: &View, cut_off_side: Pixels, colours: &Colours) -> Vec<Div> {
    let folder = row()
        .text_color(colours.grey_text)
        .child(row_name(&file_picker.folder));
    let mut parts = vec![folder];
    parts.extend(
        file_picker
            .narrowing
            .as_ref()
            .map(|narrowing| narrowing_line(narrowing, cut_off_side, colours)),
    );
    parts.extend(
        file_picker
            .shown_rows
            .iter()
            .map(|row| drawn_row(row, colours)),
    );
    parts
}

fn drawn_row(row: &Row, colours: &Colours) -> Div {
    let (icon, colour) = match row.kind {
        FileKind::Folder => (Icon::Folder, colours.grey_text),
        FileKind::Book => (Icon::Book, colours.book_icon),
    };
    selectable_row(row.is_selected, colours)
        .gap(ICON_GAP)
        .child(icons::drawn(icon, icon_colours(colour, colours)))
        .child(row_name(&row.name))
}
