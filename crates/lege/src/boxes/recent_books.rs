use gpui::{Div, ParentElement, Pixels, Styled};
use session::recent_books::{Row, StateMark, View};

use super::directed_name::characters_of;
use super::{ICON_GAP, icon_colours, narrowing_line, row_name, selectable_row};
use crate::icons::{self, Icon};
use crate::theme::Colours;

pub(super) fn parts(recent_books: &View, cut_off_side: Pixels, colours: &Colours) -> Vec<Div> {
    let mut parts: Vec<Div> = recent_books
        .narrowing
        .as_ref()
        .map(|narrowing| narrowing_line(narrowing, cut_off_side, colours))
        .into_iter()
        .collect();
    parts.extend(
        recent_books
            .shown_rows
            .iter()
            .map(|row| drawn_row(row, colours)),
    );
    parts
}

fn drawn_row(row: &Row, colours: &Colours) -> Div {
    let (icon, colour) = match row.state_mark {
        StateMark::NotStarted => (Icon::EmptyRing, colours.accent),
        StateMark::ReadTo { percent } => (
            Icon::RingFilledTo {
                share: percent.share(),
            },
            colours.accent,
        ),
        StateMark::Finished => (Icon::Check, colours.accent),
        StateMark::Moved => (Icon::DashedRing, colours.grey_text),
    };
    selectable_row(row.is_selected, colours)
        .gap(ICON_GAP)
        .child(row_name(&characters_of(&row.name)))
        .child(icons::drawn(icon, icon_colours(colour, colours)))
}
