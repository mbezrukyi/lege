use super::{
    Border, BorderSpacing, BorderStyle, Clear, ContentItem, CounterChange, DefaultStyle, Display,
    Float, Length, LineHeight, ListStylePosition, PageBreak, PseudoElement, QuotePair, Referrer,
    Sides, Size, Style, Styles, TextAlign, Url, VerticalAlign, WhiteSpace,
};
use crate::counter_style::CounterStyle;
use crate::fonts::GenericFamily;
use crate::properties::{Dimension, attribute_dimension};
use crate::stylesheet::{Imports, NoImports};
use crate::test_tree::{TestElement, TestTree};
use crate::{Element, Stylesheet};

mod code;
mod direction;
mod painted_pictures;

struct OneImport;

impl Imports for OneImport {
    fn stylesheet(&self, importer_href: &str, url: &str) -> Option<Stylesheet> {
        (importer_href == "css/main.css" && url == "titles.css").then(|| Stylesheet {
            href: "css/titles.css".to_string(),
            css_text: ".title { font-style: italic }".to_string(),
            media: String::new(),
        })
    }
}

fn sheet(css_text: &str) -> Stylesheet {
    Stylesheet {
        href: "css/main.css".to_string(),
        css_text: css_text.to_string(),
        media: String::new(),
    }
}

fn style_through(styles: &Styles, element: &TestElement<'_>) -> Style {
    let parent_style = element
        .parent()
        .map(|parent| style_through(styles, &parent))
        .unwrap_or_default();
    styles.style_of(element, &parent_style)
}

fn style_of(css_text: &str, markup: &str) -> Style {
    let mut styles = Styles::default();
    styles.add_stylesheet(&sheet(css_text), &NoImports);
    style_through(&styles, &TestTree::parse(markup).asked_element())
}

fn is_italic(css_text: &str, markup: &str) -> bool {
    style_of(css_text, markup).is_italic
}

trait Letters {
    fn is_bold(&self) -> bool;
    fn is_monospace(&self) -> bool;
}

impl Letters for Style {
    fn is_bold(&self) -> bool {
        self.weight >= 600
    }

    fn is_monospace(&self) -> bool {
        self.font_families.generic == Some(GenericFamily::Monospace)
    }
}

fn is_bold(css_text: &str, markup: &str) -> bool {
    style_of(css_text, markup).is_bold()
}

#[test]
fn html_tags_are_italic_and_bold_with_no_stylesheet() {
    assert!(is_italic("", "<p><em ask></em></p>"));
    assert!(is_bold("", "<p><strong ask></strong></p>"));
    assert!(is_bold("", "<h2 ask></h2>"));
    assert_eq!(style_of("", "<span ask></span>"), Style::default());
}

#[test]
fn tags_that_epub_does_not_allow_have_no_style() {
    assert_eq!(
        style_of("", "<center><p ask></p></center>").text_align,
        TextAlign::Start
    );
    assert_eq!(
        style_of("", "<body><center ask></center></body>").display,
        Display::Inline
    );
    for tag in ["basefont", "noframes", "noembed"] {
        let markup = format!("<body><{tag} ask></{tag}></body>");
        assert!(style_of("", &markup).is_displayed, "{tag}");
    }
}

#[test]
fn class_makes_element_italic() {
    let css_text = "/* titles */ .book-title { font-style: italic; color: red }";
    assert!(is_italic(
        css_text,
        "<p><span class=\"book-title\" ask></span></p>"
    ));
    assert!(!is_italic(
        css_text,
        "<p><span class=\"other\" ask></span></p>"
    ));
}

#[test]
fn style_is_inherited_by_descendants() {
    assert!(is_bold(
        "p.loud { font-weight: 700 }",
        "<p class=\"loud\"><span ask></span></p>"
    ));
}

#[test]
fn book_stylesheet_overrides_tag() {
    assert!(!is_italic(
        "em { font-style: normal }",
        "<p><em ask></em></p>"
    ));
}

#[test]
fn more_specific_selector_wins_in_any_order() {
    let css_text = "div span.note { font-style: italic } .note { font-style: normal }";
    assert!(is_italic(
        css_text,
        "<div><span class=\"note\" ask></span></div>"
    ));
    assert!(!is_italic(
        css_text,
        "<p><span class=\"note\" ask></span></p>"
    ));
}

#[test]
fn later_equal_selector_wins() {
    let css_text = ".note { font-style: italic } .note { font-style: normal }";
    assert!(!is_italic(css_text, "<span class=\"note\" ask></span>"));
}

#[test]
fn id_is_stronger_than_many_classes() {
    let css_text = "#first { font-style: italic } p.a.b.c { font-style: normal }";
    assert!(is_italic(
        css_text,
        "<p id=\"first\" class=\"a b c\" ask></p>"
    ));
}

#[test]
fn first_rule_after_byte_order_mark_is_read() {
    assert!(is_italic("\u{feff}p { font-style: italic }", "<p ask></p>"));
}

#[test]
fn important_wins_over_stronger_selector_and_style_attribute() {
    let css_text = "p { font-style: italic !important } #first { font-style: normal }";
    assert!(is_italic(css_text, "<p id=\"first\" ask></p>"));
    assert!(is_italic(
        css_text,
        "<p style=\"font-style:normal\" ask></p>"
    ));
}

#[test]
fn style_attribute_wins_over_every_selector() {
    let css_text = "#first { text-align: left }";
    assert_eq!(
        style_of(
            css_text,
            "<p id=\"first\" style=\"text-align:center\" ask></p>"
        )
        .text_align,
        TextAlign::Centre
    );
}

#[test]
fn child_selector_asks_for_parent_itself() {
    let css_text = "div > span { font-style: italic }";
    assert!(is_italic(css_text, "<div><span ask></span></div>"));
    assert!(!is_italic(css_text, "<div><p><span ask></span></p></div>"));
}

#[test]
fn sibling_selectors_look_at_elements_before() {
    let next = "h2 + p { font-style: italic }";
    assert!(is_italic(next, "<div><h2></h2><p ask></p></div>"));
    assert!(!is_italic(next, "<div><h2></h2><p></p><p ask></p></div>"));
    let later = "h2 ~ p { font-style: italic }";
    assert!(is_italic(later, "<div><h2></h2><p></p><p ask></p></div>"));
    assert!(!is_italic(later, "<div><p ask></p><h2></h2></div>"));
}

#[test]
fn selector_backs_up_to_ancestor_further_out() {
    let css_text = "section > div p { font-style: italic }";
    assert!(is_italic(
        css_text,
        "<section><div><div><p ask></p></div></div></section>"
    ));
}

#[test]
fn attribute_selectors_compare_value() {
    let markup = "<span title=\"en-GB\" type=\"noteref footnote\" ask></span>";
    for selector in [
        "[title]",
        "[title=en-GB]",
        "[title|=\"en\"]",
        "[title^=en]",
        "[title$='GB']",
        "[title*=n-G]",
        "[type~=footnote]",
        "[epub|type~=\"noteref\"]",
    ] {
        let css_text = format!("{selector} {{ font-style: italic }}");
        assert!(is_italic(&css_text, markup), "{selector}");
    }
    for selector in ["[lang]", "[title=en]", "[type~=note]", "[title|=GB]"] {
        let css_text = format!("{selector} {{ font-style: italic }}");
        assert!(!is_italic(&css_text, markup), "{selector}");
    }
}

#[test]
fn attribute_flag_says_whether_case_counts() {
    let markup = "<span title=\"en-GB\" ask></span>";
    for selector in [
        "[title=EN-gb i]",
        "[title^=\"EN\"I]",
        "[title=en-GB s]",
        "[title=en-GB]",
    ] {
        let css_text = format!("{selector} {{ font-style: italic }}");
        assert!(is_italic(&css_text, markup), "{selector}");
    }
    for selector in [
        "[title=EN-gb]",
        "[title=EN-gb s]",
        "[title=en-GB x]",
        "[title=en-GB i i]",
    ] {
        let css_text = format!("{selector} {{ font-style: italic }}");
        assert!(!is_italic(&css_text, markup), "{selector}");
    }
}

#[test]
fn tree_pseudo_classes_hold_by_element_position() {
    let first = "<div><p ask></p><h2></h2><p></p></div>";
    let last = "<div><p></p><h2></h2><p ask>text</p></div>";
    let holds = |selector: &str, markup: &str| {
        is_italic(&format!("{selector} {{ font-style: italic }}"), markup)
    };
    assert!(holds("p:first-child", first));
    assert!(!holds("p:first-child", last));
    assert!(holds("p:last-child", last));
    assert!(holds("p:first-of-type", first));
    assert!(holds("p:last-of-type", last));
    assert!(!holds("p:last-of-type", first));
    assert!(holds("p:nth-child(odd)", last));
    assert!(holds("p:nth-child(3)", last));
    assert!(holds("p:nth-child(2n+1)", last));
    assert!(!holds("p:nth-child(even)", last));
    assert!(holds("p:empty", first));
    assert!(!holds("p:empty", last));
    assert!(holds("p:not(.plain)", first));
    assert!(!holds("p:not(p)", first));
    assert!(holds(":root", "<html ask><body></body></html>"));
    assert!(!holds("p:root", first));
    assert!(holds("a:link", "<p><a href=\"#note\" ask></a></p>"));
    assert!(!holds("a:link", "<p><a ask></a></p>"));
}

#[test]
fn mouse_pseudo_class_and_pseudo_element_never_hold() {
    let markup = "<p><a href=\"#note\" ask></a></p>";
    for selector in [
        "a:hover",
        "a::before",
        "a:first-letter",
        "a:first-line",
        "a:lang(en)",
    ] {
        assert!(!is_italic(
            &format!("{selector} {{ font-style: italic }}"),
            markup
        ));
    }
}

#[test]
fn unreadable_selector_drops_its_whole_rule() {
    let css_text = "p, a:unheard-of { font-style: italic } p { font-weight: bold }";
    let style = style_of(css_text, "<p ask></p>");
    assert!(!style.is_italic);
    assert!(style.is_bold());
}

#[test]
fn italic_comes_from_oblique_and_font_shorthand() {
    assert!(is_italic("p { font-style: oblique 10deg }", "<p ask></p>"));
    assert!(is_italic("p { font: italic 1em serif }", "<p ask></p>"));
    assert!(is_bold(
        "p { font: italic 600 1em/1.2 serif }",
        "<p ask></p>"
    ));
    assert!(!is_bold("h1 { font: 2em serif }", "<h1 ask></h1>"));
    assert!(is_bold("h1 { font: 2em }", "<h1 ask></h1>"));
}

#[test]
fn bold_starts_at_weight_600_and_follows_bolder_and_lighter() {
    assert!(!is_bold("p { font-weight: 500 }", "<p ask></p>"));
    assert!(is_bold("p { font-weight: 600 }", "<p ask></p>"));
    assert!(is_bold(
        "span { font-weight: bolder }",
        "<p><span ask></span></p>"
    ));
    assert!(!is_bold(
        "span { font-weight: lighter }",
        "<b><span ask></span></b>"
    ));
    assert!(!is_bold("b { font-weight: normal }", "<b ask></b>"));
}

#[test]
fn text_is_aligned_by_property_and_by_align_attribute_on_table_parts() {
    let text_align = |css_text, markup| style_of(css_text, markup).text_align;
    assert_eq!(
        text_align("p { text-align: right }", "<p ask></p>"),
        TextAlign::Right
    );
    assert_eq!(
        text_align("p { text-align: end }", "<p ask></p>"),
        TextAlign::End
    );
    assert_eq!(
        text_align("p { text-align: CENTER }", "<p ask></p>"),
        TextAlign::Centre
    );
    assert_eq!(
        text_align(
            ".verse { text-align: center } .left { text-align: left }",
            "<div class=\"verse\"><p class=\"left\" ask></p></div>"
        ),
        TextAlign::Left
    );
    assert_eq!(
        text_align("", "<td align=\"center\" ask></td>"),
        TextAlign::Centre
    );
    assert_eq!(
        text_align("", "<tr align=\"right\"><td ask></td></tr>"),
        TextAlign::Right
    );
    assert_eq!(
        text_align("td { text-align: left }", "<td align=\"center\" ask></td>"),
        TextAlign::Left
    );
    assert_eq!(
        text_align("p { text-align: justify }", "<p ask></p>"),
        TextAlign::Justify
    );
    assert_eq!(text_align("", "<p ask></p>"), TextAlign::Start);
}

#[test]
fn align_attribute_outside_table_parts_and_align_middle_align_nothing() {
    for markup in [
        "<p align=\"center\" ask></p>",
        "<div align=\"right\"><p ask></p></div>",
        "<h2 align=\"center\" ask></h2>",
        "<span align=\"center\" ask></span>",
        "<td align=\"middle\" ask></td>",
    ] {
        assert_eq!(
            style_of("", markup).text_align,
            TextAlign::Start,
            "{markup}"
        );
    }
}

#[test]
fn webkit_value_is_skipped_so_earlier_declaration_holds() {
    let style = |css_text: String| style_of(&css_text, "<div><p ask></p></div>");
    for value in [
        "-webkit-center",
        "-webkit-left",
        "-webkit-right",
        "-webkit-match-parent",
    ] {
        let css_text =
            format!("div {{ text-align: right }} p {{ text-align: end; text-align: {value} }}");
        assert_eq!(style(css_text).text_align, TextAlign::End, "{value}");
    }
    for value in ["-webkit-box", "-webkit-inline-box", "-webkit-flex"] {
        let css_text = format!("p {{ display: none; display: {value} }}");
        assert!(!style(css_text).is_displayed, "{value}");
    }
}

#[test]
fn element_with_display_none_hides_everything_inside_it() {
    let css_text = ".gone { display: none } span { display: inline }";
    assert!(!style_of(css_text, "<div class=\"gone\"><span ask></span></div>").is_displayed);
    assert!(style_of(css_text, "<div><span ask></span></div>").is_displayed);
    assert!(!style_of("", "<p hidden ask></p>").is_displayed);
    assert!(!style_of("", "<body><script ask></script></body>").is_displayed);
    assert!(style_of("[hidden] { display: block }", "<p hidden ask></p>").is_displayed);
}

#[test]
fn hidden_element_can_hold_visible_one() {
    let css_text = ".veiled { visibility: hidden } .shown { visibility: visible }";
    assert!(!style_of(css_text, "<div class=\"veiled\"><span ask></span></div>").is_visible);
    assert!(
        style_of(
            css_text,
            "<div class=\"veiled\"><span class=\"shown\" ask></span></div>"
        )
        .is_visible
    );
    assert!(style_of(css_text, "<div class=\"veiled\" ask></div>").is_displayed);
}

#[test]
fn new_page_comes_from_old_and_new_property_and_is_not_inherited() {
    let starts = |css_text, markup| style_of(css_text, markup).break_before == PageBreak::Always;
    let ends = |css_text, markup| style_of(css_text, markup).break_after == PageBreak::Always;
    assert!(starts("h1 { page-break-before: always }", "<h1 ask></h1>"));
    assert!(starts("h1 { break-before: page }", "<h1 ask></h1>"));
    assert!(!starts("h1 { break-before: avoid }", "<h1 ask></h1>"));
    assert!(!starts(
        "div { page-break-before: always }",
        "<div><h1 ask></h1></div>"
    ));
    assert!(ends("div { page-break-after: always }", "<div ask></div>"));
    assert!(ends("div { break-after: right }", "<div ask></div>"));
    assert!(!ends(
        "div { page-break-before: always }",
        "<div ask></div>"
    ));
}

#[test]
fn book_avoids_page_break_with_old_and_new_property() {
    let breaks = |css_text| {
        let style = style_of(css_text, "<h1 ask></h1>");
        [style.break_before, style.break_after, style.break_inside]
    };
    let (auto, avoid) = (PageBreak::Auto, PageBreak::Avoid);
    for css_text in [
        "h1 { page-break-before: avoid; page-break-after: avoid; page-break-inside: avoid }",
        "h1 { break-before: avoid; break-after: avoid; break-inside: avoid }",
        "h1 { break-before: avoid-page; break-after: avoid-page; break-inside: avoid-page }",
    ] {
        assert_eq!(breaks(css_text), [avoid; 3]);
    }
    assert_eq!(
        breaks("h1 { break-before: avoid-column; break-inside: avoid-column }"),
        [auto; 3]
    );
    assert_eq!(
        breaks("h1 { break-inside: avoid; break-inside: page; page-break-inside: avoid-page }"),
        [auto, auto, avoid]
    );
    let inside = "div { break-inside: avoid }";
    assert_eq!(
        style_of(inside, "<div><p ask></p></div>").break_inside,
        auto
    );
}

#[test]
fn orphans_and_widows_are_positive_counts_two_at_first_and_inherited() {
    let counts = |css_text| {
        let style = style_of(css_text, "<div><p ask></p></div>");
        (style.orphans, style.widows)
    };
    assert_eq!(counts(""), (2, 2));
    assert_eq!(counts("div { orphans: 1; widows: 3 }"), (1, 3));
    assert_eq!(counts("p { orphans: 0; widows: -1 }"), (2, 2));
    assert_eq!(counts("p { orphans: 1.5; widows: auto }"), (2, 2));
    assert_eq!(
        counts("div { orphans: 4; widows: 4 } p { orphans: initial }"),
        (2, 4)
    );
    assert_eq!(
        counts("div { orphans: 3; widows: 4 } p { orphans: unset; widows: unset }"),
        (3, 4)
    );
}

#[test]
fn height_is_length_or_auto_and_is_not_inherited() {
    let height = |css_text, markup| style_of(css_text, markup).height;
    let empty_line = "<div class=\"empty-line\" ask></div>";
    assert_eq!(
        height(".empty-line { height: 1em; margin: 0 }", empty_line),
        Length::TextSizes(1.0)
    );
    assert_eq!(
        height(".empty-line { height: .5px }", empty_line),
        Length::Pixels(0.5)
    );
    assert_eq!(
        height(".empty-line { height: 1em; height: tall }", empty_line),
        Length::TextSizes(1.0)
    );
    assert_eq!(
        height("", "<div style=\"height: 12pt\" ask></div>"),
        Length::Pixels(16.0)
    );
    assert_eq!(height("", empty_line), Length::Auto);
    assert_eq!(
        height(".empty-line { height: 0 }", empty_line),
        Length::ZERO
    );
    assert_eq!(
        height(".empty-line { height: auto }", empty_line),
        Length::Auto
    );
    assert_eq!(
        height(".empty-line { height: 50% }", empty_line),
        Length::Percent(50.0)
    );
    assert_eq!(
        height(".empty-line { height: 12 }", empty_line),
        Length::Auto
    );
    assert_eq!(
        height(
            "section { height: 2em }",
            "<section><div ask></div></section>"
        ),
        Length::Auto
    );
}

#[test]
fn em_counts_from_own_font_size_and_rem_from_root() {
    let css_text =
        "html { font-size: 50% } h2 { font-size: 3em; margin-top: 2em; padding-left: 1rem }";
    let style = style_of(css_text, "<html><body><h2 ask></h2></body></html>");
    assert_eq!(style.font_size, Size::TextSizes(1.5));
    assert_eq!(style.margin.top, Length::TextSizes(3.0));
    assert_eq!(style.padding.left, Length::TextSizes(0.5));
}

#[test]
fn font_size_in_pixels_stays_in_pixels_for_everything_inside() {
    let style = style_of(
        "div { font-size: 12px } p { font-size: 1.5em; text-indent: 1em }",
        "<div><p ask></p></div>",
    );
    assert_eq!(style.font_size, Size::Pixels(18.0));
    assert_eq!(style.text_indent, Length::Pixels(18.0));
}

#[test]
fn titles_and_small_text_take_html_sizes_with_no_stylesheet() {
    let font_size = |markup| style_of("", markup).font_size;
    assert_eq!(font_size("<h1 ask></h1>"), Size::TextSizes(2.0));
    assert_eq!(font_size("<h3 ask></h3>"), Size::TextSizes(1.17));
    assert_eq!(font_size("<h6 ask></h6>"), Size::TextSizes(0.67));
    assert_eq!(
        font_size("<p><small ask></small></p>"),
        Size::TextSizes(1.0 / 1.2)
    );
    assert_eq!(font_size("<p ask></p>"), Size::TextSizes(1.0));
    assert_eq!(
        font_size("<p style=\"font-size: large\" ask></p>"),
        Size::TextSizes(1.2)
    );
}

#[test]
fn html_gives_paragraphs_titles_quotes_and_lists_their_space() {
    let margin = |markup| style_of("", markup).margin;
    let vertical = |top, bottom| Sides {
        top,
        bottom,
        ..Sides::all(Length::ZERO)
    };
    assert_eq!(
        margin("<p ask></p>"),
        vertical(Length::TextSizes(1.0), Length::TextSizes(1.0))
    );
    assert_eq!(margin("<h1 ask></h1>").top, Length::TextSizes(0.67 * 2.0));
    assert_eq!(
        margin("<blockquote ask></blockquote>"),
        Sides {
            top: Length::TextSizes(1.0),
            right: Length::Pixels(40.0),
            bottom: Length::TextSizes(1.0),
            left: Length::Pixels(40.0),
        }
    );
    assert_eq!(
        margin("<ul><li><ul ask></ul></li></ul>"),
        Sides::all(Length::ZERO)
    );
    assert_eq!(
        style_of("", "<ol ask></ol>").padding.left,
        Length::Pixels(40.0)
    );
    assert_eq!(margin("<table ask></table>"), Sides::all(Length::ZERO));
}

#[test]
fn margin_and_padding_shorthands_set_every_side() {
    let margin = |value: &str| style_of(&format!("p {{ margin: {value} }}"), "<p ask></p>").margin;
    let sides = |top, right, bottom, left| Sides {
        top: Length::Pixels(top),
        right: Length::Pixels(right),
        bottom: Length::Pixels(bottom),
        left: Length::Pixels(left),
    };
    assert_eq!(margin("1px"), sides(1.0, 1.0, 1.0, 1.0));
    assert_eq!(margin("1px 2px"), sides(1.0, 2.0, 1.0, 2.0));
    assert_eq!(margin("1px 2px 3px"), sides(1.0, 2.0, 3.0, 2.0));
    assert_eq!(margin("1px 2px 3px 4px"), sides(1.0, 2.0, 3.0, 4.0));
    assert_eq!(margin("-1px 0"), sides(-1.0, 0.0, -1.0, 0.0));
    assert_eq!(
        style_of("p { margin: 0 auto }", "<p ask></p>").margin.left,
        Length::Auto
    );
    assert_eq!(
        style_of("p { padding: 5% 1in }", "<p ask></p>").padding,
        Sides {
            top: Length::Percent(5.0),
            right: Length::Pixels(96.0),
            bottom: Length::Percent(5.0),
            left: Length::Pixels(96.0),
        }
    );
    assert_eq!(
        style_of("p { padding: -1px; padding-left: 2px }", "<p ask></p>").padding,
        Sides {
            left: Length::Pixels(2.0),
            ..Sides::all(Length::ZERO)
        }
    );
    assert_eq!(
        style_of(
            "p { margin-block: 3px; margin-inline-start: 4px }",
            "<p ask></p>"
        )
        .margin,
        sides(3.0, 0.0, 3.0, 4.0)
    );
}

fn border(width: f32, style: BorderStyle) -> Border {
    Border {
        width: Size::Pixels(width),
        style,
    }
}

#[test]
fn border_takes_its_width_only_where_its_style_draws_it() {
    let border_of = |css_text: &str| style_of(css_text, "<p ask></p>").border;
    assert_eq!(
        border_of("p { border: 2px solid red }"),
        Sides::all(border(2.0, BorderStyle::Solid))
    );
    assert_eq!(
        border_of("p { border-width: 2px }"),
        Sides::all(Border::NONE)
    );
    assert_eq!(
        border_of("p { border-bottom: dashed }").bottom,
        border(3.0, BorderStyle::Dashed)
    );
    assert_eq!(
        border_of("p { border: thin solid; border-top-style: none }"),
        Sides {
            top: Border::NONE,
            ..Sides::all(border(1.0, BorderStyle::Solid))
        }
    );
    assert_eq!(
        border_of("p { border: 1px hidden }"),
        Sides::all(border(0.0, BorderStyle::Hidden))
    );
    assert_eq!(
        style_of("", "<hr ask/>").border,
        Sides::all(border(1.0, BorderStyle::Inset))
    );
}

#[test]
fn border_keeps_each_css_style_at_its_side() {
    let border_of = |css_text: &str| style_of(css_text, "<p ask></p>").border;
    let widths = |styles: [BorderStyle; 4]| {
        let [top, right, bottom, left] = styles.map(|style| border(1.0, style));
        Sides {
            top,
            right,
            bottom,
            left,
        }
    };
    assert_eq!(
        border_of("p { border-width: 1px; border-style: dotted dashed solid double }"),
        widths([
            BorderStyle::Dotted,
            BorderStyle::Dashed,
            BorderStyle::Solid,
            BorderStyle::Double
        ])
    );
    assert_eq!(
        border_of("p { border-width: 1px; border-style: groove ridge inset outset }"),
        widths([
            BorderStyle::Groove,
            BorderStyle::Ridge,
            BorderStyle::Inset,
            BorderStyle::Outset
        ])
    );
}

#[test]
fn border_style_and_width_are_inherited_apart() {
    let border_of = |css_text: &str| style_of(css_text, "<div><p ask></p></div>").border.top;
    let parent_rule = "div { border: 4px dotted }";
    assert_eq!(
        border_of(&format!("{parent_rule} p {{ border: inherit }}")),
        border(4.0, BorderStyle::Dotted)
    );
    assert_eq!(
        border_of(&format!("{parent_rule} p {{ border-style: inherit }}")),
        border(3.0, BorderStyle::Dotted)
    );
    assert_eq!(
        border_of(&format!(
            "{parent_rule} p {{ border: solid; border-width: inherit }}"
        )),
        border(4.0, BorderStyle::Solid)
    );
}

#[test]
fn table_takes_its_space_and_its_border_model_from_html_unless_book_gives_them() {
    let table_style = |css_text: &str| style_of(css_text, "<table ask></table>");
    let spacing = |css_text: &str| table_style(css_text).border_spacing;
    let both = |size: Size| BorderSpacing {
        horizontal: size,
        vertical: size,
    };
    assert_eq!(spacing(""), both(Size::Pixels(2.0)));
    assert!(!table_style("").borders_collapse);
    assert_eq!(
        spacing("table { border-spacing: 0.5em }"),
        both(Size::TextSizes(0.5))
    );
    assert_eq!(
        spacing("table { border-spacing: 10px 0 }"),
        BorderSpacing {
            horizontal: Size::Pixels(10.0),
            vertical: Size::ZERO,
        }
    );
    for refused in ["-1px", "10%", "1px 2px 3px", "auto"] {
        assert_eq!(
            spacing(&format!("table {{ border-spacing: {refused} }}")),
            both(Size::Pixels(2.0)),
            "{refused}"
        );
    }
    assert!(table_style("table { border-collapse: collapse }").borders_collapse);
    assert!(!table_style("table { border-collapse: collapsed }").borders_collapse);
    let nested = "<div><table ask></table></div>";
    let parent_rule = "div { border-collapse: collapse; border-spacing: 9px }";
    assert_eq!(
        style_of(parent_rule, nested).border_spacing,
        both(Size::Pixels(2.0))
    );
    assert!(!style_of(parent_rule, nested).borders_collapse);
}

#[test]
fn cell_has_one_pixel_padding_unless_book_gives_another() {
    let padding = |css_text: &str, markup: &str| style_of(css_text, markup).padding;
    for cell in ["td", "th"] {
        let markup = format!("<table><tr><{cell} ask></{cell}></tr></table>");
        assert_eq!(
            padding("", &markup),
            Sides::all(Length::Pixels(1.0)),
            "{cell}"
        );
        assert_eq!(
            padding(&format!("{cell} {{ padding: 0 }}"), &markup),
            Sides::all(Length::ZERO),
            "{cell}"
        );
    }
}

#[test]
fn background_colour_shows_unless_it_is_transparent_and_is_not_inherited() {
    let has_background_colour =
        |css_text: &str| style_of(css_text, "<div><p ask></p></div>").has_background_colour;
    assert!(!has_background_colour(""));
    for value in ["#d1d3d4", "white", "rgba(0, 0, 0, 0.1)", "currentColor"] {
        assert!(
            has_background_colour(&format!("p {{ background-color: {value} }}")),
            "{value}"
        );
    }
    assert!(!has_background_colour(
        "p { background-color: red; background-color: transparent }"
    ));
    assert!(has_background_colour(
        "p { background-color: red; background-color: none }"
    ));
    assert!(!has_background_colour("div { background-color: red }"));
    assert!(has_background_colour(
        "div { background-color: red } p { background-color: inherit }"
    ));
}

#[test]
fn background_shorthand_sets_colour_or_takes_it_away() {
    let shows = |value: &str| {
        style_of(&format!("p {{ background: {value} }}"), "<p ask></p>").has_background_colour
    };
    for value in [
        "#bbbbbb",
        "#fff !important",
        "url(paper.png) no-repeat 0px 6px gainsboro",
        "url(paper.png), url(\"ink.png\") center / cover rgb(0, 0, 0)",
        "red linear-gradient(red, blue)",
    ] {
        assert!(shows(value), "{value}");
    }
    let taken_away = |value: &str| {
        !style_of(
            &format!("p {{ background-color: red; background: {value} }}"),
            "<p ask></p>",
        )
        .has_background_colour
    };
    for value in [
        "none",
        "0",
        "transparent",
        "initial",
        "url(../image/bullet_09.png) no-repeat 0px 6px",
        "url(paper.png) 0 0/50% auto",
    ] {
        assert!(taken_away(value), "{value}");
    }
    for unreadable in ["greyish", "red blue", "red, url(paper.png)", "none,", ""] {
        assert!(!taken_away(unreadable), "{unreadable}");
    }
}

fn table_part_borders(attributes: &str) -> [Sides<Border>; 5] {
    let of = |markup: &str| {
        style_of(
            "",
            &markup.replace("<table", &format!("<table {attributes}")),
        )
        .border
    };
    [
        of("<table ask></table>"),
        of("<table><colgroup ask></colgroup></table>"),
        of("<table><tbody ask></tbody></table>"),
        of("<table><tbody><tr ask></tr></tbody></table>"),
        of("<table><tbody><tr><td ask></td></tr></tbody></table>"),
    ]
}

fn vertical_and_horizontal(vertical: Border, horizontal: Border) -> Sides<Border> {
    Sides {
        top: vertical,
        right: horizontal,
        bottom: vertical,
        left: horizontal,
    }
}

#[test]
fn border_attribute_gives_outset_frame_and_inset_lines_to_cells() {
    let none = Sides::all(Border::NONE);
    let inset = Sides::all(border(1.0, BorderStyle::Inset));
    let framed = |width: f32| {
        [
            Sides::all(border(width, BorderStyle::Outset)),
            none,
            none,
            none,
            inset,
        ]
    };
    assert_eq!(table_part_borders("border=\"1\""), framed(1.0));
    assert_eq!(table_part_borders("border=\"5\""), framed(5.0));
    assert_eq!(table_part_borders("border=\"\""), framed(1.0));
    assert_eq!(table_part_borders("border=\"border\""), framed(1.0));
    assert_eq!(table_part_borders("border=\" +2px\""), framed(2.0));
    assert_eq!(table_part_borders("border=\"0\""), [none; 5]);
    assert_eq!(table_part_borders(""), [none; 5]);
}

#[test]
fn rules_attribute_collapses_borders_and_draws_lines_between_parts_it_names() {
    let hidden = Sides::all(border(0.0, BorderStyle::Hidden));
    let none = Sides::all(Border::NONE);
    let solid = border(1.0, BorderStyle::Solid);
    let above_and_below = vertical_and_horizontal(solid, Border::NONE);
    let at_sides = vertical_and_horizontal(Border::NONE, solid);
    for (rules, expected) in [
        ("none", [hidden, none, none, none, none]),
        ("groups", [hidden, at_sides, above_and_below, none, none]),
        ("rows", [hidden, none, none, above_and_below, none]),
        ("cols", [hidden, none, none, none, at_sides]),
        ("ALL", [hidden, none, none, none, Sides::all(solid)]),
    ] {
        let attributes = format!("rules=\"{rules}\"");
        assert_eq!(table_part_borders(&attributes), expected, "{rules}");
        let table = format!("<table {attributes} ask></table>");
        assert!(style_of("", &table).borders_collapse, "{rules}");
    }
    let unknown = "<table rules=\"some\" ask></table>";
    assert_eq!(style_of("", unknown), style_of("", "<table ask></table>"));
}

#[test]
fn frame_attribute_draws_table_sides_that_it_names() {
    let outset = border(1.0, BorderStyle::Outset);
    let hidden = border(0.0, BorderStyle::Hidden);
    let frame = |name: &str| table_part_borders(&format!("border=\"1\" frame=\"{name}\""))[0];
    let at = |[top, right, bottom, left]: [bool; 4]| {
        let side = |is_drawn: bool| if is_drawn { outset } else { hidden };
        Sides {
            top: side(top),
            right: side(right),
            bottom: side(bottom),
            left: side(left),
        }
    };
    for (name, sides) in [
        ("void", [false, false, false, false]),
        ("above", [true, false, false, false]),
        ("below", [false, false, true, false]),
        ("hsides", [true, false, true, false]),
        ("lhs", [false, false, false, true]),
        ("rhs", [false, true, false, false]),
        ("vsides", [false, true, false, true]),
        ("box", [true, true, true, true]),
        ("Border", [true, true, true, true]),
    ] {
        assert_eq!(frame(name), at(sides), "{name}");
    }
    assert_eq!(
        style_of("", "<table rules=\"all\" frame=\"box\" ask></table>").border,
        Sides::all(border(3.0, BorderStyle::Outset))
    );
}

#[test]
fn cell_padding_and_cell_spacing_attributes_give_space_in_pixels() {
    let table = "<table cellpadding=\"5\" cellspacing=\"0\"";
    let in_table = |markup: &str| style_of("", &format!("{table}{markup}"));
    assert_eq!(
        in_table(" ask></table>").border_spacing,
        BorderSpacing::ZERO
    );
    let five = Sides::all(Length::Pixels(5.0));
    assert_eq!(in_table("><tr><td ask></td></tr></table>").padding, five);
    assert_eq!(
        in_table("><thead><tr><th ask></th></tr></thead></table>").padding,
        five
    );
    assert_eq!(
        in_table("><tr><td><table><tr><td ask></td></tr></table></td></tr></table>").padding,
        Sides::all(Length::Pixels(1.0))
    );
    let unreadable =
        "<table cellpadding=\"-3\" cellspacing=\"wide\"><tr><td ask></td></tr></table>";
    assert_eq!(
        style_of("", unreadable).padding,
        Sides::all(Length::Pixels(1.0))
    );
}

#[test]
fn table_attributes_count_below_every_book_rule() {
    let cell = "<table border=\"1\" cellpadding=\"5\"><tr><td ask></td></tr></table>";
    let style = style_of("* { border-style: none; padding: 2px }", cell);
    assert_eq!(style.border, Sides::all(Border::NONE));
    assert_eq!(style.padding, Sides::all(Length::Pixels(2.0)));
    let table = "<table border=\"0\" cellspacing=\"4\" ask></table>";
    let style = style_of("table { border: 1px solid; border-spacing: 0 }", table);
    assert_eq!(style.border, Sides::all(border(1.0, BorderStyle::Solid)));
    assert_eq!(style.border_spacing, BorderSpacing::ZERO);
}

#[test]
fn line_height_keeps_factor_and_turns_length_into_size() {
    let line_height = |css_text, markup| style_of(css_text, markup).line_height;
    assert_eq!(line_height("", "<p ask></p>"), LineHeight::Normal);
    assert_eq!(
        line_height("p { line-height: 1.4 }", "<p ask></p>"),
        LineHeight::Factor(1.4)
    );
    assert_eq!(
        line_height("p { line-height: 150%; font-size: 2em }", "<p ask></p>"),
        LineHeight::Size(Size::TextSizes(3.0))
    );
    assert_eq!(
        line_height("div { line-height: 20px }", "<div><p ask></p></div>"),
        LineHeight::Size(Size::Pixels(20.0))
    );
    let style = style_of("p { font: 12px/1.5 serif }", "<p ask></p>");
    assert_eq!(style.font_size, Size::Pixels(12.0));
    assert_eq!(style.line_height, LineHeight::Factor(1.5));
}

#[test]
fn code_is_monospace_and_keeps_its_white_space() {
    let pre = style_of("", "<pre ask></pre>");
    assert!(pre.is_monospace());
    assert_eq!(pre.white_space, WhiteSpace::Kept);
    assert!(style_of("", "<p><code ask></code></p>").is_monospace());
    assert!(
        style_of(
            "p { font-family: Consolas, \"Courier New\", monospace }",
            "<p ask></p>"
        )
        .is_monospace()
    );
    assert!(!style_of("pre { font-family: Georgia, serif }", "<pre ask></pre>").is_monospace());
    let own_font = "pre, code, span { font-family: Consolas }";
    for code in [
        "<pre ask></pre>",
        "<p><code ask></code></p>",
        "<pre><span ask></span></pre>",
    ] {
        assert!(style_of(own_font, code).is_monospace(), "{code}");
    }
    assert!(!style_of(own_font, "<p><span ask></span></p>").is_monospace());
    assert_eq!(
        style_of("p { white-space: pre-line }", "<p ask></p>").white_space,
        WhiteSpace::LineBreaksKept
    );
}

#[test]
fn text_is_paragraph_outside_titles_cells_and_code() {
    let is_paragraph = |css_text, markup| style_of(css_text, markup).is_paragraph();
    for markup in [
        "<p ask></p>",
        "<ul><li ask></li></ul>",
        "<blockquote><p ask></p></blockquote>",
        "<p><code>x</code><span ask></span></p>",
    ] {
        assert!(is_paragraph("", markup), "{markup}");
    }
    for markup in [
        "<h1 ask></h1>",
        "<h6><span ask></span></h6>",
        "<hgroup><p ask></p></hgroup>",
        "<table><caption ask></caption></table>",
        "<table><tr><th ask></th></tr></table>",
        "<table><tr><td><p ask></p></td></tr></table>",
        "<pre ask></pre>",
        "<pre><div ask></div></pre>",
    ] {
        assert!(!is_paragraph("", markup), "{markup}");
    }
    assert!(!is_paragraph(
        "p { font-family: Consolas, monospace }",
        "<p ask></p>"
    ));
}

#[test]
fn display_says_which_elements_are_blocks() {
    let display = |css_text, markup| style_of(css_text, markup).display;
    assert_eq!(display("", "<p ask></p>"), Display::Block);
    assert_eq!(display("", "<p><span ask></span></p>"), Display::Inline);
    assert_eq!(display("", "<ul><li ask></li></ul>"), Display::ListItem);
    assert_eq!(
        display("div { display: list-item }", "<div ask></div>"),
        Display::ListItem
    );
    assert_eq!(
        display("img { display: block }", "<img ask/>"),
        Display::Block
    );
    assert_eq!(
        display("p { display: inline-block }", "<p ask></p>"),
        Display::InlineBlock
    );
    assert_eq!(
        display("div { display: contents }", "<div ask></div>"),
        Display::Contents
    );
}

#[test]
fn float_and_clear_take_side_and_are_not_inherited() {
    let float = |css_text, markup| style_of(css_text, markup).float;
    let clear = |css_text, markup| style_of(css_text, markup).clear;
    assert_eq!(float("", "<img ask/>"), Float::None);
    assert_eq!(float("img { float: left }", "<img ask/>"), Float::Left);
    assert_eq!(float("img { FLOAT: Right }", "<img ask/>"), Float::Right);
    assert_eq!(
        float("img { float: left; float: centre }", "<img ask/>"),
        Float::Left
    );
    assert_eq!(
        float("img { float: none }", "<img style=\"float: left\" ask/>"),
        Float::Left
    );
    assert_eq!(
        float("p { float: left }", "<p><b ask></b></p>"),
        Float::None
    );
    assert_eq!(
        float(
            "p { float: left } b { float: inherit }",
            "<p><b ask></b></p>"
        ),
        Float::Left
    );
    assert_eq!(clear("", "<p ask></p>"), Clear::None);
    assert_eq!(clear("p { clear: left }", "<p ask></p>"), Clear::Left);
    assert_eq!(clear("p { clear: right }", "<p ask></p>"), Clear::Right);
    assert_eq!(clear("p { clear: both }", "<p ask></p>"), Clear::Both);
    assert_eq!(
        clear("p { clear: both }", "<p><b ask></b></p>"),
        Clear::None
    );
}

#[test]
fn align_attribute_does_not_float_picture() {
    assert_eq!(style_of("", "<img align=\"left\" ask/>").float, Float::None);
}

#[test]
fn display_says_which_rows_are_table_head_and_foot() {
    let display = |css_text, markup| style_of(css_text, markup).display;
    let thead = "<table><thead ask></thead></table>";
    let tbody = "<table><tbody ask></tbody></table>";
    let tfoot = "<table><tfoot ask></tfoot></table>";
    assert_eq!(display("", thead), Display::TableHeaderGroup);
    assert_eq!(display("", tbody), Display::Block);
    assert_eq!(display("", tfoot), Display::TableFooterGroup);
    assert_eq!(
        display("tbody { display: table-header-group }", tbody),
        Display::TableHeaderGroup
    );
    assert_eq!(
        display("tbody { display: table-footer-group }", tbody),
        Display::TableFooterGroup
    );
    assert_eq!(
        display("thead { display: table-row-group }", thead),
        Display::Block
    );
}

fn list_style_type(css_text: &str, markup: &str) -> Option<CounterStyle> {
    style_of(css_text, markup).list_style_type
}

#[test]
fn lists_count_and_bullet_as_html_says_with_no_stylesheet() {
    assert_eq!(
        list_style_type("", "<ol><li ask></li></ol>"),
        Some(CounterStyle::Decimal)
    );
    assert_eq!(
        list_style_type("", "<ul><li ask></li></ul>"),
        Some(CounterStyle::Disc)
    );
    assert_eq!(
        list_style_type("", "<li ask></li>"),
        Some(CounterStyle::Disc)
    );
    assert_eq!(
        list_style_type("", "<ol><li><ul><li ask></li></ul></li></ol>"),
        Some(CounterStyle::Circle)
    );
    assert_eq!(
        list_style_type(
            "",
            "<ul><li><ul><li><menu><li ask></li></menu></li></ul></li></ul>"
        ),
        Some(CounterStyle::Square)
    );
    assert_eq!(
        list_style_type("", "<ul><li><ol><li ask></li></ol></li></ul>"),
        Some(CounterStyle::Decimal)
    );
}

#[test]
fn type_attribute_picks_marker_and_stylesheet_goes_before_it() {
    assert_eq!(
        list_style_type("", "<ol type=\"a\"><li ask></li></ol>"),
        Some(CounterStyle::LowerLatin)
    );
    assert_eq!(
        list_style_type("", "<ol type=\"A\"><li ask></li></ol>"),
        Some(CounterStyle::UpperLatin)
    );
    assert_eq!(
        list_style_type("", "<ol><li type=\"I\" ask></li></ol>"),
        Some(CounterStyle::UpperRoman)
    );
    assert_eq!(
        list_style_type("", "<ul type=\"SQUARE\"><li ask></li></ul>"),
        Some(CounterStyle::Square)
    );
    assert_eq!(
        list_style_type("", "<ul type=\"none\"><li ask></li></ul>"),
        None
    );
    assert_eq!(
        list_style_type("", "<ul type=\"I\"><li ask></li></ul>"),
        Some(CounterStyle::Disc)
    );
    assert_eq!(
        list_style_type(
            "ol { list-style-type: decimal }",
            "<ol type=\"i\"><li ask></li></ol>"
        ),
        Some(CounterStyle::Decimal)
    );
}

#[test]
fn list_style_type_reads_every_counter_style_name_and_none() {
    assert_eq!(
        list_style_type("li { list-style-type: none }", "<ul><li ask></li></ul>"),
        None
    );
    assert_eq!(
        list_style_type(
            "li { list-style-type: lower-roman }",
            "<ul><li ask></li></ul>"
        ),
        Some(CounterStyle::LowerRoman)
    );
    assert_eq!(
        list_style_type(
            "li { list-style-type: Lower-Greek }",
            "<ul><li ask></li></ul>"
        ),
        Some(CounterStyle::LowerGreek)
    );
    assert_eq!(
        list_style_type("li { list-style-type: hiragana }", "<ul><li ask></li></ul>"),
        Some(CounterStyle::Decimal)
    );
    assert_eq!(
        list_style_type("li { list-style-type: 3 }", "<ul><li ask></li></ul>"),
        Some(CounterStyle::Disc)
    );
}

#[test]
fn list_style_sets_type_position_and_picture_in_any_order() {
    let style = style_of(
        "li { list-style: url(\"../Pictures/Leaf.png\") inside square }",
        "<ul><li ask></li></ul>",
    );
    assert_eq!(style.list_style_type, Some(CounterStyle::Square));
    assert_eq!(style.list_style_position, ListStylePosition::Inside);
    assert_eq!(
        style.list_style_image,
        Some(Url {
            referrer: Referrer::Stylesheet("css/main.css".to_string()),
            href: "../Pictures/Leaf.png".to_string(),
        })
    );
    let style = style_of(
        "ul { list-style: square inside url(leaf.png) } li { list-style: lower-roman }",
        "<ul><li ask></li></ul>",
    );
    assert_eq!(style.list_style_type, Some(CounterStyle::LowerRoman));
    assert_eq!(style.list_style_position, ListStylePosition::Outside);
    assert_eq!(style.list_style_image, None);
}

#[test]
fn none_in_list_style_goes_to_type_or_picture_that_it_does_not_name() {
    let style_with = |value: &str| {
        style_of(
            &format!("ol {{ list-style-position: inside }} li {{ list-style: {value} }}"),
            "<ol><li ask></li></ol>",
        )
    };
    let style = style_with("none");
    assert_eq!(
        (style.list_style_type, style.list_style_image),
        (None, None)
    );
    let style = style_with("none url(leaf.png)");
    assert_eq!(style.list_style_type, None);
    assert_eq!(
        style.list_style_image.map(|url| url.href),
        Some("leaf.png".to_string())
    );
    let style = style_with("circle none");
    assert_eq!(
        (style.list_style_type, style.list_style_image),
        (Some(CounterStyle::Circle), None)
    );
    for faulty in [
        "square square",
        "none none square",
        "inside outside",
        "circle 3px",
    ] {
        let style = style_with(faulty);
        assert_eq!(
            style.list_style_type,
            Some(CounterStyle::Decimal),
            "{faulty}"
        );
        assert_eq!(
            style.list_style_position,
            ListStylePosition::Inside,
            "{faulty}"
        );
    }
}

#[test]
fn picture_in_style_attribute_counts_from_document() {
    let style = style_of(
        "",
        "<ul><li style=\"list-style-image: URL( 'Leaf.png' )\" ask></li></ul>",
    );
    assert_eq!(
        style.list_style_image,
        Some(Url {
            referrer: Referrer::Document,
            href: "Leaf.png".to_string(),
        })
    );
}

#[test]
fn items_in_navigation_document_have_no_marker_unless_book_gives_one() {
    let in_navigation_document = |css_text: &str| {
        let mut styles = Styles::with(DefaultStyle::NavigationDocument);
        styles.add_stylesheet(&sheet(css_text), &NoImports);
        let tree = TestTree::parse("<nav><ol><li ask></li></ol></nav>");
        style_through(&styles, &tree.asked_element()).list_style_type
    };
    assert_eq!(in_navigation_document(""), None);
    assert_eq!(
        in_navigation_document("nav li { list-style-type: upper-alpha }"),
        Some(CounterStyle::UpperLatin)
    );
    assert_eq!(
        list_style_type("", "<nav><ol><li ask></li></ol></nav>"),
        Some(CounterStyle::Decimal)
    );
}

#[test]
fn all_inherit_takes_every_property_from_parent() {
    let css_text = "section { page-break-before: always; font-style: italic } h2 { all: inherit }";
    let style = style_of(css_text, "<section><h2 ask></h2></section>");
    assert_eq!(style.break_before, PageBreak::Always);
    assert!(style.is_italic);
    assert!(!style.is_bold());
    let style = style_of("h2 { all: initial }", "<i><h2 ask></h2></i>");
    assert!(!style.is_italic);
    assert!(!style.is_bold());
}

#[test]
fn media_rule_holds_for_screen_and_not_for_print() {
    let holds = |media: &str| {
        is_italic(
            &format!("@media {media} {{ p {{ font-style: italic }} }}"),
            "<p ask></p>",
        )
    };
    assert!(holds("screen"));
    assert!(holds("all"));
    assert!(holds("only screen"));
    assert!(holds("print, screen"));
    assert!(holds("not print"));
    assert!(!holds("print"));
    assert!(!holds("handheld"));
    assert!(!holds("amzn-kf8"));
    assert!(!holds("not screen"));
    assert!(!holds("(orientation: portrait)"));
    assert!(!holds("screen and (prefers-color-scheme: dark)"));
}

#[test]
fn rules_after_media_rule_that_does_not_hold_are_read() {
    let css_text =
        "@media print { p { font-weight: bold } } @page { margin: 0 } p { font-style: italic }";
    let style = style_of(css_text, "<p ask></p>");
    assert!(style.is_italic);
    assert!(!style.is_bold());
}

#[test]
fn media_rule_width_is_compared_with_594_pixel_screen() {
    let hides = |media: &str| {
        !style_of(
            &format!("@media {media} {{ p {{ display: none }} }}"),
            "<p ask></p>",
        )
        .is_displayed
    };
    assert!(hides("(max-width: 600px)"));
    assert!(!hides("(max-width: 500px)"));
    assert!(hides("screen and (min-width: 480px)"));
    assert!(!hides("screen and (min-width: 600px)"));
    assert!(hides("(width: 594px)"));
    assert!(!hides("(width: 600px)"));
    assert!(hides("(min-width: 400px) and (max-width: 768px)"));
    assert!(!hides("(min-height: 10px)"));
}

#[test]
fn em_in_media_rule_width_counts_18_pixels() {
    let hides = |media: &str| {
        !style_of(
            &format!("@media {media} {{ p {{ display: none }} }}"),
            "<p ask></p>",
        )
        .is_displayed
    };
    assert!(hides("(min-width: 33em)"));
    assert!(hides("(max-width: 33rem)"));
    assert!(!hides("(min-width: 34em)"));
    assert!(!hides("(max-width: 32rem)"));
}

#[test]
fn supports_rule_holds_only_for_property_on_short_list() {
    let holds = |condition: &str| {
        is_italic(
            &format!("@supports {condition} {{ p {{ font-style: italic }} }}"),
            "<p ask></p>",
        )
    };
    assert!(holds("(display: none)"));
    assert!(holds("(break-before: page)"));
    assert!(holds("(border-collapse: collapse) and (border-spacing: 0)"));
    assert!(holds("(background: none) and (background-color: red)"));
    assert!(!holds("(color: red)"));
    assert!(!holds("(display: flex) and (hyphens: auto)"));
    assert!(holds("(display: flex) or (hyphens: auto)"));
    assert!(holds("not (color: red)"));
    assert!(holds(
        "((color: red) or (text-align: center)) and (visibility: hidden)"
    ));
    assert!(!holds("selector(p > a)"));
}

#[test]
fn import_brings_rules_from_another_stylesheet() {
    let style_with = |css_text: &str| {
        let mut styles = Styles::default();
        styles.add_stylesheet(&sheet(css_text), &OneImport);
        style_through(
            &styles,
            &TestTree::parse("<p class=\"title\" ask></p>").asked_element(),
        )
    };
    assert!(style_with("@import 'titles.css';").is_italic);
    assert!(style_with("@import url(titles.css) screen;").is_italic);
    assert!(style_with("@import url(\"titles.css\");").is_italic);
    assert!(!style_with("@import url(titles.css) print;").is_italic);
    assert!(!style_with("@import 'missing.css'; .title { font-weight: bold }").is_italic);
    assert!(style_with("@import 'missing.css'; .title { font-weight: bold }").is_bold());
}

#[test]
fn stylesheet_for_another_medium_gives_no_rule() {
    let mut styles = Styles::default();
    styles.add_stylesheet(
        &Stylesheet {
            media: "print".to_string(),
            ..sheet("p { font-style: italic }")
        },
        &NoImports,
    );
    assert!(!style_through(&styles, &TestTree::parse("<p ask></p>").asked_element()).is_italic);
}

#[test]
fn extra_closing_brace_loses_only_next_rule() {
    let style = |css_text| style_of(css_text, "<p ask></p>");
    let after_rule = style("b{color:red}} p{font-weight:bold} p{font-style:italic}");
    assert!(!after_rule.is_bold());
    assert!(after_rule.is_italic);
    let at_start = style("} p{font-weight:bold} p{font-style:italic}");
    assert!(!at_start.is_bold());
    assert!(at_start.is_italic);
    let before_two_rules = style("b{color:red} } i{color:red} p{font-weight:bold}");
    assert!(before_two_rules.is_bold());
    assert!(!before_two_rules.is_italic);
    let after_media_rule = style("@media screen{b{color:red}}} i{color:red} p{font-weight:bold}");
    assert!(after_media_rule.is_bold());
    assert!(!after_media_rule.is_italic);
}

#[test]
fn quote_never_closed_ends_with_its_line_and_loses_its_declaration() {
    let style = |css_text| style_of(css_text, "<p ask></p>");
    let in_declaration = style("p{font-family:\"Times;\nfont-weight:bold} p{font-style:italic}");
    assert!(!in_declaration.is_bold());
    assert!(in_declaration.is_italic);
    let before_next_declaration =
        style("pre{font-family:monospace} p{font-family:\"Times\n; font-weight:bold}");
    assert!(!before_next_declaration.is_monospace());
    assert!(before_next_declaration.is_bold());
    assert!(
        style("p{font-family:monospace; font-family:\"Times\r\n; font-weight:bold}").is_monospace()
    );
    let in_selector = style("[title=\"x\n]{font-weight:bold} p{font-style:italic}");
    assert!(!in_selector.is_bold());
    assert!(in_selector.is_italic);
}

#[test]
fn escaped_line_end_goes_on_with_its_string() {
    for line_end in ["\n", "\r\n", "\r", "\u{c}"] {
        let css_text = format!("p{{font-family:\"Times\\{line_end}New\"; font-weight:bold}}");
        assert!(is_bold(&css_text, "<p ask></p>"), "{line_end:?}");
    }
}

#[test]
fn escapes_comments_and_upper_case_are_read() {
    assert!(is_italic(
        ".caf\\e9 { font-style: italic }",
        "<p class=\"caf\u{e9}\" ask></p>"
    ));
    assert!(is_italic(
        "P.note { FONT-STYLE: ITALIC }",
        "<p class=\"note\" ask></p>"
    ));
    assert!(is_italic(
        "p { font-style: /* slanted */ italic; }",
        "<p ask></p>"
    ));
    assert!(is_italic(
        "p { content: \"}\"; font-style: italic }",
        "<p ask></p>"
    ));
    assert!(is_italic(
        "<!-- p { font-style: italic } -->",
        "<p ask></p>"
    ));
}

#[test]
fn width_and_height_have_limits_that_are_not_inherited() {
    let picture = "<p><img class=\"chart\" ask/></p>";
    let style = style_of(
        ".chart { width: 2em; min-width: 10%; max-width: 300px; min-height: auto; max-height: 4rem }",
        picture,
    );
    assert_eq!(style.width, Length::TextSizes(2.0));
    assert_eq!(style.min_width, Length::Percent(10.0));
    assert_eq!(style.max_width, Some(Length::Pixels(300.0)));
    assert_eq!(style.min_height, Length::ZERO);
    assert_eq!(style.max_height, Some(Length::TextSizes(4.0)));
    let unlimited = style_of(".chart { max-width: 50%; max-width: none }", picture);
    assert_eq!(unlimited.max_width, None);
    let logical = style_of(
        ".chart { inline-size: 40px; max-block-size: 20px }",
        picture,
    );
    assert_eq!(logical.width, Length::Pixels(40.0));
    assert_eq!(logical.max_height, Some(Length::Pixels(20.0)));
    let inside = style_of("p { width: 50%; max-width: 10px }", "<p><img ask/></p>");
    assert_eq!((inside.width, inside.max_width), (Length::Auto, None));
    let refused = style_of(".chart { width: -2px; max-width: auto }", picture);
    assert_eq!((refused.width, refused.max_width), (Length::Auto, None));
}

#[test]
fn picture_em_counts_from_letters_around_it() {
    let style = style_of("img { height: 2em }", "<h1><img ask/></h1>");
    assert_eq!(style.height, Length::TextSizes(4.0));
}

#[test]
fn vertical_align_takes_every_keyword_length_and_percent_and_is_not_inherited() {
    let vertical_align =
        |css_text: &str| style_of(css_text, "<p><img class=\"sign\" ask/></p>").vertical_align;
    let keywords = [
        ("baseline", VerticalAlign::Baseline),
        ("sub", VerticalAlign::Sub),
        ("super", VerticalAlign::Super),
        ("text-top", VerticalAlign::TextTop),
        ("text-bottom", VerticalAlign::TextBottom),
        ("middle", VerticalAlign::Middle),
        ("top", VerticalAlign::Top),
        ("bottom", VerticalAlign::Bottom),
    ];
    for (keyword, expected) in keywords {
        let css_text = format!(".sign {{ vertical-align: {keyword} }}");
        assert_eq!(vertical_align(&css_text), expected, "{keyword}");
    }
    assert_eq!(
        vertical_align(".sign { vertical-align: -0.5em }"),
        VerticalAlign::Raised(Length::TextSizes(-0.5))
    );
    assert_eq!(
        vertical_align(".sign { vertical-align: 25% }"),
        VerticalAlign::Raised(Length::Percent(25.0))
    );
    assert_eq!(
        vertical_align(".sign { vertical-align: middle; vertical-align: centre }"),
        VerticalAlign::Middle
    );
    assert_eq!(
        vertical_align("p { vertical-align: top }"),
        VerticalAlign::Baseline
    );
}

#[test]
fn table_cell_stands_in_middle_until_book_says_otherwise_for_it_or_what_holds_it() {
    let vertical_align = |css_text: &str, markup: &str| style_of(css_text, markup).vertical_align;
    let cell_in_row = "<table><tr><td ask></td></tr></table>";
    let cell_in_table_body = "<table><tbody><tr><td ask></td></tr></tbody></table>";
    for markup in [
        cell_in_row,
        cell_in_table_body,
        "<table><tr><th ask></th></tr></table>",
        "<table><thead><tr><th ask></th></tr></thead></table>",
        "<table><tfoot><tr><td ask></td></tr></tfoot></table>",
    ] {
        assert_eq!(
            vertical_align("", markup),
            VerticalAlign::Middle,
            "{markup}"
        );
    }
    for css_text in [
        "td { vertical-align: top }",
        "tr { vertical-align: top }",
        "table { vertical-align: bottom } tr { vertical-align: top }",
    ] {
        assert_eq!(vertical_align(css_text, cell_in_row), VerticalAlign::Top);
    }
    assert_eq!(
        vertical_align("tbody { vertical-align: bottom }", cell_in_table_body),
        VerticalAlign::Bottom
    );
    assert_eq!(
        vertical_align("table { vertical-align: top }", cell_in_row),
        VerticalAlign::Middle
    );
    assert_eq!(
        vertical_align("", "<table><tr><td><p ask></p></td></tr></table>"),
        VerticalAlign::Baseline
    );
}

#[test]
fn valign_attribute_on_table_parts_counts_below_every_book_rule() {
    let vertical_align = |css_text: &str, markup: &str| style_of(css_text, markup).vertical_align;
    for (value, expected) in [
        ("top", VerticalAlign::Top),
        ("middle", VerticalAlign::Middle),
        ("BOTTOM", VerticalAlign::Bottom),
        ("baseline", VerticalAlign::Baseline),
        ("center", VerticalAlign::Middle),
    ] {
        for markup in [
            format!("<table><tr><td valign=\"{value}\" ask></td></tr></table>"),
            format!("<table><tr><th valign=\"{value}\" ask></th></tr></table>"),
            format!("<table><tr valign=\"{value}\"><td ask></td></tr></table>"),
            format!("<table><tbody valign=\"{value}\"><tr><td ask></td></tr></tbody></table>"),
        ] {
            assert_eq!(vertical_align("", &markup), expected, "{markup}");
        }
    }
    let cell_at_top = "<table><tr><td valign=\"top\" ask></td></tr></table>";
    assert_eq!(
        vertical_align("td { vertical-align: bottom }", cell_at_top),
        VerticalAlign::Bottom
    );
    assert_eq!(
        vertical_align("tr { vertical-align: bottom }", cell_at_top),
        VerticalAlign::Top
    );
    assert_eq!(
        vertical_align("", "<p><img valign=\"top\" ask/></p>"),
        VerticalAlign::Baseline
    );
}

#[test]
fn html_img_width_and_height_count_below_every_book_rule() {
    let size = |css_text: &str, markup: &str| {
        let style = style_of(css_text, markup);
        (style.width, style.height)
    };
    assert_eq!(
        size("", "<img width=\"50\" height=\"25%\" ask/>"),
        (Length::Pixels(50.0), Length::Percent(25.0))
    );
    assert_eq!(
        size(
            "img { width: 2em }",
            "<img width=\"50\" height=\"70\" ask/>"
        ),
        (Length::TextSizes(2.0), Length::Pixels(70.0))
    );
    assert_eq!(
        size("", "<img width=\"wide\" ask/>"),
        (Length::Auto, Length::Auto)
    );
    assert_eq!(
        size("", "<div width=\"50\" ask></div>"),
        (Length::Auto, Length::Auto)
    );
}

#[test]
fn dimension_in_html_attribute_is_number_with_optional_percent() {
    assert_eq!(attribute_dimension("50"), Some(Dimension::Pixels(50.0)));
    assert_eq!(attribute_dimension(" 7.5px"), Some(Dimension::Pixels(7.5)));
    assert_eq!(attribute_dimension("12.%"), Some(Dimension::Percent(12.0)));
    assert_eq!(attribute_dimension("12.px"), Some(Dimension::Pixels(12.0)));
    assert_eq!(attribute_dimension("33.3%"), Some(Dimension::Percent(33.3)));
    assert_eq!(attribute_dimension("-4"), None);
    assert_eq!(attribute_dimension(""), None);
}

fn pseudo_element_style(
    css_text: &str,
    markup: &str,
    pseudo_element: PseudoElement,
) -> Option<Style> {
    let mut styles = Styles::default();
    styles.add_stylesheet(&sheet(css_text), &NoImports);
    let tree = TestTree::parse(markup);
    let element = tree.asked_element();
    let element_style = style_through(&styles, &element);
    styles.pseudo_element_style_of(&element, pseudo_element, &element_style)
}

fn content_before(css_text: &str, markup: &str) -> Option<Vec<ContentItem>> {
    pseudo_element_style(css_text, markup, PseudoElement::Before).and_then(|style| style.content)
}

fn text(words: &str) -> ContentItem {
    ContentItem::Text(words.to_string())
}

fn change(name: &str, value: i64) -> CounterChange {
    CounterChange {
        name: name.to_string(),
        value,
    }
}

fn pair(open: &str, close: &str) -> QuotePair {
    QuotePair {
        open: open.to_string(),
        close: close.to_string(),
    }
}

#[test]
fn before_and_after_take_their_own_rules() {
    let css_text = "p::before { content: \"(\" } p:after { content: ')' }";
    let markup = "<p ask></p>";
    assert_eq!(content_before(css_text, markup), Some(vec![text("(")]));
    assert_eq!(
        pseudo_element_style(css_text, markup, PseudoElement::After)
            .and_then(|style| style.content),
        Some(vec![text(")")])
    );
    assert_eq!(style_of(css_text, markup).content, None);
    assert_eq!(content_before(css_text, "<div ask></div>"), None);
}

#[test]
fn pseudo_element_with_no_content_is_not_generated() {
    let markup = "<p ask></p>";
    assert_eq!(
        content_before("p::before { font-style: italic }", markup),
        None
    );
    assert_eq!(
        content_before("p::before { content: normal }", markup),
        None
    );
    assert_eq!(content_before("p::before { content: none }", markup), None);
    assert_eq!(
        content_before("p::before { content: 'a'; display: none }", markup),
        None
    );
    assert_eq!(
        content_before("p::before { content: '' }", markup),
        Some(vec![text("")])
    );
}

#[test]
fn pseudo_element_inherits_from_its_element() {
    let markup = "<p ask></p>";
    let style = |css_text: &str| pseudo_element_style(css_text, markup, PseudoElement::Before);
    assert!(
        style("p { font-style: italic } p::before { content: 'a' }")
            .is_some_and(|style| style.is_italic)
    );
    assert!(
        style("p::before { content: 'a'; font-weight: bold }").is_some_and(|style| style.is_bold())
    );
    assert!(!style_of("p::before { content: 'a'; font-weight: bold }", markup).is_bold());
}

#[test]
fn first_letter_takes_its_font_space_and_side_with_no_content() {
    let markup = "<p ask></p>";
    let style = |css_text: &str| pseudo_element_style(css_text, markup, PseudoElement::FirstLetter);
    for selector in ["p::first-letter", "p:first-letter"] {
        let css_text = format!(
            "p {{ font-size: 2em }} {selector} {{ float: left; font: bold 3em/0.8 serif; \
             margin: -2px 4px 0 0; padding-inline-start: 1px }}"
        );
        let letter = style(&css_text).unwrap();
        assert_eq!(letter.float, Float::Left);
        assert_eq!(letter.font_size, Size::TextSizes(6.0));
        assert_eq!(letter.line_height, LineHeight::Factor(0.8));
        assert!(letter.is_bold());
        assert_eq!(letter.margin.top, Length::Pixels(-2.0));
        assert_eq!(letter.margin.right, Length::Pixels(4.0));
        assert_eq!(letter.padding.left, Length::Pixels(1.0));
    }
    assert_eq!(style("p::first-line { font-size: 2em }"), None);
}

#[test]
fn first_letter_leaves_out_properties_that_css_does_not_give_it() {
    let css_text = "p::first-letter { visibility: hidden; display: none; width: 50px; \
        height: 60px; clear: left; text-indent: 1em; page-break-before: always }";
    let letter = pseudo_element_style(css_text, "<p ask></p>", PseudoElement::FirstLetter).unwrap();
    assert_eq!(letter, Style::default());
}

#[test]
fn pseudo_element_counts_as_name_in_specificity() {
    let markup = "<p class=\"note\" ask></p>";
    assert_eq!(
        content_before(
            "p::before { content: 'b' } ::before { content: 'a' }",
            markup
        ),
        Some(vec![text("b")])
    );
    assert_eq!(
        content_before(
            ".note::before { content: 'b' } p::before { content: 'a' }",
            markup
        ),
        Some(vec![text("b")])
    );
}

#[test]
fn pseudo_element_before_selector_end_drops_its_rule() {
    let markup = "<p ask></p>";
    for selector in [
        "p::before span",
        "p::before.note",
        ":not(::before)",
        "p::before::after",
    ] {
        let css_text = format!("p, {selector} {{ font-style: italic }}");
        assert!(!is_italic(&css_text, markup), "{selector}");
    }
}

#[test]
fn content_reads_strings_counters_attributes_and_quotes() {
    let css_text = "p::before { content: \"\\2013\\0020\" counter(item) counter(item, lower-alpha) \
        counters(item, '.') counters(item, \"-\", none) attr(title) open-quote close-quote \
        no-open-quote no-close-quote url(sign.png) }";
    assert_eq!(
        content_before(css_text, "<p ask></p>"),
        Some(vec![
            text("\u{2013} "),
            ContentItem::Counter {
                name: "item".to_string(),
                style: Some(CounterStyle::Decimal),
            },
            ContentItem::Counter {
                name: "item".to_string(),
                style: Some(CounterStyle::LowerLatin),
            },
            ContentItem::Counters {
                name: "item".to_string(),
                separator: ".".to_string(),
                style: Some(CounterStyle::Decimal),
            },
            ContentItem::Counters {
                name: "item".to_string(),
                separator: "-".to_string(),
                style: None,
            },
            ContentItem::Attribute("title".to_string()),
            ContentItem::OpenQuote,
            ContentItem::CloseQuote,
            ContentItem::NoOpenQuote,
            ContentItem::NoCloseQuote,
        ])
    );
}

#[test]
fn unreadable_content_leaves_value_before_it() {
    for value in [
        "counter()",
        "'b' none",
        "2",
        "counters(item)",
        "counter(item, 'x')",
    ] {
        let css_text = format!("p::before {{ content: 'a'; content: {value} }}");
        assert_eq!(
            content_before(&css_text, "<p ask></p>"),
            Some(vec![text("a")]),
            "{value}"
        );
    }
}

#[test]
fn counter_reset_and_increment_name_counters_with_their_values() {
    let markup = "<ol ask><li></li></ol>";
    let style = style_of(
        "ol { counter-reset: section chapter 3; counter-increment: Part -2 page }",
        markup,
    );
    assert_eq!(
        style.counter_reset,
        [change("section", 0), change("chapter", 3)]
    );
    assert_eq!(
        style.counter_increment,
        [change("Part", -2), change("page", 1)]
    );
    assert!(
        style_of("ol { counter-reset: list }", "<ol><li ask></li></ol>")
            .counter_reset
            .is_empty()
    );
    assert!(
        style_of("ol { counter-reset: list; counter-reset: none }", markup)
            .counter_reset
            .is_empty()
    );
    for value in ["3", "list 1 2", "none list", "inherit list"] {
        let css_text = format!("ol {{ counter-reset: list; counter-reset: {value} }}");
        assert_eq!(
            style_of(&css_text, markup).counter_reset,
            [change("list", 0)],
            "{value}"
        );
    }
}

#[test]
fn quotes_come_in_pairs_and_are_inherited() {
    let quotes = |css_text: &str, markup: &str| style_of(css_text, markup).quote_pairs().to_vec();
    let marks = "p { quotes: '\u{ab}' '\u{bb}' \"\u{2039}\" \"\u{203a}\" }";
    assert_eq!(
        quotes(marks, "<p><span ask></span></p>"),
        [pair("\u{ab}", "\u{bb}"), pair("\u{2039}", "\u{203a}")]
    );
    assert_eq!(quotes("p { quotes: none }", "<p ask></p>"), []);
    let initial = [pair("\u{201c}", "\u{201d}"), pair("\u{2018}", "\u{2019}")];
    assert_eq!(quotes("", "<p ask></p>"), initial);
    assert_eq!(quotes("p { quotes: '\u{ab}' }", "<p ask></p>"), initial);
    assert_eq!(
        quotes(
            "p { quotes: none } span { quotes: initial }",
            "<p><span ask></span></p>"
        ),
        initial
    );
}

#[test]
fn q_opens_and_closes_quote_unless_book_says_otherwise() {
    let markup = "<p><q ask></q></p>";
    assert_eq!(
        content_before("", markup),
        Some(vec![ContentItem::OpenQuote])
    );
    assert_eq!(
        pseudo_element_style("", markup, PseudoElement::After).and_then(|style| style.content),
        Some(vec![ContentItem::CloseQuote])
    );
    assert_eq!(
        content_before("q::before, q::after { content: \"\" }", markup),
        Some(vec![text("")])
    );
}

#[test]
fn supports_rule_holds_for_generated_content() {
    for condition in [
        "(content: 'a')",
        "(counter-reset: list)",
        "(counter-increment: list)",
        "(quotes: none)",
    ] {
        assert!(
            is_italic(
                &format!("@supports {condition} {{ p {{ font-style: italic }} }}"),
                "<p ask></p>",
            ),
            "{condition}"
        );
    }
}
