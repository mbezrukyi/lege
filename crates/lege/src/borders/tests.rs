use content::BorderStyle;
use gpui::DevicePixels;
use layout::pages::Side;

use super::{Extent, Shade, Stroke, strokes_of};

const LENGTH: i32 = 20;

fn with_square_ends(thickness: i32) -> Extent {
    with_corners(thickness, 0, 0)
}

fn with_corners(thickness: i32, start_corner: i32, end_corner: i32) -> Extent {
    Extent {
        thickness: DevicePixels(thickness),
        length: DevicePixels(LENGTH),
        start_corner: DevicePixels(start_corner),
        end_corner: DevicePixels(end_corner),
    }
}

fn shades_from_outer_edge(side: Side, style: BorderStyle, thickness: i32) -> String {
    let strokes = strokes_of(side, style, &with_square_ends(thickness));
    (0..thickness)
        .map(DevicePixels)
        .map(|depth| {
            let stroke = strokes.iter().find(|stroke| stroke.depth.contains(&depth));
            match stroke.map(|stroke| stroke.shade) {
                Some(Shade::Plain) => '=',
                Some(Shade::Shadowed) => '#',
                Some(Shade::Lit) => '+',
                None => ' ',
            }
        })
        .collect()
}

fn spans_of(strokes: &[Stroke]) -> Vec<(i32, i32)> {
    strokes
        .iter()
        .map(|stroke| (stroke.span.start.0, stroke.span.end.0))
        .collect()
}

#[test]
fn double_border_is_two_lines_with_space_between_them() {
    let shades = |thickness| shades_from_outer_edge(Side::Top, BorderStyle::Double, thickness);
    assert_eq!(shades(3), "= =");
    assert_eq!(shades(4), "=  =");
    assert_eq!(shades(5), "== ==");
    assert_eq!(shades(6), "==  ==");
    assert_eq!(shades(9), "===   ===");
}

#[test]
fn pressed_in_border_is_shadowed_at_top_and_left_and_raised_one_is_lit_there() {
    for (side, pressed_in, raised) in [
        (Side::Top, "##", "++"),
        (Side::Left, "##", "++"),
        (Side::Bottom, "++", "##"),
        (Side::Right, "++", "##"),
    ] {
        let shades = |style| shades_from_outer_edge(side, style, 2);
        assert_eq!(shades(BorderStyle::Inset), pressed_in, "{side:?}");
        assert_eq!(shades(BorderStyle::Outset), raised, "{side:?}");
    }
}

#[test]
fn groove_is_pressed_in_outside_and_raised_inside_and_ridge_is_reversed() {
    for (side, groove, ridge) in [
        (Side::Top, "###++", "+++##"),
        (Side::Left, "###++", "+++##"),
        (Side::Bottom, "+++##", "###++"),
        (Side::Right, "+++##", "###++"),
    ] {
        let shades = |style| shades_from_outer_edge(side, style, 5);
        assert_eq!(shades(BorderStyle::Groove), groove, "{side:?}");
        assert_eq!(shades(BorderStyle::Ridge), ridge, "{side:?}");
    }
}

#[test]
fn border_too_thin_for_its_style_is_solid() {
    let shades = |style, thickness| shades_from_outer_edge(Side::Top, style, thickness);
    assert_eq!(shades(BorderStyle::Groove, 1), "=");
    assert_eq!(shades(BorderStyle::Ridge, 1), "=");
    assert_eq!(shades(BorderStyle::Double, 1), "=");
    assert_eq!(shades(BorderStyle::Double, 2), "==");
    assert_eq!(shades(BorderStyle::Inset, 1), "#");
}

#[test]
fn two_borders_share_their_corner_on_its_diagonal() {
    let square = strokes_of(Side::Top, BorderStyle::Inset, &with_corners(3, 3, 0));
    assert_eq!(spans_of(&square), [(0, 20), (1, 20), (2, 20)]);
    let below_wider_border = strokes_of(Side::Left, BorderStyle::Ridge, &with_corners(2, 0, 6));
    assert_eq!(spans_of(&below_wider_border), [(0, 20), (0, 17)]);
    let beside_thinner_border = strokes_of(Side::Top, BorderStyle::Outset, &with_corners(4, 2, 2));
    assert_eq!(
        spans_of(&beside_thinner_border),
        [(0, 20), (0, 20), (1, 19), (1, 19)]
    );
}

#[test]
fn stroke_that_corners_leave_no_room_for_is_not_drawn() {
    let strokes = strokes_of(Side::Top, BorderStyle::Inset, &with_corners(4, 16, 16));
    assert_eq!(spans_of(&strokes), [(0, 20), (4, 16), (8, 12)]);
}

#[test]
fn dashes_and_dots_run_from_end_to_end_with_even_gaps() {
    let spans = |style, thickness| {
        let strokes = strokes_of(Side::Top, style, &with_square_ends(thickness));
        assert!(strokes.iter().all(|stroke| stroke.shade == Shade::Plain));
        assert!(strokes.iter().all(|stroke| stroke.depth.end.0 == thickness));
        spans_of(&strokes)
    };
    assert_eq!(
        spans(BorderStyle::Dashed, 1),
        [(0, 3), (5, 8), (11, 14), (17, 20)]
    );
    assert_eq!(spans(BorderStyle::Dotted, 4), [(0, 4), (8, 12), (16, 20)]);
    assert_eq!(spans(BorderStyle::Dashed, 4), [(0, 20)]);
}

#[test]
fn border_that_book_does_not_draw_has_no_strokes() {
    for style in [BorderStyle::None, BorderStyle::Hidden] {
        assert_eq!(strokes_of(Side::Top, style, &with_square_ends(2)), []);
    }
}
