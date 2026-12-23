use content::{Length, PictureFile, TextSizes};

use super::*;
use crate::decoration::NO_SIDES;

const TEXT_SIZE: Pixels = Pixels(10.0);
const OWN: PictureSize = PictureSize {
    width: 20,
    height: 10,
};
const ONCE: Repeats = both(Repeat::Once);

const fn both(repeat: Repeat) -> Repeats {
    Repeats {
        horizontal: repeat,
        vertical: repeat,
    }
}

const fn px(pixels: f32) -> Length {
    Length::Pixels(Pixels(pixels))
}

const fn at(share_of_free_room: f32, distance: Length) -> Offset {
    Offset {
        share_of_free_room,
        distance,
    }
}

fn area(sides: Range<f32>, heights: Range<f32>) -> Area {
    Area {
        sides: Pixels(sides.start)..Pixels(sides.end),
        heights: Pixels(heights.start)..Pixels(heights.end),
    }
}

fn extent(size: PaintedSize, repeat: Repeats) -> Option<(f32, f32)> {
    copy_extent(OWN, size, repeat, &area(0.0..100.0, 0.0..60.0), TEXT_SIZE)
        .map(|extent| (extent.width.0, extent.height.0))
}

fn given(width: Length, height: Length) -> PaintedSize {
    PaintedSize::Given { width, height }
}

fn row(offset: Offset, repeat: Repeat) -> (f32, Option<f32>) {
    let origin = Pixels(5.0)..Pixels(105.0);
    let row = CopiesInRow::along(&origin, Pixels(30.0), offset, repeat, TEXT_SIZE);
    (row.start.0, row.step.map(|step| step.0))
}

fn starts(start: f32, step: Option<f32>, shown: Range<f32>) -> Vec<f32> {
    CopiesInRow {
        start: Pixels(start),
        length: Pixels(10.0),
        step: step.map(Pixels),
    }
    .starts_within(&(Pixels(shown.start)..Pixels(shown.end)))
    .map(|start| start.0)
    .collect()
}

#[test]
fn copy_has_own_size_unless_book_gives_one() {
    let auto = Length::Auto;
    assert_eq!(extent(given(auto, auto), ONCE), Some((20.0, 10.0)));
    assert_eq!(extent(given(px(40.0), auto), ONCE), Some((40.0, 20.0)));
    assert_eq!(
        extent(given(auto, Length::Percent(0.5)), ONCE),
        Some((60.0, 30.0))
    );
    let ems = Length::TextSizes(TextSizes(3.0));
    assert_eq!(extent(given(ems, ems), ONCE), Some((30.0, 30.0)));
}

#[test]
fn contained_copy_fits_and_covering_copy_fills() {
    assert_eq!(extent(PaintedSize::Contain, ONCE), Some((100.0, 50.0)));
    assert_eq!(extent(PaintedSize::Cover, ONCE), Some((120.0, 60.0)));
}

#[test]
fn copy_with_no_width_is_not_painted() {
    assert_eq!(extent(given(px(0.0), px(5.0)), ONCE), None);
    let no_room = area(0.0..0.0, 0.0..60.0);
    assert!(copy_extent(OWN, PaintedSize::Contain, ONCE, &no_room, TEXT_SIZE).is_none());
}

#[test]
fn rounded_copies_fill_room_and_keep_shape_when_other_side_is_free() {
    let round = both(Repeat::Round);
    assert_eq!(
        extent(given(px(30.0), px(25.0)), round),
        Some((100.0 / 3.0, 30.0))
    );
    let round_across = Repeats {
        horizontal: Repeat::Round,
        vertical: Repeat::Repeat,
    };
    let (width, height) = extent(given(px(45.0), Length::Auto), round_across).unwrap_or_default();
    assert_eq!((width, height), (50.0, 25.0));
}

#[test]
fn offset_is_share_of_free_room_and_distance() {
    assert_eq!(row(at(0.0, px(6.0)), Repeat::Once), (11.0, None));
    assert_eq!(row(at(0.5, px(0.0)), Repeat::Once), (40.0, None));
    assert_eq!(row(at(1.0, px(-10.0)), Repeat::Once), (65.0, None));
    assert_eq!(row(at(1.0, px(0.0)), Repeat::Repeat), (75.0, Some(30.0)));
}

#[test]
fn spaced_copies_reach_both_ends_and_lone_one_keeps_its_offset() {
    assert_eq!(row(at(0.5, px(0.0)), Repeat::Space), (5.0, Some(35.0)));
    let origin = Pixels(0.0)..Pixels(50.0);
    let lone = CopiesInRow::along(
        &origin,
        Pixels(30.0),
        at(1.0, px(0.0)),
        Repeat::Space,
        TEXT_SIZE,
    );
    assert_eq!((lone.start, lone.step), (Pixels(20.0), None));
}

#[test]
fn copies_cover_shown_part_on_both_sides_of_first() {
    assert_eq!(starts(12.0, Some(10.0), 0.0..30.0), [-8.0, 2.0, 12.0, 22.0]);
    assert_eq!(starts(0.0, Some(10.0), 10.0..30.0), [10.0, 20.0]);
    assert_eq!(starts(0.0, Some(15.0), 11.0..14.0), []);
    assert_eq!(starts(12.0, None, 0.0..30.0), [12.0]);
    assert_eq!(starts(40.0, None, 0.0..30.0), []);
}

#[test]
fn origin_and_clip_follow_borders_and_padding() {
    let painting = |origin: BoxArea, clip: BoxArea| {
        let painting = Painting {
            pictures: PaintedPicturesIndex(0),
            borders: Sides::all(Pixels(2.0)),
            padding: Sides {
                left: Pixels(5.0),
                ..NO_SIDES
            },
            part: area(0.0..50.0, 0.0..40.0),
            whole: Whole::ThisPart,
            copies: Vec::new(),
        };
        let picture = PaintedPicture {
            file: PictureFile {
                href: PictureHref("bell.png".to_string()),
                size: OWN,
            },
            size: given(Length::Auto, Length::Auto),
            position: content::PaintedPosition {
                horizontal: at(0.0, px(0.0)),
                vertical: at(0.0, px(0.0)),
            },
            repeat: ONCE,
            origin,
            clip,
        };
        let whole = painting.part.clone();
        let copies = PictureCopies::of(&picture, &painting, &whole, &whole, TEXT_SIZE);
        copies.map(|copies| (copies.across.start.0, copies.down.start.0, copies.shown))
    };
    assert_eq!(
        painting(BoxArea::Border, BoxArea::Border),
        Some((0.0, 0.0, area(0.0..50.0, 0.0..40.0)))
    );
    assert_eq!(
        painting(BoxArea::Padding, BoxArea::Padding),
        Some((2.0, 2.0, area(2.0..48.0, 2.0..38.0)))
    );
    assert_eq!(
        painting(BoxArea::Content, BoxArea::Content),
        Some((7.0, 2.0, area(7.0..48.0, 2.0..38.0)))
    );
}
