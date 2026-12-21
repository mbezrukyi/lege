use super::Tree;

fn text_of(markup: &str) -> String {
    let tree = Tree::parse(markup).unwrap();
    tree.text_inside(tree.root())
}

fn mistake_in(markup: &str) -> String {
    match Tree::parse(markup) {
        Ok(_) => panic!("{markup:?} was read with no mistake"),
        Err(mistake) => mistake.to_string(),
    }
}

#[test]
fn named_html_entity_becomes_its_character() {
    assert_eq!(
        text_of("<p>caf&eacute;&nbsp;&amp;&#233;&mdash;</p>"),
        "caf\u{e9}\u{a0}&\u{e9}\u{2014}"
    );
}

#[test]
fn unknown_name_stays_as_written_in_text_and_attribute() {
    let tree = Tree::parse("<p title=\"a &nosuch; b&amp;&eacute;\">&nosuch;</p>").unwrap();
    let paragraph = tree.node(tree.root()).children[0];
    assert_eq!(
        tree.attribute(paragraph, "title"),
        Some("a &nosuch; b&\u{e9}")
    );
    assert_eq!(tree.text_inside(paragraph), "&nosuch;");
}

#[test]
fn self_closed_element_takes_nothing_that_follows() {
    let tree = Tree::parse("<p><a id=\"x\"/>text</p>").unwrap();
    let paragraph = tree.node(tree.root()).children[0];
    let anchor = tree.node(paragraph).children[0];
    assert_eq!(tree.name(anchor), Some("a"));
    assert_eq!(tree.attribute(anchor, "id"), Some("x"));
    assert!(tree.node(anchor).children.is_empty());
    assert_eq!(tree.node(paragraph).children.len(), 2);
}

#[test]
fn names_keep_their_capitals_and_lose_their_prefix() {
    let tree = Tree::parse("<P CLASS=\"x\" xml:lang=\"en\">one</P>").unwrap();
    let paragraph = tree.node(tree.root()).children[0];
    assert_eq!(tree.name(paragraph), Some("P"));
    assert_eq!(tree.attribute(paragraph, "CLASS"), Some("x"));
    assert_eq!(tree.attribute(paragraph, "class"), None);
    assert_eq!(tree.attribute(paragraph, "lang"), Some("en"));
}

#[test]
fn tag_that_is_never_closed_is_mistake() {
    assert_eq!(
        mistake_in("<body><div><p>one</p></body>"),
        "line 1: ill-formed document: expected `</div>`, but `</body>` was found"
    );
}

#[test]
fn tag_closed_under_another_name_is_mistake() {
    assert_eq!(
        mistake_in("<h2>Title</h3><p>one</p>"),
        "line 1: ill-formed document: expected `</h2>`, but `</h3>` was found"
    );
}

#[test]
fn tag_closed_and_never_opened_is_mistake() {
    mistake_in("<p>one</i> two</p>");
    assert_eq!(
        mistake_in("<p>one</p></i>"),
        "line 1: ill-formed document: close tag `</i>` does not match any open tag"
    );
}

#[test]
fn tags_crossed_with_each_other_are_mistake() {
    mistake_in("<div><p><i>one</p>two</div>");
}

#[test]
fn bare_ampersand_is_mistake_in_words_and_in_address() {
    mistake_in("<p>salt & pepper</p>");
    mistake_in("<p><a href=\"chart.xhtml?sea=north&port=hull\">chart</a></p>");
}

#[test]
fn bare_angle_bracket_among_words_is_mistake() {
    mistake_in("<p>one < two</p>");
}

#[test]
fn attribute_with_no_quotes_no_value_or_given_twice_is_mistake() {
    mistake_in("<td width=50>one</td>");
    mistake_in("<td nowrap>one</td>");
    mistake_in("<p class=\"a\" class=\"b\">one</p>");
}

#[test]
fn quote_mark_or_comment_that_is_never_closed_is_mistake() {
    mistake_in("<p class=\"a>one</p><p>two</p>");
    mistake_in("<p>one</p><!-- note <p>two</p>");
}

#[test]
fn file_cut_short_is_mistake() {
    assert_eq!(
        mistake_in("<body>\n<p>The ferry le"),
        "line 2: ill-formed document: start tag not closed: `</p>` not found before end of input"
    );
    mistake_in("<body><p>one</p><p cla");
}

#[test]
fn mistake_names_its_line() {
    assert!(mistake_in("<p>one</p>\n\n<p><b>two</i></p>").starts_with("line 3: "));
}

#[test]
fn mistakes_that_quick_xml_misses_are_read_as_before() {
    assert_eq!(text_of("<p title=\"a<b\">one</p>"), "one");
    assert_eq!(text_of("<!-- a -- b --><p>one</p>"), "one");
    assert_eq!(text_of("<p>one\u{1}two</p>"), "one\u{1}two");
    assert_eq!(text_of("<p>one</p>after"), "oneafter");
    assert_eq!(text_of("<p><m:math>one</m:math></p>"), "one");
}

#[test]
fn correct_xml_that_breaks_rules_of_xhtml_is_read_as_before() {
    assert_eq!(text_of("<p><nosuch>one</nosuch></p>"), "one");
    assert_eq!(text_of("<p><div>one</div></p>"), "one");
    assert_eq!(text_of("<p id=\"a\">one</p><p id=\"a\">two</p>"), "onetwo");
}
