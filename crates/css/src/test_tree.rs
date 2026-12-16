use crate::Element;

pub(crate) const ATTRIBUTE_OF_THE_ASKED_ELEMENT: &str = "ask";

struct TestNode {
    name: String,
    attributes: Vec<(String, String)>,
    parent: Option<usize>,
    children: Vec<usize>,
    has_text: bool,
}

pub(crate) struct TestTree {
    nodes: Vec<TestNode>,
}

#[derive(Clone, Copy)]
pub(crate) struct TestElement<'a> {
    tree: &'a TestTree,
    index: usize,
}

impl TestTree {
    pub(crate) fn parse(markup: &str) -> TestTree {
        let mut tree = TestTree { nodes: Vec::new() };
        let mut open: Option<usize> = None;
        let mut rest = markup;
        while let Some(tag_start) = rest.find('<') {
            if let Some(parent) = open
                && !rest[..tag_start].trim().is_empty()
            {
                tree.nodes[parent].has_text = true;
            }
            let tag_end = rest[tag_start..].find('>').unwrap() + tag_start;
            let tag = &rest[tag_start + 1..tag_end];
            rest = &rest[tag_end + 1..];
            if tag.starts_with('/') {
                open = tree.nodes[open.unwrap()].parent;
                continue;
            }
            let is_closed_at_once = tag.ends_with('/');
            let tag = tag.trim_end_matches('/');
            let (name, attributes) = tag.split_once(' ').unwrap_or((tag, ""));
            let index = tree.nodes.len();
            tree.nodes.push(TestNode {
                name: name.to_string(),
                attributes: attributes_of(attributes),
                parent: open,
                children: Vec::new(),
                has_text: false,
            });
            if let Some(parent) = open {
                tree.nodes[parent].children.push(index);
            }
            if !is_closed_at_once {
                open = Some(index);
            }
        }
        tree
    }

    pub(crate) fn asked_element(&self) -> TestElement<'_> {
        let index = self
            .nodes
            .iter()
            .position(|node| {
                node.attributes
                    .iter()
                    .any(|(name, _)| name == ATTRIBUTE_OF_THE_ASKED_ELEMENT)
            })
            .unwrap();
        TestElement { tree: self, index }
    }
}

fn attributes_of(text: &str) -> Vec<(String, String)> {
    let mut attributes = Vec::new();
    let mut rest = text.trim_start();
    while !rest.is_empty() {
        let name_end = rest.find(['=', ' ']).unwrap_or(rest.len());
        let name = rest[..name_end].to_string();
        rest = &rest[name_end..];
        let mut value = String::new();
        if let Some(quoted) = rest.strip_prefix("=\"") {
            let value_end = quoted.find('"').unwrap();
            value = quoted[..value_end].to_string();
            rest = &quoted[value_end + 1..];
        }
        attributes.push((name, value));
        rest = rest.trim_start();
    }
    attributes
}

impl<'a> TestElement<'a> {
    fn node(&self) -> &'a TestNode {
        &self.tree.nodes[self.index]
    }

    fn sibling_at(&self, steps: isize) -> Option<Self> {
        let siblings = &self.tree.nodes[self.node().parent?].children;
        let position = siblings.iter().position(|sibling| *sibling == self.index)?;
        let index = *siblings.get(position.checked_add_signed(steps)?)?;
        Some(TestElement {
            tree: self.tree,
            index,
        })
    }
}

impl Element for TestElement<'_> {
    fn name(&self) -> &str {
        &self.node().name
    }

    fn attribute(&self, wanted: &str) -> Option<&str> {
        self.node()
            .attributes
            .iter()
            .find(|(name, _)| name == wanted)
            .map(|(_, value)| value.as_str())
    }

    fn parent(&self) -> Option<Self> {
        Some(TestElement {
            tree: self.tree,
            index: self.node().parent?,
        })
    }

    fn previous_sibling(&self) -> Option<Self> {
        self.sibling_at(-1)
    }

    fn next_sibling(&self) -> Option<Self> {
        self.sibling_at(1)
    }

    fn is_empty(&self) -> bool {
        self.node().children.is_empty() && !self.node().has_text
    }
}
