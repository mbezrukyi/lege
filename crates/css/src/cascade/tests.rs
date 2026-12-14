use crate::test_tree::{TestElement, TestTree};
use crate::{Element, Imports, NoImports, Screen, Style, Styles, Stylesheet, TextAlign};

const WIDE_SCREEN: Screen = Screen {
    width_in_pixels: 600.0,
    text_size_in_pixels: 18.0,
};
const NARROW_SCREEN: Screen = Screen {
    width_in_pixels: 300.0,
    text_size_in_pixels: 18.0,
};

struct OneImport;

impl Imports for OneImport {
    fn stylesheet(&self, href_of_importer: &str, url: &str) -> Option<Stylesheet> {
        (href_of_importer == "css/main.css" && url == "titles.css").then(|| Stylesheet {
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
    let style_of_parent = element
        .parent()
        .map(|parent| style_through(styles, &parent))
        .unwrap_or_default();
    styles.style_of(element, &style_of_parent)
}

fn style_in(screen: Screen, css_text: &str, markup: &str) -> Style {
    let mut styles = Styles::for_screen(screen);
    styles.add_stylesheet(&sheet(css_text), &NoImports);
    style_through(&styles, &TestTree::parse(markup).asked_element())
}

fn style_of(css_text: &str, markup: &str) -> Style {
    style_in(WIDE_SCREEN, css_text, markup)
}

fn is_italic(css_text: &str, markup: &str) -> bool {
    style_of(css_text, markup).is_italic
}

fn is_bold(css_text: &str, markup: &str) -> bool {
    style_of(css_text, markup).is_bold()
}

#[test]
fn tags_of_html_are_italic_bold_and_centred_with_no_stylesheet() {
    assert!(is_italic("", "<p><em ask></em></p>"));
    assert!(is_bold("", "<p><strong ask></strong></p>"));
    assert!(is_bold("", "<h2 ask></h2>"));
    assert_eq!(
        style_of("", "<center><p ask></p></center>").text_align,
        TextAlign::Centre
    );
    assert_eq!(style_of("", "<p ask></p>"), Style::default());
}

#[test]
fn a_class_makes_an_element_italic() {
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
fn a_style_is_inherited_by_descendants() {
    assert!(is_bold(
        "p.loud { font-weight: 700 }",
        "<p class=\"loud\"><span ask></span></p>"
    ));
}

#[test]
fn the_stylesheet_of_the_book_overrides_the_tag() {
    assert!(!is_italic(
        "em { font-style: normal }",
        "<p><em ask></em></p>"
    ));
}

#[test]
fn the_more_specific_selector_wins_whatever_the_order() {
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
fn the_later_of_two_equal_selectors_wins() {
    let css_text = ".note { font-style: italic } .note { font-style: normal }";
    assert!(!is_italic(css_text, "<span class=\"note\" ask></span>"));
}

#[test]
fn an_id_is_stronger_than_any_number_of_classes() {
    let css_text = "#first { font-style: italic } p.a.b.c { font-style: normal }";
    assert!(is_italic(
        css_text,
        "<p id=\"first\" class=\"a b c\" ask></p>"
    ));
}

#[test]
fn important_wins_over_a_stronger_selector_and_over_the_style_attribute() {
    let css_text = "p { font-style: italic !important } #first { font-style: normal }";
    assert!(is_italic(css_text, "<p id=\"first\" ask></p>"));
    assert!(is_italic(
        css_text,
        "<p style=\"font-style:normal\" ask></p>"
    ));
}

#[test]
fn the_style_attribute_wins_over_every_selector() {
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
fn a_child_selector_asks_for_the_parent_itself() {
    let css_text = "div > span { font-style: italic }";
    assert!(is_italic(css_text, "<div><span ask></span></div>"));
    assert!(!is_italic(css_text, "<div><p><span ask></span></p></div>"));
}

#[test]
fn sibling_selectors_look_at_the_elements_before() {
    let next = "h2 + p { font-style: italic }";
    assert!(is_italic(next, "<div><h2></h2><p ask></p></div>"));
    assert!(!is_italic(next, "<div><h2></h2><p></p><p ask></p></div>"));
    let later = "h2 ~ p { font-style: italic }";
    assert!(is_italic(later, "<div><h2></h2><p></p><p ask></p></div>"));
    assert!(!is_italic(later, "<div><p ask></p><h2></h2></div>"));
}

#[test]
fn a_selector_backs_up_to_an_ancestor_further_out() {
    let css_text = "section > div p { font-style: italic }";
    assert!(is_italic(
        css_text,
        "<section><div><div><p ask></p></div></div></section>"
    ));
}

#[test]
fn attribute_selectors_compare_the_value() {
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
fn pseudo_classes_of_the_tree_hold_by_the_place_of_the_element() {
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
fn a_pseudo_class_of_the_mouse_and_a_pseudo_element_never_hold() {
    let markup = "<p><a href=\"#note\" ask></a></p>";
    for selector in ["a:hover", "a::before", "a:first-letter", "a:lang(en)"] {
        assert!(!is_italic(
            &format!("{selector} {{ font-style: italic }}"),
            markup
        ));
    }
}

#[test]
fn a_selector_that_cannot_be_read_drops_its_whole_rule() {
    let css_text = "p, a:unheard-of { font-style: italic } p { font-weight: bold }";
    let style = style_of(css_text, "<p ask></p>");
    assert!(!style.is_italic);
    assert!(style.is_bold());
}

#[test]
fn italic_comes_from_oblique_and_from_the_font_shorthand() {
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
fn bold_starts_at_the_weight_600_and_follows_bolder_and_lighter() {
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
fn text_is_aligned_by_the_property_and_by_the_align_attribute() {
    let text_align = |css_text, markup| style_of(css_text, markup).text_align;
    assert_eq!(
        text_align("p { text-align: right }", "<p ask></p>"),
        TextAlign::End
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
        TextAlign::Start
    );
    assert_eq!(
        text_align("", "<p align=\"center\" ask></p>"),
        TextAlign::Centre
    );
    assert_eq!(
        text_align("", "<div align=\"right\"><p ask></p></div>"),
        TextAlign::End
    );
    assert_eq!(
        text_align("", "<span align=\"center\" ask></span>"),
        TextAlign::Start
    );
    assert_eq!(
        text_align("p { text-align: left }", "<p align=\"center\" ask></p>"),
        TextAlign::Start
    );
}

#[test]
fn an_element_with_display_none_hides_everything_inside_it() {
    let css_text = ".gone { display: none } span { display: inline }";
    assert!(!style_of(css_text, "<div class=\"gone\"><span ask></span></div>").is_displayed);
    assert!(style_of(css_text, "<div><span ask></span></div>").is_displayed);
    assert!(!style_of("", "<p hidden ask></p>").is_displayed);
    assert!(!style_of("", "<body><script ask></script></body>").is_displayed);
    assert!(style_of("[hidden] { display: block }", "<p hidden ask></p>").is_displayed);
}

#[test]
fn a_hidden_element_can_hold_a_visible_one() {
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
fn a_new_page_comes_from_the_old_and_the_new_property_and_is_not_inherited() {
    let starts = |css_text, markup| style_of(css_text, markup).starts_new_page;
    let ends = |css_text, markup| style_of(css_text, markup).ends_its_page;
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
fn a_height_counts_only_above_zero_and_is_not_inherited() {
    let has_height = |css_text, markup| style_of(css_text, markup).has_height;
    let empty_line = "<div class=\"empty-line\" ask></div>";
    assert!(has_height(
        ".empty-line { height: 1em; margin: 0 }",
        empty_line
    ));
    assert!(has_height(".empty-line { height: .5px }", empty_line));
    assert!(has_height(
        ".empty-line { height: 1em; height: tall }",
        empty_line
    ));
    assert!(has_height("", "<div style=\"height: 12pt\" ask></div>"));
    assert!(!has_height("", empty_line));
    assert!(!has_height(".empty-line { height: 0 }", empty_line));
    assert!(!has_height(".empty-line { height: 0px }", empty_line));
    assert!(!has_height(".empty-line { height: auto }", empty_line));
    assert!(!has_height(".empty-line { height: 50% }", empty_line));
    assert!(!has_height(".empty-line { height: 12 }", empty_line));
    assert!(!has_height(".empty-line { min-height: 1em }", empty_line));
    assert!(!has_height(
        "section { height: 2em }",
        "<section><div ask></div></section>"
    ));
}

#[test]
fn all_inherit_takes_every_property_from_the_parent() {
    let css_text = "section { page-break-before: always; font-style: italic } h2 { all: inherit }";
    let style = style_of(css_text, "<section><h2 ask></h2></section>");
    assert!(style.starts_new_page);
    assert!(style.is_italic);
    assert!(!style.is_bold());
    let style = style_of("h2 { all: initial }", "<i><h2 ask></h2></i>");
    assert!(!style.is_italic);
    assert!(!style.is_bold());
}

#[test]
fn a_media_rule_holds_for_the_screen_and_not_for_print() {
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
fn the_rules_after_a_media_rule_that_does_not_hold_are_read() {
    let css_text =
        "@media print { p { font-weight: bold } } @page { margin: 0 } p { font-style: italic }";
    let style = style_of(css_text, "<p ask></p>");
    assert!(style.is_italic);
    assert!(!style.is_bold());
}

#[test]
fn a_width_of_a_media_rule_is_compared_with_the_screen() {
    let hides_in = |screen, media: &str| {
        !style_in(
            screen,
            &format!("@media {media} {{ p {{ display: none }} }}"),
            "<p ask></p>",
        )
        .is_displayed
    };
    assert!(hides_in(NARROW_SCREEN, "(max-width: 400px)"));
    assert!(!hides_in(WIDE_SCREEN, "(max-width: 400px)"));
    assert!(hides_in(WIDE_SCREEN, "screen and (min-width: 480px)"));
    assert!(!hides_in(NARROW_SCREEN, "screen and (min-width: 480px)"));
    assert!(hides_in(WIDE_SCREEN, "(min-width: 30em)"));
    assert!(!hides_in(NARROW_SCREEN, "(min-width: 30em)"));
    assert!(hides_in(
        WIDE_SCREEN,
        "(min-width: 400px) and (max-width: 768px)"
    ));
    assert!(!hides_in(WIDE_SCREEN, "(min-height: 10px)"));
}

#[test]
fn a_width_in_em_of_a_media_rule_holds_the_same_at_two_text_sizes() {
    let screen_of_33_characters = |text_size_in_pixels: f32| Screen {
        width_in_pixels: text_size_in_pixels * 33.0,
        text_size_in_pixels,
    };
    let hides_at = |text_size_in_pixels: f32, media: &str| {
        !style_in(
            screen_of_33_characters(text_size_in_pixels),
            &format!("@media {media} {{ p {{ display: none }} }}"),
            "<p ask></p>",
        )
        .is_displayed
    };
    for text_size_in_pixels in [10.0, 20.0, 40.0] {
        assert!(hides_at(text_size_in_pixels, "(max-width: 40em)"));
        assert!(hides_at(text_size_in_pixels, "(min-width: 30rem)"));
        assert!(!hides_at(text_size_in_pixels, "(min-width: 40em)"));
        assert!(!hides_at(text_size_in_pixels, "(max-width: 30em)"));
    }
}

#[test]
fn a_supports_rule_holds_only_for_a_property_of_the_short_list() {
    let holds = |condition: &str| {
        is_italic(
            &format!("@supports {condition} {{ p {{ font-style: italic }} }}"),
            "<p ask></p>",
        )
    };
    assert!(holds("(display: none)"));
    assert!(holds("(break-before: page)"));
    assert!(!holds("(font-size: 0)"));
    assert!(!holds("(display: flex) and (hyphens: auto)"));
    assert!(holds("(display: flex) or (hyphens: auto)"));
    assert!(holds("not (font-size: 0)"));
    assert!(holds(
        "((font-size: 0) or (text-align: center)) and (visibility: hidden)"
    ));
    assert!(!holds("selector(p > a)"));
}

#[test]
fn an_import_brings_the_rules_of_another_stylesheet() {
    let style_with = |css_text: &str| {
        let mut styles = Styles::for_screen(WIDE_SCREEN);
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
fn a_stylesheet_for_another_medium_gives_no_rule() {
    let mut styles = Styles::for_screen(WIDE_SCREEN);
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
