use super::Tree;

fn text_of(markup: &str) -> String {
    let tree = Tree::parse(markup);
    tree.text_inside(tree.root())
}

#[test]
fn a_named_entity_of_html_becomes_its_character() {
    assert_eq!(
        text_of("<p>caf&eacute;&nbsp;&amp;&#233;</p>"),
        "caf\u{e9}\u{a0}&\u{e9}"
    );
}

#[test]
fn a_self_closed_element_takes_nothing_that_follows() {
    let tree = Tree::parse("<p><a id=\"x\"/>text</p>");
    let paragraph = tree.node(tree.root()).children[0];
    let anchor = tree.node(paragraph).children[0];
    assert_eq!(tree.name(anchor), Some("a"));
    assert_eq!(tree.attribute(anchor, "id"), Some("x"));
    assert!(tree.node(anchor).children.is_empty());
    assert_eq!(tree.node(paragraph).children.len(), 2);
}

#[test]
fn an_end_tag_with_no_start_is_ignored() {
    assert_eq!(text_of("<p>one</i> two</p><p>three</p>"), "one twothree");
}

#[test]
fn an_end_tag_closes_the_elements_left_open_inside_it() {
    let tree = Tree::parse("<div><p><i>one</p>two</div>");
    let division = tree.node(tree.root()).children[0];
    assert_eq!(tree.node(division).children.len(), 2);
}
