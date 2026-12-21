use content::{Length, PictureSize, PictureStyle, TextSizes};

use super::{Extent, Lengths, extent_of};
use crate::Pixels;

const OWN_SIZE: PictureSize = PictureSize {
    width: 200,
    height: 100,
};
const LENGTHS: Lengths = Lengths {
    text_size: Pixels(20.0),
    percent_base: Some(Pixels(400.0)),
};

fn pixels(length: f32) -> Length {
    Length::Pixels(Pixels(length))
}

fn extent(width: f32, height: f32) -> Extent {
    Extent {
        width: Pixels(width),
        height: Pixels(height),
    }
}

fn extent_with(style: PictureStyle) -> Extent {
    extent_of(OWN_SIZE, &style, LENGTHS)
}

#[test]
fn picture_with_no_size_has_its_own_size() {
    assert_eq!(extent_with(PictureStyle::default()), extent(200.0, 100.0));
}

#[test]
fn one_side_given_sets_other_by_shape_of_file() {
    let width_only = PictureStyle {
        width: pixels(50.0),
        ..PictureStyle::default()
    };
    assert_eq!(extent_with(width_only), extent(50.0, 25.0));
    let height_only = PictureStyle {
        height: pixels(300.0),
        ..PictureStyle::default()
    };
    assert_eq!(extent_with(height_only), extent(600.0, 300.0));
}

#[test]
fn both_sides_given_change_shape() {
    let style = PictureStyle {
        width: pixels(40.0),
        height: pixels(50.0),
        ..PictureStyle::default()
    };
    assert_eq!(extent_with(style), extent(40.0, 50.0));
}

#[test]
fn text_sizes_count_from_text_size_and_percent_from_its_base() {
    let in_text_sizes = PictureStyle {
        width: Length::TextSizes(TextSizes(2.0)),
        ..PictureStyle::default()
    };
    assert_eq!(extent_with(in_text_sizes), extent(40.0, 20.0));
    let in_percent = PictureStyle {
        width: Length::Percent(0.5),
        ..PictureStyle::default()
    };
    assert_eq!(extent_with(in_percent), extent(200.0, 100.0));
}

#[test]
fn height_in_percent_counts_as_auto() {
    let style = PictureStyle {
        height: Length::Percent(0.5),
        ..PictureStyle::default()
    };
    assert_eq!(extent_with(style), extent(200.0, 100.0));
}

#[test]
fn limits_of_picture_with_no_size_keep_its_shape() {
    let narrowed = PictureStyle {
        max_width: Some(Length::Percent(0.25)),
        ..PictureStyle::default()
    };
    assert_eq!(extent_with(narrowed), extent(100.0, 50.0));
    let widened = PictureStyle {
        min_height: pixels(150.0),
        ..PictureStyle::default()
    };
    assert_eq!(extent_with(widened), extent(300.0, 150.0));
    let both_too_large = PictureStyle {
        max_width: Some(pixels(150.0)),
        max_height: Some(pixels(50.0)),
        ..PictureStyle::default()
    };
    assert_eq!(extent_with(both_too_large), extent(100.0, 50.0));
}

#[test]
fn least_width_wins_over_largest() {
    let style = PictureStyle {
        min_width: pixels(120.0),
        max_width: Some(pixels(80.0)),
        ..PictureStyle::default()
    };
    assert_eq!(extent_with(style), extent(120.0, 60.0));
}

#[test]
fn limit_on_side_that_book_does_not_give_changes_shape() {
    let style = PictureStyle {
        width: pixels(300.0),
        max_height: Some(pixels(100.0)),
        ..PictureStyle::default()
    };
    assert_eq!(extent_with(style), extent(300.0, 100.0));
}

#[test]
fn shrunk_picture_keeps_its_shape_and_is_never_enlarged() {
    let large = extent(400.0, 200.0);
    assert_eq!(
        large.shrunk_to(Pixels(100.0), Pixels(1000.0)),
        extent(100.0, 50.0)
    );
    assert_eq!(
        large.shrunk_to(Pixels(1000.0), Pixels(20.0)),
        extent(40.0, 20.0)
    );
    assert_eq!(large.shrunk_to(Pixels(1000.0), Pixels(1000.0)), large);
}
