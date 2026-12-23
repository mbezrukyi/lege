use crate::{Child, Element};

pub(crate) const ASKED_ELEMENT_ATTRIBUTE: &str = "ask";

struct TestNode {
    name: String,
    attributes: Vec<(String, String)>,
    parent: Option<usize>,
    children: Vec<TestChild>,
}

enum TestChild {
    Element(usize),
    Text(String),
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
            let text = &rest[..tag_start];
            if let Some(parent) = open
                && !text.trim().is_empty()
            {
                tree.nodes[parent]
                    .children
                    .push(TestChild::Text(text.to_string()));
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
            });
            if let Some(parent) = open {
                tree.nodes[parent].children.push(TestChild::Element(index));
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
                    .any(|(name, _)| name == ASKED_ELEMENT_ATTRIBUTE)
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
        let siblings: Vec<TestElement> = self
            .parent()?
            .node()
            .children
            .iter()
            .filter_map(|child| match child {
                TestChild::Element(index) => Some(self.at(*index)),
                TestChild::Text(_) => None,
            })
            .collect();
        let position = siblings
            .iter()
            .position(|sibling| sibling.index == self.index)?;
        siblings.get(position.checked_add_signed(steps)?).copied()
    }

    fn at(&self, index: usize) -> TestElement<'a> {
        TestElement {
            tree: self.tree,
            index,
        }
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
        Some(self.at(self.node().parent?))
    }

    fn previous_sibling(&self) -> Option<Self> {
        self.sibling_at(-1)
    }

    fn next_sibling(&self) -> Option<Self> {
        self.sibling_at(1)
    }

    fn children(&self) -> impl Iterator<Item = Child<'_, Self>> {
        self.node().children.iter().map(|child| match child {
            TestChild::Element(index) => Child::Element(self.at(*index)),
            TestChild::Text(text) => Child::Text(text),
        })
    }
}
