use std::f32::consts::TAU;

use gpui::{
    Bounds, Canvas, Hsla, LineCap, LineJoin, PathBuilder, PathStyle, Pixels, Point, Rems,
    StrokeOptions, Styled, Window, canvas, point, px, rems,
};

const SIDE: Rems = rems(16.0);
const TAB_PICTURE_SIDE: Rems = rems(20.0);
const STATE_MARK_SIDE: Rems = rems(14.0);
const GRID_SIDE: Steps = Steps(24.0);
const GRID_CENTRE: Point<Steps> = grid_point(12.0, 12.0);
const DRAWING_STROKE: Steps = Steps(1.8);
const CHECK_STROKE: Steps = Steps(2.4);
const RING_STROKE: Steps = Steps(3.0);
const RING_RADIUS: Steps = Steps(9.0);
const MOVED_RING_DASH_AND_GAP: [Steps; 2] = [Steps(3.0), Steps(4.0)];
const FINISHED_DISC_RADIUS: Steps = Steps(10.0);
const SEARCH_GLASS_RADIUS: Steps = Steps(6.0);
const SEARCH_GLASS_CENTRE: Point<Steps> = grid_point(11.0, 11.0);
const SEARCH_GLASS_HANDLE: [Point<Steps>; 2] = [grid_point(16.0, 16.0), grid_point(20.0, 20.0)];
const WHOLE_CIRCLE: f32 = 1.0;
const HALF_CIRCLE: f32 = 0.5;
const BOOK_LINES: [[Point<Steps>; 2]; 4] = [
    [grid_point(4.0, 6.0), grid_point(20.0, 6.0)],
    [grid_point(4.0, 10.0), grid_point(15.0, 10.0)],
    [grid_point(4.0, 14.0), grid_point(20.0, 14.0)],
    [grid_point(4.0, 18.0), grid_point(12.0, 18.0)],
];
const TEXT_LINES: [[Point<Steps>; 2]; 3] = [
    [grid_point(3.0, 6.5), grid_point(21.0, 6.5)],
    [grid_point(3.0, 12.0), grid_point(21.0, 12.0)],
    [grid_point(3.0, 17.5), grid_point(14.0, 17.5)],
];
const PAGE_EDGE: [Point<Steps>; 4] = [
    grid_point(5.0, 3.0),
    grid_point(19.0, 3.0),
    grid_point(19.0, 21.0),
    grid_point(5.0, 21.0),
];
const PAGE_LINES: [[Point<Steps>; 2]; 3] = [
    [grid_point(8.5, 8.0), grid_point(15.5, 8.0)],
    [grid_point(8.5, 12.0), grid_point(15.5, 12.0)],
    [grid_point(8.5, 16.0), grid_point(12.5, 16.0)],
];
const WINDOW_EDGE: [Point<Steps>; 4] = [
    grid_point(2.0, 4.5),
    grid_point(22.0, 4.5),
    grid_point(22.0, 19.5),
    grid_point(2.0, 19.5),
];
const BOX_IN_WINDOW: [Point<Steps>; 4] = [
    grid_point(7.0, 8.5),
    grid_point(17.0, 8.5),
    grid_point(17.0, 15.5),
    grid_point(7.0, 15.5),
];
const FOLDER_BODY: [Point<Steps>; 4] = [
    grid_point(3.0, 8.0),
    grid_point(21.0, 8.0),
    grid_point(21.0, 19.0),
    grid_point(3.0, 19.0),
];
const FOLDER_TAB: [Point<Steps>; 4] = [
    grid_point(3.0, 8.0),
    grid_point(3.0, 5.0),
    grid_point(10.0, 5.0),
    grid_point(12.0, 8.0),
];
const CHECK: [Point<Steps>; 3] = [
    grid_point(7.5, 12.5),
    grid_point(10.5, 15.5),
    grid_point(16.5, 9.0),
];

#[derive(Clone, Copy)]
pub(crate) enum Icon {
    Book,
    Folder,
    Search,
    Lines,
    Page,
    Interface,
    EmptyRing,
    RingFilledTo { share: f32 },
    Check,
    DashedRing,
}

#[derive(Clone, Copy)]
pub(crate) struct Colours {
    pub(crate) drawing: Hsla,
    pub(crate) unfilled_ring: Hsla,
    pub(crate) behind: Hsla,
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
struct Steps(f32);

#[derive(Clone, Copy)]
struct Grid {
    origin: Point<Pixels>,
    step: Pixels,
}

#[derive(Clone, Copy)]
enum LineEnd {
    Open,
    Closed,
}

impl Grid {
    fn length(self, Steps(count): Steps) -> Pixels {
        self.step * count
    }

    fn at(self, position: Point<Steps>) -> Point<Pixels> {
        point(
            self.origin.x + self.length(position.x),
            self.origin.y + self.length(position.y),
        )
    }

    fn all_at(self, positions: &[Point<Steps>]) -> Vec<Point<Pixels>> {
        positions
            .iter()
            .map(|position| self.at(*position))
            .collect()
    }

    fn stroke(self, width: Steps) -> PathBuilder {
        PathBuilder::fill().with_style(PathStyle::Stroke(StrokeOptions {
            line_width: f32::from(self.length(width)),
            line_cap: LineCap::Round,
            line_join: LineJoin::Round,
            ..StrokeOptions::default()
        }))
    }

    fn radii(self, radius: Steps) -> Point<Pixels> {
        point(self.length(radius), self.length(radius))
    }
}

const fn grid_point(left: f32, top: f32) -> Point<Steps> {
    point(Steps(left), Steps(top))
}

fn paint(builder: PathBuilder, colour: Hsla, window: &mut Window) {
    match builder.build() {
        Ok(path) => window.paint_path(path, colour),
        Err(error) => eprintln!("lege: an icon was not painted: {error}"),
    }
}

fn paint_line(
    grid: Grid,
    points: &[Point<Steps>],
    end: LineEnd,
    width: Steps,
    colour: Hsla,
    window: &mut Window,
) {
    let mut builder = grid.stroke(width);
    builder.add_polygon(&grid.all_at(points), matches!(end, LineEnd::Closed));
    paint(builder, colour, window);
}

fn paint_text_lines(grid: Grid, lines: &[[Point<Steps>; 2]], colour: Hsla, window: &mut Window) {
    for line in lines {
        paint_line(grid, line, LineEnd::Open, DRAWING_STROKE, colour, window);
    }
}

fn paint_edge(grid: Grid, corners: &[Point<Steps>], colour: Hsla, window: &mut Window) {
    paint_line(
        grid,
        corners,
        LineEnd::Closed,
        DRAWING_STROKE,
        colour,
        window,
    );
}

fn add_arc_clockwise_from_top(
    builder: &mut PathBuilder,
    grid: Grid,
    centre: Point<Steps>,
    radius: Steps,
    circle_share: f32,
) {
    let top = grid_point(centre.x.0, centre.y.0 - radius.0);
    let bottom = grid_point(centre.x.0, centre.y.0 + radius.0);
    builder.move_to(grid.at(top));
    if circle_share >= WHOLE_CIRCLE {
        builder.arc_to(grid.radii(radius), px(0.0), false, true, grid.at(bottom));
        builder.arc_to(grid.radii(radius), px(0.0), false, true, grid.at(top));
        builder.close();
        return;
    }
    let angle = circle_share * TAU;
    let end = grid_point(
        centre.x.0 + radius.0 * angle.sin(),
        centre.y.0 - radius.0 * angle.cos(),
    );
    builder.arc_to(
        grid.radii(radius),
        px(0.0),
        circle_share > HALF_CIRCLE,
        true,
        grid.at(end),
    );
}

fn paint_ring(grid: Grid, circle_share: f32, colour: Hsla, window: &mut Window) {
    if circle_share <= 0.0 {
        return;
    }
    let mut builder = PathBuilder::fill().with_style(PathStyle::Stroke(StrokeOptions {
        line_width: f32::from(grid.length(RING_STROKE)),
        ..StrokeOptions::default()
    }));
    add_arc_clockwise_from_top(&mut builder, grid, GRID_CENTRE, RING_RADIUS, circle_share);
    paint(builder, colour, window);
}

fn paint_icon(icon: Icon, colours: Colours, bounds: Bounds<Pixels>, window: &mut Window) {
    let grid = Grid {
        origin: bounds.origin,
        step: bounds.size.width / GRID_SIDE.0,
    };
    let open = LineEnd::Open;
    match icon {
        Icon::Book => paint_text_lines(grid, &BOOK_LINES, colours.drawing, window),
        Icon::Folder => {
            paint_edge(grid, &FOLDER_BODY, colours.drawing, window);
            paint_line(
                grid,
                &FOLDER_TAB,
                open,
                DRAWING_STROKE,
                colours.drawing,
                window,
            );
        }
        Icon::Search => {
            let mut glass = grid.stroke(DRAWING_STROKE);
            add_arc_clockwise_from_top(
                &mut glass,
                grid,
                SEARCH_GLASS_CENTRE,
                SEARCH_GLASS_RADIUS,
                WHOLE_CIRCLE,
            );
            paint(glass, colours.drawing, window);
            paint_line(
                grid,
                &SEARCH_GLASS_HANDLE,
                open,
                DRAWING_STROKE,
                colours.drawing,
                window,
            );
        }
        Icon::Lines => paint_text_lines(grid, &TEXT_LINES, colours.drawing, window),
        Icon::Page => {
            paint_edge(grid, &PAGE_EDGE, colours.drawing, window);
            paint_text_lines(grid, &PAGE_LINES, colours.drawing, window);
        }
        Icon::Interface => {
            paint_edge(grid, &WINDOW_EDGE, colours.drawing, window);
            let mut filled_box = PathBuilder::fill();
            filled_box.add_polygon(&grid.all_at(&BOX_IN_WINDOW), true);
            paint(filled_box, colours.drawing, window);
        }
        Icon::EmptyRing => paint_ring(grid, WHOLE_CIRCLE, colours.unfilled_ring, window),
        Icon::RingFilledTo { share } => {
            paint_ring(grid, WHOLE_CIRCLE, colours.unfilled_ring, window);
            paint_ring(grid, share, colours.drawing, window);
        }
        Icon::Check => {
            let mut disc = PathBuilder::fill();
            add_arc_clockwise_from_top(
                &mut disc,
                grid,
                GRID_CENTRE,
                FINISHED_DISC_RADIUS,
                WHOLE_CIRCLE,
            );
            paint(disc, colours.drawing, window);
            paint_line(grid, &CHECK, open, CHECK_STROKE, colours.behind, window);
        }
        Icon::DashedRing => {
            let dash_and_gap = MOVED_RING_DASH_AND_GAP.map(|length| grid.length(length));
            let mut ring = PathBuilder::fill()
                .with_style(PathStyle::Stroke(StrokeOptions {
                    line_width: f32::from(grid.length(RING_STROKE)),
                    ..StrokeOptions::default()
                }))
                .dash_array(&dash_and_gap);
            add_arc_clockwise_from_top(&mut ring, grid, GRID_CENTRE, RING_RADIUS, WHOLE_CIRCLE);
            paint(ring, colours.drawing, window);
        }
    }
}

pub(crate) fn drawn(icon: Icon, colours: Colours) -> Canvas<()> {
    let side = match icon {
        Icon::Book | Icon::Folder | Icon::Search => SIDE,
        Icon::Lines | Icon::Page | Icon::Interface => TAB_PICTURE_SIDE,
        Icon::EmptyRing | Icon::RingFilledTo { .. } | Icon::Check | Icon::DashedRing => {
            STATE_MARK_SIDE
        }
    };
    canvas(
        |_, _, _| {},
        move |bounds, _, window, _| paint_icon(icon, colours, bounds, window),
    )
    .flex_none()
    .size(side)
}
