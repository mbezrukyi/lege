use super::{LineBox, PlacedPicture, Strut, VerticalPlace, room_for_picture};
use crate::Pixels;

const STRUT: Strut = Strut {
    above_baseline: Pixels(20.0),
    below_baseline: Pixels(6.0),
};
const PAGE_HEIGHT: Pixels = Pixels(260.0);

fn picture(height: f32, place: VerticalPlace) -> PlacedPicture {
    PlacedPicture {
        height: Pixels(height),
        place,
    }
}

fn holding(pictures: &[PlacedPicture]) -> LineBox {
    let mut line_box = LineBox::of(STRUT);
    line_box.hold_pictures(pictures);
    line_box
}

#[test]
fn picture_on_baseline_makes_line_taller_above_it_only() {
    let tall = picture(50.0, VerticalPlace::Raised(Pixels::ZERO));
    let line_box = holding(&[tall]);
    assert_eq!(line_box.above_baseline, Pixels(50.0));
    assert_eq!(line_box.below_baseline, STRUT.below_baseline);
    assert_eq!(line_box.top_of(tall), Pixels::ZERO);
}

#[test]
fn picture_lowered_below_baseline_makes_line_taller_below_it() {
    let lowered = picture(10.0, VerticalPlace::Raised(Pixels(-16.0)));
    let line_box = holding(&[lowered]);
    assert_eq!(line_box.above_baseline, STRUT.above_baseline);
    assert_eq!(line_box.below_baseline, Pixels(16.0));
    assert_eq!(line_box.top_of(lowered), Pixels(26.0));
}

#[test]
fn pictures_at_line_top_and_bottom_stand_at_its_edges() {
    let small_at_top = picture(10.0, VerticalPlace::LineTop);
    let small_at_bottom = picture(10.0, VerticalPlace::LineBottom);
    let line_box = holding(&[small_at_top, small_at_bottom]);
    assert_eq!(line_box.height(), STRUT.line_height());
    assert_eq!(line_box.top_of(small_at_top), Pixels::ZERO);
    assert_eq!(line_box.top_of(small_at_bottom), Pixels(16.0));
}

#[test]
fn tall_picture_at_line_top_makes_line_taller_below_letters() {
    let tall_at_top = picture(60.0, VerticalPlace::LineTop);
    let line_box = holding(&[tall_at_top]);
    assert_eq!(line_box.above_baseline, STRUT.above_baseline);
    assert_eq!(line_box.height(), Pixels(60.0));
    let tall_at_bottom = picture(60.0, VerticalPlace::LineBottom);
    let line_box = holding(&[tall_at_bottom]);
    assert_eq!(line_box.below_baseline, STRUT.below_baseline);
    assert_eq!(line_box.height(), Pixels(60.0));
    assert_eq!(line_box.top_of(tall_at_bottom), Pixels::ZERO);
}

#[test]
fn room_for_picture_leaves_what_rest_of_its_line_needs() {
    let tall = picture(1000.0, VerticalPlace::Raised(Pixels::ZERO));
    assert_eq!(
        room_for_picture(PAGE_HEIGHT, STRUT, tall),
        PAGE_HEIGHT - STRUT.below_baseline
    );
    let at_top = picture(1000.0, VerticalPlace::LineTop);
    assert_eq!(room_for_picture(PAGE_HEIGHT, STRUT, at_top), PAGE_HEIGHT);
}
