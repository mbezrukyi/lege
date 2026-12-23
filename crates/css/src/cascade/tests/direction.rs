use crate::cascade::{
    Border, BorderStyle, Clear, Direction, Float, Length, Sides, Size, TextAlign, UnicodeBidi,
};
use crate::directionality::attribute_text_direction;
use crate::test_tree::TestTree;

use super::style_of;

const LIST_INSET: Length = Length::Pixels(40.0);

fn direction_of(css_text: &str, markup: &str) -> Direction {
    style_of(css_text, markup).direction
}

fn unicode_bidi_of(css_text: &str, markup: &str) -> UnicodeBidi {
    style_of(css_text, markup).unicode_bidi
}

#[test]
fn dir_sets_direction_and_descendants_inherit_it() {
    assert_eq!(
        direction_of("", "<p dir=\"rtl\" ask></p>"),
        Direction::RightToLeft
    );
    assert_eq!(
        direction_of("", "<div dir=\"RTL\"><p><b ask></b></p></div>"),
        Direction::RightToLeft
    );
    assert_eq!(
        direction_of("", "<div dir=\"rtl\"><p dir=\"ltr\" ask></p></div>"),
        Direction::LeftToRight
    );
}

#[test]
fn text_with_no_dir_runs_from_left_to_right_whatever_its_letters() {
    assert_eq!(
        direction_of("", "<p ask>\u{5e9}\u{5dc}\u{5d5}\u{5dd}</p>"),
        Direction::LeftToRight
    );
}

#[test]
fn stylesheet_wins_over_dir() {
    for css_text in [
        "p { direction: ltr }",
        "* { direction: ltr }",
        "[dir=rtl] { direction: ltr }",
    ] {
        assert_eq!(
            direction_of(css_text, "<p dir=\"rtl\" ask></p>"),
            Direction::LeftToRight,
            "{css_text}"
        );
    }
    assert_eq!(
        direction_of("div { direction: rtl }", "<div><p ask></p></div>"),
        Direction::RightToLeft
    );
    assert_eq!(
        direction_of(
            "div { direction: rtl }",
            "<div><p dir=\"ltr\" ask></p></div>"
        ),
        Direction::LeftToRight
    );
}

#[test]
fn dir_that_says_nothing_known_takes_what_dir_around_it_says() {
    assert_eq!(
        direction_of(
            "section { direction: ltr }",
            "<div dir=\"rtl\"><section><p dir=\"sideways\" ask></p></section></div>"
        ),
        Direction::RightToLeft
    );
    assert_eq!(
        direction_of("div { direction: rtl }", "<div><p dir=\"\" ask></p></div>"),
        Direction::LeftToRight
    );
}

#[test]
fn auto_takes_direction_from_first_letter_inside() {
    let hebrew = "\u{5e9}\u{5dc}\u{5d5}\u{5dd}";
    let arabic = "\u{633}\u{644}\u{627}\u{645}";
    for (inside, direction) in [
        (format!("{hebrew} and more"), Direction::RightToLeft),
        (format!("{arabic} and more"), Direction::RightToLeft),
        (format!("And {hebrew}"), Direction::LeftToRight),
        (
            format!("\u{201c}12: <b>{hebrew}</b>"),
            Direction::RightToLeft,
        ),
        (format!("<bdi>And</bdi> {hebrew}"), Direction::RightToLeft),
        (
            format!("<b dir=\"ltr\">And</b> {hebrew}"),
            Direction::RightToLeft,
        ),
        (
            format!("<style>And</style><script>and</script> {hebrew}"),
            Direction::RightToLeft,
        ),
        (
            format!("<textarea>And</textarea> {hebrew}"),
            Direction::RightToLeft,
        ),
        ("1999 !".to_string(), Direction::LeftToRight),
        (String::new(), Direction::LeftToRight),
    ] {
        let markup = format!("<div dir=\"rtl\"><p dir=\"Auto\" ask>{inside}</p></div>");
        assert_eq!(direction_of("", &markup), direction, "{inside}");
    }
}

#[test]
fn bdi_takes_direction_from_its_own_first_letter_unless_it_has_dir() {
    let hebrew = "\u{5e9}\u{5dc}\u{5d5}\u{5dd}";
    let in_bdi = |attributes: &str, inside: &str| {
        direction_of("", &format!("<p><bdi {attributes}ask>{inside}</bdi></p>"))
    };
    assert_eq!(in_bdi("", hebrew), Direction::RightToLeft);
    assert_eq!(in_bdi("", "And"), Direction::LeftToRight);
    assert_eq!(in_bdi("dir=\"ltr\" ", hebrew), Direction::LeftToRight);
    assert_eq!(
        direction_of("", "<p dir=\"rtl\"><bdi ask>12</bdi></p>"),
        Direction::LeftToRight
    );
}

#[test]
fn elements_isolate_and_override_as_html_says() {
    for (markup, unicode_bidi) in [
        ("<p ask></p>", UnicodeBidi::Isolate),
        ("<ul><li ask></li></ul>", UnicodeBidi::Isolate),
        ("<p><span ask></span></p>", UnicodeBidi::Normal),
        ("<p><span dir=\"rtl\" ask></span></p>", UnicodeBidi::Isolate),
        (
            "<p><span dir=\"AUTO\" ask></span></p>",
            UnicodeBidi::Isolate,
        ),
        ("<p><span dir=\"up\" ask></span></p>", UnicodeBidi::Normal),
        ("<p><bdi ask></bdi></p>", UnicodeBidi::Isolate),
        ("<p><bdo ask></bdo></p>", UnicodeBidi::IsolateOverride),
        (
            "<p><bdo dir=\"rtl\" ask></bdo></p>",
            UnicodeBidi::IsolateOverride,
        ),
        ("<pre ask></pre>", UnicodeBidi::Isolate),
        ("<pre dir=\"auto\" ask></pre>", UnicodeBidi::Plaintext),
        ("<pre dir=\"rtl\" ask></pre>", UnicodeBidi::Isolate),
    ] {
        assert_eq!(unicode_bidi_of("", markup), unicode_bidi, "{markup}");
    }
}

#[test]
fn stylesheet_sets_unicode_bidi_and_nothing_inherits_it() {
    for (value, unicode_bidi) in [
        ("normal", UnicodeBidi::Normal),
        ("embed", UnicodeBidi::Embed),
        ("isolate", UnicodeBidi::Isolate),
        ("bidi-override", UnicodeBidi::BidiOverride),
        ("Isolate-Override", UnicodeBidi::IsolateOverride),
        ("plaintext", UnicodeBidi::Plaintext),
        ("-webkit-isolate", UnicodeBidi::IsolateOverride),
    ] {
        let css_text = format!("bdo {{ unicode-bidi: {value} }}");
        assert_eq!(
            unicode_bidi_of(&css_text, "<p><bdo dir=\"rtl\" ask></bdo></p>"),
            unicode_bidi,
            "{value}"
        );
    }
    let css_text = "span { unicode-bidi: bidi-override } i { unicode-bidi: inherit }";
    assert_eq!(
        unicode_bidi_of(css_text, "<span><b ask></b></span>"),
        UnicodeBidi::Normal
    );
    assert_eq!(
        unicode_bidi_of(css_text, "<span><i ask></i></span>"),
        UnicodeBidi::BidiOverride
    );
}

#[test]
fn inset_is_on_side_where_text_starts() {
    for list in ["ul", "ol", "menu"] {
        let markup = format!("<{list} dir=\"rtl\" ask></{list}>");
        assert_eq!(
            style_of("", &markup).padding,
            Sides {
                right: LIST_INSET,
                ..Sides::all(Length::ZERO)
            },
            "{list}"
        );
    }
    assert_eq!(
        style_of("", "<ul ask></ul>").padding,
        Sides {
            left: LIST_INSET,
            ..Sides::all(Length::ZERO)
        }
    );
    assert_eq!(
        style_of("dl { direction: rtl }", "<dl><dd ask></dd></dl>").margin,
        Sides {
            right: LIST_INSET,
            ..Sides::all(Length::ZERO)
        }
    );
}

#[test]
fn start_and_end_follow_own_direction() {
    let css_text = "p { margin-inline: 1px 2px; padding-inline-end: 3px;
        border-inline-start: 4px solid }";
    let style = style_of(css_text, "<p dir=\"rtl\" ask></p>");
    assert_eq!(style.margin.right, Length::Pixels(1.0));
    assert_eq!(style.margin.left, Length::Pixels(2.0));
    assert_eq!(style.padding.left, Length::Pixels(3.0));
    assert_eq!(
        style.border,
        Sides {
            right: Border {
                width: Size::Pixels(4.0),
                style: BorderStyle::Solid,
            },
            ..Sides::all(Border::NONE)
        }
    );
}

#[test]
fn stronger_or_later_name_for_same_side_wins() {
    let right_margin = |css_text: &str| {
        style_of(css_text, "<p class=\"note\" dir=\"rtl\" ask></p>")
            .margin
            .right
    };
    for (css_text, margin) in [
        ("p { margin-right: 1px; margin-inline-start: 2px }", 2.0),
        ("p { margin-inline-start: 2px; margin-right: 1px }", 1.0),
        (
            ".note { margin-inline-start: 2px } p { margin-right: 1px }",
            2.0,
        ),
        (
            ".note { margin-right: 1px } p { margin-inline-start: 2px }",
            1.0,
        ),
        (
            "p { margin-inline-start: 2px !important; margin: 1px }",
            2.0,
        ),
        (
            "p { margin-right: 1px; margin-left: 5px; margin-inline-end: 2px }",
            1.0,
        ),
        ("p { margin-inline-start: 2px; all: initial }", 0.0),
    ] {
        assert_eq!(right_margin(css_text), Length::Pixels(margin), "{css_text}");
    }
}

#[test]
fn inherited_start_is_parent_start() {
    let css_text = "div { margin-left: 1px; margin-right: 2px } \
        .start { margin-inline-start: inherit } .left { margin-left: inherit }";
    let margin_of = |class: &str| {
        let markup = format!("<div><p class=\"{class}\" dir=\"rtl\" ask></p></div>");
        style_of(css_text, &markup).margin
    };
    assert_eq!(margin_of("start").right, Length::Pixels(1.0));
    assert_eq!(margin_of("start").left, Length::ZERO);
    assert_eq!(margin_of("left").left, Length::Pixels(1.0));
}

#[test]
fn item_is_aligned_as_its_list() {
    let align_of = |css_text: &str, list: &str, item: &str| {
        let markup = format!("<ul {list}><li {item} ask></li></ul>");
        style_of(css_text, &markup).text_align
    };
    assert_eq!(align_of("", "", ""), TextAlign::Left);
    assert_eq!(align_of("", "", "dir=\"rtl\""), TextAlign::Left);
    assert_eq!(align_of("", "dir=\"rtl\"", ""), TextAlign::Right);
    assert_eq!(
        align_of("ul { text-align: end }", "dir=\"rtl\"", ""),
        TextAlign::Left
    );
    assert_eq!(
        align_of("ul { text-align: justify }", "dir=\"rtl\"", ""),
        TextAlign::Justify
    );
    assert_eq!(style_of("", "<li ask></li>").text_align, TextAlign::Start);
}

#[test]
fn all_leaves_direction_and_unicode_bidi_as_they_are() {
    let style = style_of("bdo { all: initial }", "<p><bdo dir=\"rtl\" ask></bdo></p>");
    assert_eq!(style.direction, Direction::RightToLeft);
    assert_eq!(style.unicode_bidi, UnicodeBidi::IsolateOverride);
}

#[test]
fn dir_pseudo_class_holds_for_direction_that_html_gives() {
    let is_italic = |css_text: &str, markup: &str| style_of(css_text, markup).is_italic;
    let css_text = "p:dir(rtl) { font-style: italic }";
    assert!(is_italic(css_text, "<div dir=\"rtl\"><p ask></p></div>"));
    assert!(!is_italic(css_text, "<div><p ask></p></div>"));
    assert!(!is_italic(
        "p:dir(rtl) { font-style: italic } p { direction: rtl }",
        "<p ask></p>"
    ));
    assert!(!is_italic(
        "p:dir(up) { font-style: italic }",
        "<p ask></p>"
    ));
}

#[test]
fn supports_rule_holds_for_direction() {
    for declaration in ["direction: rtl", "unicode-bidi: isolate"] {
        let css_text = format!("@supports ({declaration}) {{ p {{ font-style: italic }} }}");
        assert!(
            style_of(&css_text, "<p ask></p>").is_italic,
            "{declaration}"
        );
    }
}

#[test]
fn text_in_attribute_takes_direction_from_its_own_first_letter_under_auto_alone() {
    let hebrew = "\u{5e9}\u{5dc}\u{5d5}\u{5dd}";
    let direction_on = |markup: &str, text: &str, element_direction: Direction| {
        attribute_text_direction(
            &TestTree::parse(markup).asked_element(),
            text,
            element_direction,
        )
    };
    let auto = "<img dir=\"auto\" ask/>";
    let (left_to_right, right_to_left) = (Direction::LeftToRight, Direction::RightToLeft);
    assert_eq!(direction_on(auto, hebrew, left_to_right), right_to_left);
    assert_eq!(direction_on(auto, "Rope", right_to_left), left_to_right);
    for element_direction in [left_to_right, right_to_left] {
        assert_eq!(
            direction_on("<img ask/>", hebrew, element_direction),
            element_direction
        );
    }
}

#[test]
fn inline_start_and_end_in_float_and_clear_follow_direction_around_them() {
    let css_text = "
        .start { float: inline-start; clear: inline-start }
        .end { float: inline-end; clear: inline-end }
    ";
    let sides = |markup: &str| {
        let style = style_of(css_text, markup);
        (style.float, style.clear)
    };
    let left = (Float::Left, Clear::Left);
    let right = (Float::Right, Clear::Right);
    assert_eq!(sides("<p><img class=\"start\" ask/></p>"), left);
    assert_eq!(sides("<p><img class=\"end\" ask/></p>"), right);
    assert_eq!(
        sides("<p dir=\"rtl\"><img class=\"start\" ask/></p>"),
        right
    );
    assert_eq!(sides("<p dir=\"rtl\"><img class=\"end\" ask/></p>"), left);
    assert_eq!(sides("<p><img class=\"start\" dir=\"rtl\" ask/></p>"), left);
}
