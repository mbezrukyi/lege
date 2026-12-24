use std::f32::consts::{FRAC_PI_2, PI};
use std::ops::Range;

use gpui::{
    Bounds, Div, Hsla, ParentElement, PathBuilder, PathStyle, Pixels, Point, Rems, SharedString,
    Size, StrokeOptions, Styled, Window, canvas, div, point, px, rems, size,
};
use session::BookEdge;
use session::book_edge::ShownMark;

use crate::shadow;
use crate::theme::Colours;
use crate::window::{ROW_HEIGHT, snapped};

const INSET: Rems = rems(7.0);
const THICKNESS: Rems = rems(9.0);
const SELECTED_THICKNESS: Rems = rems(13.0);
const CORNER_RADIUS: Rems = rems(18.0);
const CONTENT_GAP: Rems = rems(8.0);
const PADDING: Rems = rems(INSET.0 + THICKNESS.0 + CONTENT_GAP.0);
const TOP_GAP: Rems = rems(10.0);
const PIECE_GAPS: [Rems; 3] = [rems(2.0), rems(1.0), Rems::ZERO];
const LEAST_PIECE_LENGTH: Pixels = px(1.0);
const POINT_STEP: Pixels = px(1.5);
const PALE_ACCENT_OPACITY: f32 = 0.5;
const MARK_SIDE: Rems = rems(20.0);
const MARK_LETTER_SIZE: Rems = rems(12.0);

#[derive(Debug, Clone, Copy, PartialEq)]
struct Outline {
    bounds: Bounds<Pixels>,
    radius: Pixels,
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Section {
    Straight {
        start: Point<Pixels>,
        end: Point<Pixels>,
    },
    Corner {
        centre: Point<Pixels>,
        start_angle: f32,
    },
}

impl Outline {
    fn around(box_bounds: Bounds<Pixels>, rem_size: Pixels) -> Outline {
        let centre_inset = (INSET + THICKNESS / 2.0).to_pixels(rem_size);
        let width = (box_bounds.size.width - centre_inset * 2.0).max(Pixels::ZERO);
        let height = (box_bounds.size.height - centre_inset * 2.0).max(Pixels::ZERO);
        Outline {
            bounds: Bounds {
                origin: point(
                    box_bounds.origin.x + centre_inset,
                    box_bounds.origin.y + centre_inset,
                ),
                size: size(width, height),
            },
            radius: CORNER_RADIUS
                .to_pixels(rem_size)
                .min(width / 2.0)
                .min(height / 2.0),
        }
    }

    fn sections(&self) -> [(Section, Pixels); 9] {
        let radius = self.radius;
        let left = self.bounds.origin.x;
        let top = self.bounds.origin.y;
        let right = left + self.bounds.size.width;
        let bottom = top + self.bounds.size.height;
        let middle = left + self.bounds.size.width / 2.0;
        let half_straight_width = self.bounds.size.width / 2.0 - radius;
        let straight_width = self.bounds.size.width - radius * 2.0;
        let straight_height = self.bounds.size.height - radius * 2.0;
        let corner_length = radius * FRAC_PI_2;
        let straight = |start, end| Section::Straight { start, end };
        let corner = |centre, start_angle| Section::Corner {
            centre,
            start_angle,
        };
        [
            (
                straight(point(middle, top), point(right - radius, top)),
                half_straight_width,
            ),
            (
                corner(point(right - radius, top + radius), -FRAC_PI_2),
                corner_length,
            ),
            (
                straight(point(right, top + radius), point(right, bottom - radius)),
                straight_height,
            ),
            (
                corner(point(right - radius, bottom - radius), 0.0),
                corner_length,
            ),
            (
                straight(point(right - radius, bottom), point(left + radius, bottom)),
                straight_width,
            ),
            (
                corner(point(left + radius, bottom - radius), FRAC_PI_2),
                corner_length,
            ),
            (
                straight(point(left, bottom - radius), point(left, top + radius)),
                straight_height,
            ),
            (
                corner(point(left + radius, top + radius), PI),
                corner_length,
            ),
            (
                straight(point(left + radius, top), point(middle, top)),
                half_straight_width,
            ),
        ]
    }

    fn length(&self) -> Pixels {
        self.sections().iter().map(|(_, length)| *length).sum()
    }

    fn edge_length(&self, rem_size: Pixels) -> Pixels {
        self.length() - TOP_GAP.to_pixels(rem_size)
    }

    fn point_at(&self, distance: Pixels) -> Point<Pixels> {
        let mut rest = distance.max(Pixels::ZERO);
        let sections = self.sections();
        for (section, length) in &sections {
            if rest <= *length {
                return self.point_in(*section, rest, *length);
            }
            rest -= *length;
        }
        let (last_section, last_length) = sections[sections.len() - 1];
        self.point_in(last_section, last_length, last_length)
    }

    fn point_in(&self, section: Section, distance: Pixels, length: Pixels) -> Point<Pixels> {
        match section {
            Section::Straight { start, end } => {
                let share = if length > Pixels::ZERO {
                    distance / length
                } else {
                    0.0
                };
                point(
                    start.x + (end.x - start.x) * share,
                    start.y + (end.y - start.y) * share,
                )
            }
            Section::Corner {
                centre,
                start_angle,
            } => {
                let angle = if self.radius > Pixels::ZERO {
                    start_angle + distance / self.radius
                } else {
                    start_angle
                };
                point(
                    centre.x + self.radius * angle.cos(),
                    centre.y + self.radius * angle.sin(),
                )
            }
        }
    }
}

fn piece_spans(book_edge: &BookEdge, edge_length: Pixels, rem_size: Pixels) -> Vec<Range<Pixels>> {
    let piece_count = book_edge.pieces.len().max(1) as f32;
    let gap = PIECE_GAPS
        .map(|gap| gap.to_pixels(rem_size))
        .into_iter()
        .find(|gap| (LEAST_PIECE_LENGTH + *gap) * piece_count <= edge_length)
        .unwrap_or(Pixels::ZERO);
    let pieces_length = (edge_length - gap * (piece_count - 1.0)).max(Pixels::ZERO);
    let least_piece_length = LEAST_PIECE_LENGTH.min(pieces_length / piece_count);
    let length_shared_by_text = pieces_length - least_piece_length * piece_count;
    let mut start = TOP_GAP.to_pixels(rem_size) / 2.0;
    book_edge
        .pieces
        .iter()
        .map(|piece| {
            let length = least_piece_length + length_shared_by_text * piece.book_share;
            let span = start..start + length;
            start += length + gap;
            span
        })
        .collect()
}

fn share_of(span: &Range<Pixels>, share: f32) -> Pixels {
    span.start + (span.end - span.start) * share
}

fn stroke(
    outline: &Outline,
    span: Range<Pixels>,
    thickness: Pixels,
    colour: Hsla,
    window: &mut Window,
) {
    if span.end <= span.start {
        return;
    }
    let mut builder = PathBuilder::fill().with_style(PathStyle::Stroke(StrokeOptions {
        line_width: f32::from(thickness),
        ..StrokeOptions::default()
    }));
    builder.move_to(outline.point_at(span.start));
    let mut distance = span.start + POINT_STEP;
    while distance < span.end {
        builder.line_to(outline.point_at(distance));
        distance += POINT_STEP;
    }
    builder.line_to(outline.point_at(span.end));
    match builder.build() {
        Ok(path) => window.paint_path(path, colour),
        Err(error) => eprintln!("lege: a piece of the book edge was not painted: {error}"),
    }
}

fn paint(book_edge: &BookEdge, colours: &Colours, box_bounds: Bounds<Pixels>, window: &mut Window) {
    let rem_size = window.rem_size();
    let outline = Outline::around(box_bounds, rem_size);
    let spans = piece_spans(book_edge, outline.edge_length(rem_size), rem_size);
    let accent = Hsla::from(colours.accent);
    let unselected_then_selected = [false, true].into_iter().flat_map(|is_selected| {
        book_edge
            .pieces
            .iter()
            .zip(&spans)
            .filter(move |(piece, _)| piece.is_selected == is_selected)
    });
    for (piece, span) in unselected_then_selected {
        let (read_colour, unread_colour, thickness) = if piece.is_selected {
            (
                accent,
                accent.opacity(PALE_ACCENT_OPACITY),
                SELECTED_THICKNESS,
            )
        } else {
            (colours.text.into(), colours.grey_fill.into(), THICKNESS)
        };
        let thickness = thickness.to_pixels(rem_size);
        if piece.read_share < 1.0 {
            stroke(&outline, span.clone(), thickness, unread_colour, window);
        }
        let read_end = share_of(span, piece.read_share);
        stroke(
            &outline,
            span.start..read_end,
            thickness,
            read_colour,
            window,
        );
    }
}

pub(super) fn mark_circle(letter: char, colours: &Colours) -> Div {
    div()
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .size(MARK_SIDE)
        .rounded_full()
        .bg(colours.accent)
        .text_color(colours.box_fill)
        .text_size(MARK_LETTER_SIZE)
        .child(SharedString::new(letter.to_string()))
}

fn drawn_mark(
    mark: &ShownMark,
    outline: &Outline,
    spans: &[Range<Pixels>],
    colours: &Colours,
    rem_size: Pixels,
) -> Option<Div> {
    let span = spans.get(mark.piece.0)?;
    let centre = outline.point_at(share_of(span, mark.piece_share));
    let half_side = MARK_SIDE.to_pixels(rem_size) / 2.0;
    Some(
        mark_circle(mark.letter, colours)
            .absolute()
            .left(centre.x - half_side)
            .top(centre.y - half_side),
    )
}

pub(super) fn framed(
    content: Div,
    book_edge: &BookEdge,
    box_size: Size<Pixels>,
    colours: &Colours,
    window: &Window,
) -> Div {
    let rem_size = window.rem_size();
    let outline = Outline::around(Bounds::new(Point::default(), box_size), rem_size);
    let spans = piece_spans(book_edge, outline.edge_length(rem_size), rem_size);
    let marks: Vec<Div> = book_edge
        .marks
        .iter()
        .filter_map(|mark| drawn_mark(mark, &outline, &spans, colours, rem_size))
        .collect();
    let painted_edge = book_edge.clone();
    let painted_colours = *colours;
    let edge = canvas(
        |_, _, _| {},
        move |bounds, _, window, _| paint(&painted_edge, &painted_colours, bounds, window),
    )
    .absolute()
    .inset_0();
    div()
        .relative()
        .flex()
        .flex_col()
        .w(box_size.width)
        .h(box_size.height)
        .p(PADDING)
        .bg(colours.box_fill)
        .rounded(INSET + THICKNESS / 2.0 + CORNER_RADIUS)
        .shadow(shadow::wide(colours, window))
        .text_color(colours.text)
        .child(edge)
        .child(content)
        .children(marks)
}

pub(super) fn height_around(row_count: usize, window: &Window) -> Pixels {
    snapped(ROW_HEIGHT, window) * row_count + snapped(PADDING, window) * 2.0
}

#[cfg(test)]
mod tests;
