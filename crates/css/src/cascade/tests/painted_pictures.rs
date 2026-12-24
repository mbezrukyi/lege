use super::style_of;
use crate::cascade::{Length, Referrer};
use crate::{BoxArea, Offset, PaintedPicture, PaintedPosition, PaintedSize, Repeat, Repeats};

const LEAF: &str = "<div><p ask></p></div>";

fn painted(declarations: &str) -> Vec<PaintedPicture> {
    style_of(&format!("p {{ {declarations} }}"), LEAF).painted_pictures()
}

fn only(declarations: &str) -> PaintedPicture {
    let pictures = painted(declarations);
    assert_eq!(pictures.len(), 1, "{declarations}");
    pictures[0].clone()
}

fn hrefs(declarations: &str) -> Vec<String> {
    painted(declarations)
        .into_iter()
        .map(|picture| picture.url.href)
        .collect()
}

fn at(percent: f32, distance: Length) -> Offset<Length> {
    Offset { percent, distance }
}

fn position(value: &str) -> Option<(Offset<Length>, Offset<Length>)> {
    let declarations =
        format!("background: url(a.png) 7px 7px; background-position: {value}; color: red");
    let PaintedPosition {
        horizontal,
        vertical,
    } = only(&declarations).position;
    let unread = at(0.0, Length::Pixels(7.0));
    ((horizontal, vertical) != (unread, unread)).then_some((horizontal, vertical))
}

#[test]
fn picture_is_repeated_from_corner_at_own_size_when_book_says_nothing_else() {
    let picture = only("background-image: url(\"Leaf One.png\")");
    assert_eq!(picture.url.href, "Leaf One.png");
    assert!(matches!(picture.url.referrer, Referrer::Stylesheet(_)));
    assert_eq!(
        picture.size,
        PaintedSize::Given {
            width: Length::Auto,
            height: Length::Auto
        }
    );
    let corner = at(0.0, Length::ZERO);
    assert_eq!(
        (picture.position.horizontal, picture.position.vertical),
        (corner, corner)
    );
    assert_eq!(
        (picture.repeat.horizontal, picture.repeat.vertical),
        (Repeat::Repeat, Repeat::Repeat)
    );
    assert_eq!(
        (picture.origin, picture.clip),
        (BoxArea::Padding, BoxArea::Border)
    );
}

#[test]
fn position_takes_one_to_four_words_in_either_order() {
    let zero = Length::ZERO;
    let (start, centre, end) = (at(0.0, zero), at(50.0, zero), at(100.0, zero));
    let ten = at(0.0, Length::Pixels(10.0));
    let ten_from_end = at(100.0, Length::Pixels(-10.0));
    for (value, expected) in [
        ("center", (centre, centre)),
        ("top", (centre, start)),
        ("right", (end, centre)),
        ("10px", (ten, centre)),
        ("left bottom", (start, end)),
        ("bottom left", (start, end)),
        ("center left", (start, centre)),
        ("top center", (centre, start)),
        ("0px 10px", (start, ten)),
        ("25% 1em", (at(25.0, zero), at(0.0, Length::TextSizes(1.0)))),
        ("right 10px bottom 10px", (ten_from_end, ten_from_end)),
        ("bottom 10px right", (end, ten_from_end)),
        ("center bottom 10px", (centre, ten_from_end)),
        ("left 10px top 20%", (ten, at(20.0, zero))),
        ("right 20% center", (at(80.0, zero), centre)),
        ("right 1em top", (at(100.0, Length::TextSizes(-1.0)), start)),
    ] {
        assert_eq!(position(value), Some(expected), "{value}");
    }
}

#[test]
fn position_that_breaks_css_is_not_read() {
    for value in [
        "left right",
        "top bottom",
        "top 10px",
        "10px left",
        "10px 10px 10px",
        "center 10px top",
        "left 10px 10px",
        "left 10px top 10px 10px",
        "middle",
        "10",
    ] {
        assert_eq!(position(value), None, "{value}");
    }
}

#[test]
fn size_is_contain_cover_or_one_or_two_sides() {
    let size = |value: &str| {
        only(&format!(
            "background: url(a.png) 0 0 / cover; background-size: {value}"
        ))
        .size
    };
    let given = |width, height| PaintedSize::Given { width, height };
    assert_eq!(size("contain"), PaintedSize::Contain);
    assert_eq!(size("3em"), given(Length::TextSizes(3.0), Length::Auto));
    assert_eq!(
        size("auto 100%"),
        given(Length::Auto, Length::Percent(100.0))
    );
    assert_eq!(size("-1px"), PaintedSize::Cover);
    assert_eq!(size("1px 2px 3px"), PaintedSize::Cover);
}

#[test]
fn repeat_takes_one_word_for_both_axes_or_one_for_each() {
    let repeat = |value: &str| {
        let Repeats {
            horizontal,
            vertical,
        } = only(&format!(
            "background: url(a.png) no-repeat; background-repeat: {value}"
        ))
        .repeat;
        (horizontal, vertical)
    };
    assert_eq!(repeat("repeat-x"), (Repeat::Repeat, Repeat::Once));
    assert_eq!(repeat("repeat-y"), (Repeat::Once, Repeat::Repeat));
    assert_eq!(repeat("space"), (Repeat::Space, Repeat::Space));
    assert_eq!(repeat("round no-repeat"), (Repeat::Round, Repeat::Once));
    assert_eq!(repeat("repeat-x repeat"), (Repeat::Once, Repeat::Once));
}

#[test]
fn shorthand_reads_every_part_in_any_order() {
    let picture = only(
        "background: content-box no-repeat fixed right 1em/2em auto #eee url(a.png) border-box",
    );
    assert_eq!(picture.url.href, "a.png");
    assert_eq!(picture.position.horizontal, at(100.0, Length::ZERO));
    assert_eq!(picture.position.vertical, at(0.0, Length::TextSizes(1.0)));
    assert_eq!(
        picture.size,
        PaintedSize::Given {
            width: Length::TextSizes(2.0),
            height: Length::Auto
        }
    );
    assert_eq!(picture.repeat.horizontal, Repeat::Once);
    assert_eq!(
        (picture.origin, picture.clip),
        (BoxArea::Content, BoxArea::Border)
    );
    let one_area = only("background: url(a.png) padding-box");
    assert_eq!(
        (one_area.origin, one_area.clip),
        (BoxArea::Padding, BoxArea::Padding)
    );
}

#[test]
fn shorthand_takes_away_what_earlier_declarations_set() {
    assert!(painted("background-image: url(a.png); background: red").is_empty());
    let picture = only("background-size: cover; background: url(a.png)");
    assert_ne!(picture.size, PaintedSize::Cover);
}

#[test]
fn broken_shorthand_changes_nothing() {
    for value in [
        "url(b.png) url(c.png)",
        "url(b.png) 0 0 / ",
        "url(b.png) / cover",
        "url(b.png) no-repeat repeat-x left no-repeat",
        "url(b.png) scroll fixed",
        "url(b.png) red, url(c.png)",
        "url(b.png) border-box padding-box content-box",
    ] {
        let declarations = format!("background-image: url(a.png); background: {value}");
        assert_eq!(hrefs(&declarations), ["a.png"], "{value}");
    }
}

#[test]
fn layers_repeat_values_in_shorter_lists() {
    let pictures = painted(
        "background-image: url(a.png), none, url(c.png), url(d.png);
         background-size: contain, cover",
    );
    let found: Vec<_> = pictures
        .iter()
        .map(|picture| (picture.url.href.as_str(), picture.size))
        .collect();
    assert_eq!(
        found,
        [
            ("a.png", PaintedSize::Contain),
            ("c.png", PaintedSize::Contain),
            ("d.png", PaintedSize::Cover)
        ]
    );
}

#[test]
fn gradient_is_read_and_paints_no_picture() {
    let gradient = "linear-gradient(to right, rgba(255, 255, 255, 0) 42.5%, red 42.5%)";
    assert!(
        painted(&format!(
            "background-image: url(a.png); background-image: {gradient}"
        ))
        .is_empty()
    );
    assert_eq!(
        hrefs(&format!("background: {gradient}, url(a.png)")),
        ["a.png"]
    );
}

#[test]
fn painted_picture_is_inherited_only_when_book_asks() {
    let inside = |rules: &str| style_of(rules, LEAF).painted_pictures().len();
    assert_eq!(inside("div { background: url(a.png) }"), 0);
    assert_eq!(
        inside("div { background: url(a.png) } p { background: inherit }"),
        1
    );
    assert_eq!(
        inside("div { background: url(a.png) } p { background-image: inherit }"),
        1
    );
}
