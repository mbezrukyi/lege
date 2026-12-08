use crate::{Element, Style, Styles, TextAlign};

#[derive(Clone, Copy)]
struct TestElement<'a> {
    path_from_root: &'a [(&'a str, &'a str)],
}

impl<'a> Element for TestElement<'a> {
    fn name(&self) -> &str {
        self.path_from_root.last().unwrap().0
    }

    fn id(&self) -> Option<&str> {
        None
    }

    fn has_class(&self, class: &str) -> bool {
        self.path_from_root
            .last()
            .unwrap()
            .1
            .split_ascii_whitespace()
            .any(|own| own == class)
    }

    fn parent(&self) -> Option<Self> {
        let (_, ancestors) = self.path_from_root.split_last()?;
        (!ancestors.is_empty()).then_some(TestElement {
            path_from_root: ancestors,
        })
    }
}

fn style_of(css_text: &str, path_from_root: &[(&str, &str)]) -> Style {
    let mut styles = Styles::default();
    styles.add_stylesheet(css_text);
    styles.style_of(&TestElement { path_from_root })
}

const PLAIN: Style = Style {
    is_italic: false,
    is_bold: false,
    text_align: TextAlign::Start,
};
const ITALIC: Style = Style {
    is_italic: true,
    ..PLAIN
};
const BOLD: Style = Style {
    is_bold: true,
    ..PLAIN
};
const CENTRED: Style = Style {
    text_align: TextAlign::Centre,
    ..PLAIN
};

#[test]
fn tags_of_html_are_italic_and_bold_with_no_stylesheet() {
    assert_eq!(style_of("", &[("p", ""), ("em", "")]), ITALIC);
    assert_eq!(style_of("", &[("p", ""), ("strong", "")]), BOLD);
    assert_eq!(style_of("", &[("p", "")]), PLAIN);
}

#[test]
fn a_class_makes_an_element_italic() {
    let css_text = "/* titles */ .book-title { font-style: italic; color: red }";
    assert_eq!(
        style_of(css_text, &[("p", ""), ("span", "book-title")]),
        ITALIC
    );
    assert_eq!(style_of(css_text, &[("p", ""), ("span", "other")]), PLAIN);
}

#[test]
fn a_style_is_inherited_by_descendants() {
    let css_text = "p.loud { font-weight: 700 }";
    assert_eq!(style_of(css_text, &[("p", "loud"), ("span", "")]), BOLD);
}

#[test]
fn the_stylesheet_of_the_book_overrides_the_tag() {
    assert_eq!(
        style_of("em { font-style: normal }", &[("p", ""), ("em", "")]),
        PLAIN
    );
}

#[test]
fn the_more_specific_selector_wins_whatever_the_order() {
    let css_text = "div span.note { font-style: italic } .note { font-style: normal }";
    assert_eq!(style_of(css_text, &[("div", ""), ("span", "note")]), ITALIC);
    assert_eq!(style_of(css_text, &[("p", ""), ("span", "note")]), PLAIN);
}

#[test]
fn an_at_rule_is_skipped_and_the_rules_after_it_hold() {
    let css_text = "@media print { .note { font-weight: bold } } @import 'a.css'; .note { font-style: italic }";
    assert_eq!(style_of(css_text, &[("span", "note")]), ITALIC);
}

#[test]
fn a_centred_element_centres_its_descendants() {
    let css_text = ".verse { text-align: center } .left { text-align: left }";
    assert_eq!(style_of(css_text, &[("div", "verse"), ("p", "")]), CENTRED);
    assert_eq!(
        style_of(css_text, &[("div", "verse"), ("p", "left")]),
        PLAIN
    );
    assert_eq!(style_of("", &[("center", ""), ("p", "")]), CENTRED);
}

#[test]
fn right_and_end_align_to_the_end() {
    assert_eq!(
        style_of("p { text-align: right }", &[("p", "")]).text_align,
        TextAlign::End
    );
    assert_eq!(
        style_of("p { text-align: end }", &[("p", "")]).text_align,
        TextAlign::End
    );
}
