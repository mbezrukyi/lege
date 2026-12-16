use std::f32::consts::TAU;

use gpui::{
    Bounds, Canvas, Hsla, LineCap, LineJoin, PathBuilder, PathStyle, Pixels, Point, StrokeOptions,
    Styled, Window, canvas, point, px,
};

const SIDE_OF_THE_GRID: f32 = 24.0;
const SIDE_OF_AN_ICON: f32 = 16.0;
const SIDE_OF_A_STATE_MARK: f32 = 14.0;
const STROKE_OF_A_DRAWING: f32 = 1.8;
const STROKE_OF_THE_CHECK: f32 = 2.4;
const STROKE_OF_A_RING: f32 = 3.0;
const RADIUS_OF_A_RING: f32 = 9.0;
const RADIUS_OF_THE_FINISHED_DISC: f32 = 10.0;
const RADIUS_OF_THE_SEARCH_GLASS: f32 = 6.0;
const CENTRE_OF_THE_SEARCH_GLASS: (f32, f32) = (11.0, 11.0);
const CENTRE_OF_THE_GRID: (f32, f32) = (12.0, 12.0);
const DASH_AND_GAP_OF_THE_MOVED_RING: [f32; 2] = [3.0, 4.0];
const WHOLE_RING: f32 = 1.0;
const HALF_A_RING: f32 = 0.5;
const LINES_OF_THE_BOOK: [[(f32, f32); 2]; 4] = [
    [(4.0, 6.0), (20.0, 6.0)],
    [(4.0, 10.0), (15.0, 10.0)],
    [(4.0, 14.0), (20.0, 14.0)],
    [(4.0, 18.0), (12.0, 18.0)],
];
const BODY_OF_THE_FOLDER: [(f32, f32); 4] = [(3.0, 8.0), (21.0, 8.0), (21.0, 19.0), (3.0, 19.0)];
const TAB_OF_THE_FOLDER: [(f32, f32); 4] = [(3.0, 8.0), (3.0, 5.0), (10.0, 5.0), (12.0, 8.0)];
const HANDLE_OF_THE_SEARCH_GLASS: [(f32, f32); 2] = [(16.0, 16.0), (20.0, 20.0)];
const CHECK: [(f32, f32); 3] = [(7.5, 12.5), (10.5, 15.5), (16.5, 9.0)];

#[derive(Clone, Copy)]
pub(crate) enum Icon {
    Book,
    Folder,
    Search,
    EmptyRing,
    RingFilledTo { share: f32 },
    Check,
    DashedRing,
}

#[derive(Clone, Copy)]
pub(crate) struct ColoursOfAnIcon {
    pub(crate) drawing: Hsla,
    pub(crate) unfilled_ring: Hsla,
    pub(crate) behind: Hsla,
}

#[derive(Clone, Copy)]
struct Grid {
    origin: Point<Pixels>,
    pixels_for_a_step: f32,
}

#[derive(Clone, Copy)]
enum EndOfTheLine {
    Open,
    Closed,
}

impl Grid {
    fn at(self, (left, top): (f32, f32)) -> Point<Pixels> {
        point(
            self.origin.x + px(left * self.pixels_for_a_step),
            self.origin.y + px(top * self.pixels_for_a_step),
        )
    }

    fn stroke(self, width_in_steps: f32) -> PathBuilder {
        PathBuilder::fill().with_style(PathStyle::Stroke(StrokeOptions {
            line_width: width_in_steps * self.pixels_for_a_step,
            line_cap: LineCap::Round,
            line_join: LineJoin::Round,
            ..StrokeOptions::default()
        }))
    }

    fn radii(self, radius_in_steps: f32) -> Point<Pixels> {
        let radius = px(radius_in_steps * self.pixels_for_a_step);
        point(radius, radius)
    }
}

fn paint(builder: PathBuilder, colour: Hsla, window: &mut Window) {
    match builder.build() {
        Ok(path) => window.paint_path(path, colour),
        Err(error) => eprintln!("lege: an icon was not painted: {error}"),
    }
}

fn paint_line(
    grid: Grid,
    points: &[(f32, f32)],
    end: EndOfTheLine,
    width_in_steps: f32,
    colour: Hsla,
    window: &mut Window,
) {
    let mut builder = grid.stroke(width_in_steps);
    let mut points_on_the_grid = points.iter().map(|point_in_steps| grid.at(*point_in_steps));
    if let Some(first) = points_on_the_grid.next() {
        builder.move_to(first);
    }
    for point_on_the_grid in points_on_the_grid {
        builder.line_to(point_on_the_grid);
    }
    if matches!(end, EndOfTheLine::Closed) {
        builder.close();
    }
    paint(builder, colour, window);
}

fn add_arc_clockwise_from_the_top(
    builder: &mut PathBuilder,
    grid: Grid,
    (centre_left, centre_top): (f32, f32),
    radius: f32,
    share_of_the_circle: f32,
) {
    let top = (centre_left, centre_top - radius);
    let bottom = (centre_left, centre_top + radius);
    builder.move_to(grid.at(top));
    if share_of_the_circle >= WHOLE_RING {
        builder.arc_to(grid.radii(radius), px(0.0), false, true, grid.at(bottom));
        builder.arc_to(grid.radii(radius), px(0.0), false, true, grid.at(top));
        builder.close();
        return;
    }
    let angle = share_of_the_circle * TAU;
    let end = (
        centre_left + radius * angle.sin(),
        centre_top - radius * angle.cos(),
    );
    builder.arc_to(
        grid.radii(radius),
        px(0.0),
        share_of_the_circle > HALF_A_RING,
        true,
        grid.at(end),
    );
}

fn paint_ring(grid: Grid, share_of_the_circle: f32, colour: Hsla, window: &mut Window) {
    if share_of_the_circle <= 0.0 {
        return;
    }
    let mut builder = PathBuilder::fill().with_style(PathStyle::Stroke(StrokeOptions {
        line_width: STROKE_OF_A_RING * grid.pixels_for_a_step,
        ..StrokeOptions::default()
    }));
    add_arc_clockwise_from_the_top(
        &mut builder,
        grid,
        CENTRE_OF_THE_GRID,
        RADIUS_OF_A_RING,
        share_of_the_circle,
    );
    paint(builder, colour, window);
}

fn paint_icon(icon: Icon, colours: ColoursOfAnIcon, bounds: Bounds<Pixels>, window: &mut Window) {
    let grid = Grid {
        origin: bounds.origin,
        pixels_for_a_step: f32::from(bounds.size.width) / SIDE_OF_THE_GRID,
    };
    let open = EndOfTheLine::Open;
    match icon {
        Icon::Book => {
            for line in &LINES_OF_THE_BOOK {
                paint_line(
                    grid,
                    line,
                    open,
                    STROKE_OF_A_DRAWING,
                    colours.drawing,
                    window,
                );
            }
        }
        Icon::Folder => {
            paint_line(
                grid,
                &BODY_OF_THE_FOLDER,
                EndOfTheLine::Closed,
                STROKE_OF_A_DRAWING,
                colours.drawing,
                window,
            );
            paint_line(
                grid,
                &TAB_OF_THE_FOLDER,
                open,
                STROKE_OF_A_DRAWING,
                colours.drawing,
                window,
            );
        }
        Icon::Search => {
            let mut glass = grid.stroke(STROKE_OF_A_DRAWING);
            add_arc_clockwise_from_the_top(
                &mut glass,
                grid,
                CENTRE_OF_THE_SEARCH_GLASS,
                RADIUS_OF_THE_SEARCH_GLASS,
                WHOLE_RING,
            );
            paint(glass, colours.drawing, window);
            paint_line(
                grid,
                &HANDLE_OF_THE_SEARCH_GLASS,
                open,
                STROKE_OF_A_DRAWING,
                colours.drawing,
                window,
            );
        }
        Icon::EmptyRing => paint_ring(grid, WHOLE_RING, colours.unfilled_ring, window),
        Icon::RingFilledTo { share } => {
            paint_ring(grid, WHOLE_RING, colours.unfilled_ring, window);
            paint_ring(grid, share, colours.drawing, window);
        }
        Icon::Check => {
            let mut disc = PathBuilder::fill();
            add_arc_clockwise_from_the_top(
                &mut disc,
                grid,
                CENTRE_OF_THE_GRID,
                RADIUS_OF_THE_FINISHED_DISC,
                WHOLE_RING,
            );
            paint(disc, colours.drawing, window);
            paint_line(
                grid,
                &CHECK,
                open,
                STROKE_OF_THE_CHECK,
                colours.behind,
                window,
            );
        }
        Icon::DashedRing => {
            let dash_and_gap =
                DASH_AND_GAP_OF_THE_MOVED_RING.map(|length| px(length * grid.pixels_for_a_step));
            let mut ring = PathBuilder::fill()
                .with_style(PathStyle::Stroke(StrokeOptions {
                    line_width: STROKE_OF_A_RING * grid.pixels_for_a_step,
                    ..StrokeOptions::default()
                }))
                .dash_array(&dash_and_gap);
            add_arc_clockwise_from_the_top(
                &mut ring,
                grid,
                CENTRE_OF_THE_GRID,
                RADIUS_OF_A_RING,
                WHOLE_RING,
            );
            paint(ring, colours.drawing, window);
        }
    }
}

pub(crate) fn drawn(icon: Icon, colours: ColoursOfAnIcon) -> Canvas<()> {
    let side = match icon {
        Icon::Book | Icon::Folder | Icon::Search => SIDE_OF_AN_ICON,
        Icon::EmptyRing | Icon::RingFilledTo { .. } | Icon::Check | Icon::DashedRing => {
            SIDE_OF_A_STATE_MARK
        }
    };
    canvas(
        |_, _, _| {},
        move |bounds, _, window, _| paint_icon(icon, colours, bounds, window),
    )
    .flex_none()
    .size(px(side))
}
