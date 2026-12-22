use std::ops::Range;

use content::BorderStyle;
use gpui::{Bounds, DevicePixels, Window, fill, point, px};
use layout::Pixels;
use layout::pages::{Border, Side};

use crate::theme::Colours;

const DASH_LENGTH: i32 = 3;
const DOT_LENGTH: i32 = 1;
const THINNEST: DevicePixels = DevicePixels(1);
const THINNEST_IN_TWO_SHADES: DevicePixels = DevicePixels(2);
const THINNEST_DOUBLE: DevicePixels = DevicePixels(3);
const THINNEST_WITH_ROUND_DOTS: DevicePixels = DevicePixels(3);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Shade {
    Plain,
    Shadowed,
    Lit,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Stroke {
    depth: Range<DevicePixels>,
    span: Range<DevicePixels>,
    shade: Shade,
}

struct Extent {
    thickness: DevicePixels,
    length: DevicePixels,
    start_corner: DevicePixels,
    end_corner: DevicePixels,
}

impl Shade {
    fn of_pressed_in(side: Side) -> Shade {
        match side {
            Side::Top | Side::Left => Shade::Shadowed,
            Side::Bottom | Side::Right => Shade::Lit,
        }
    }

    fn of_raised(side: Side) -> Shade {
        match side {
            Side::Top | Side::Left => Shade::Lit,
            Side::Bottom | Side::Right => Shade::Shadowed,
        }
    }
}

impl Extent {
    fn whole(&self) -> Stroke {
        Stroke {
            depth: DevicePixels(0)..self.thickness,
            span: DevicePixels(0)..self.length,
            shade: Shade::Plain,
        }
    }

    fn dashes(&self, dash_length: i32) -> Vec<Stroke> {
        let dash = DevicePixels(self.thickness.0 * dash_length);
        let count = (self.length + dash + dash).0 / (dash + dash).0;
        if count < 2 {
            return vec![self.whole()];
        }
        let last_start = self.length - dash;
        (0..count)
            .map(|index| {
                let start = last_start.0 * index / (count - 1);
                Stroke {
                    span: DevicePixels(start)..DevicePixels(start) + dash,
                    ..self.whole()
                }
            })
            .collect()
    }

    fn span_at(&self, depth: DevicePixels) -> Range<DevicePixels> {
        let part_of = |corner: DevicePixels| corner.0 * depth.0 / self.thickness.0;
        let start = DevicePixels(part_of(self.start_corner));
        let end = self.length - DevicePixels(part_of(self.end_corner));
        start..end
    }
}

fn style_at(thickness: DevicePixels, style: BorderStyle) -> BorderStyle {
    match style {
        BorderStyle::Double if thickness < THINNEST_DOUBLE => BorderStyle::Solid,
        BorderStyle::Groove | BorderStyle::Ridge if thickness < THINNEST_IN_TWO_SHADES => {
            BorderStyle::Solid
        }
        style => style,
    }
}

fn shade_at(
    depth: DevicePixels,
    thickness: DevicePixels,
    side: Side,
    style: BorderStyle,
) -> Option<Shade> {
    let is_in_outer_half = depth + depth < thickness;
    match style {
        BorderStyle::None | BorderStyle::Hidden => None,
        BorderStyle::Solid | BorderStyle::Dashed | BorderStyle::Dotted => Some(Shade::Plain),
        BorderStyle::Double => {
            let line = (thickness + DevicePixels(1)) / 3;
            let is_between_lines = line <= depth && depth < thickness - line;
            (!is_between_lines).then_some(Shade::Plain)
        }
        BorderStyle::Inset => Some(Shade::of_pressed_in(side)),
        BorderStyle::Outset => Some(Shade::of_raised(side)),
        BorderStyle::Groove if is_in_outer_half => Some(Shade::of_pressed_in(side)),
        BorderStyle::Groove => Some(Shade::of_raised(side)),
        BorderStyle::Ridge if is_in_outer_half => Some(Shade::of_raised(side)),
        BorderStyle::Ridge => Some(Shade::of_pressed_in(side)),
    }
}

fn strokes_of(side: Side, style: BorderStyle, extent: &Extent) -> Vec<Stroke> {
    match style_at(extent.thickness, style) {
        BorderStyle::Solid => vec![extent.whole()],
        BorderStyle::Dashed => extent.dashes(DASH_LENGTH),
        BorderStyle::Dotted => extent.dashes(DOT_LENGTH),
        style => (0..extent.thickness.0)
            .map(DevicePixels)
            .filter_map(|depth| {
                Some(Stroke {
                    depth: depth..depth + DevicePixels(1),
                    span: extent.span_at(depth),
                    shade: shade_at(depth, extent.thickness, side, style)?,
                })
            })
            .filter(|stroke| stroke.span.start < stroke.span.end)
            .collect(),
    }
}

pub(crate) fn paint(border: &Border, colours: &Colours, window: &mut Window) {
    let scale_factor = window.scale_factor();
    let snapped = |position: Pixels| window.pixel_snap(px(position.0));
    let Bounds { origin, size } = Bounds::from_corners(
        point(snapped(border.left), snapped(border.top)),
        point(
            snapped(border.left + border.width),
            snapped(border.top + border.height),
        ),
    )
    .to_device_pixels(scale_factor);
    let (left, top) = (origin.x, origin.y);
    let (right, bottom) = (left + size.width, top + size.height);
    let (thickness, length) = match border.side {
        Side::Top | Side::Bottom => (border.height, size.width),
        Side::Left | Side::Right => (border.width, size.height),
    };
    let floored = |width: Pixels| DevicePixels((width.0.round() * scale_factor).floor() as i32);
    let extent = Extent {
        thickness: floored(thickness).max(THINNEST),
        length,
        start_corner: floored(border.corners.start),
        end_corner: floored(border.corners.end),
    };
    let dot_radius = match border.style {
        BorderStyle::Dotted if extent.thickness >= THINNEST_WITH_ROUND_DOTS => {
            px(extent.thickness.0 as f32 / scale_factor / 2.0)
        }
        _ => px(0.0),
    };
    for Stroke { depth, span, shade } in strokes_of(border.side, border.style, &extent) {
        let (from, to) = match border.side {
            Side::Top => (
                point(left + span.start, top + depth.start),
                point(left + span.end, top + depth.end),
            ),
            Side::Bottom => (
                point(left + span.start, bottom - depth.end),
                point(left + span.end, bottom - depth.start),
            ),
            Side::Left => (
                point(left + depth.start, top + span.start),
                point(left + depth.end, top + span.end),
            ),
            Side::Right => (
                point(right - depth.end, top + span.start),
                point(right - depth.start, top + span.end),
            ),
        };
        let colour = match shade {
            Shade::Plain => colours.grey_text,
            Shade::Shadowed => colours.shadowed_border,
            Shade::Lit => colours.lit_border,
        };
        let bounds = Bounds::from_corners(from, to).to_pixels(scale_factor);
        window.paint_quad(fill(bounds, colour).corner_radii(dot_radius));
    }
}

#[cfg(test)]
mod tests;
