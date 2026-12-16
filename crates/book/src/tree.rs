use quick_xml::Reader;
use quick_xml::escape::{resolve_html5_entity, unescape_with};
use quick_xml::events::{BytesStart, Event};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) struct NodeId(usize);

#[derive(Debug)]
pub(crate) enum NodeKind {
    Element {
        name: String,
        attributes: Vec<(String, String)>,
    },
    Text(String),
}

#[derive(Debug)]
pub(crate) struct Node {
    pub(crate) kind: NodeKind,
    pub(crate) parent: Option<NodeId>,
    pub(crate) children: Vec<NodeId>,
    position_among_siblings: usize,
}

#[derive(Debug)]
pub(crate) struct Tree {
    nodes: Vec<Node>,
}

const ROOT_NAME: &str = "#root";

impl Tree {
    pub(crate) fn parse(markup: &str) -> Tree {
        let mut tree = Tree {
            nodes: vec![Node {
                kind: NodeKind::Element {
                    name: ROOT_NAME.to_string(),
                    attributes: Vec::new(),
                },
                parent: None,
                children: Vec::new(),
                position_among_siblings: 0,
            }],
        };
        let mut reader = Reader::from_str(markup);
        let config = reader.config_mut();
        config.check_end_names = false;
        config.allow_unmatched_ends = true;
        config.allow_dangling_amp = true;

        let mut open = tree.root();
        while let Ok(event) = reader.read_event() {
            match event {
                Event::Start(start) => open = tree.push_element(open, &start),
                Event::Empty(start) => {
                    tree.push_element(open, &start);
                }
                Event::End(end) => {
                    let name = local_name(end.name().as_ref());
                    if let Some(closed) = tree.nearest_open(open, &name) {
                        open = tree.node(closed).parent.unwrap_or(tree.root());
                    }
                }
                Event::Text(text) => tree.push_text(open, &text.into_inner()),
                Event::CData(data) => tree.push_text(open, &data.into_inner()),
                Event::GeneralRef(reference) => {
                    if let Ok(Some(character)) = reference.resolve_char_ref() {
                        tree.push_text(open, character.encode_utf8(&mut [0; 4]));
                    } else {
                        let name = reference.into_inner();
                        match resolve_html5_entity(&name) {
                            Some(text) => tree.push_text(open, text),
                            None => tree.push_text(open, &format!("&{name};")),
                        }
                    }
                }
                Event::Eof => break,
                _ => {}
            }
        }
        tree
    }

    pub(crate) fn root(&self) -> NodeId {
        NodeId(0)
    }

    pub(crate) fn node(&self, id: NodeId) -> &Node {
        &self.nodes[id.0]
    }

    pub(crate) fn name(&self, id: NodeId) -> Option<&str> {
        match &self.node(id).kind {
            NodeKind::Element { name, .. } => Some(name),
            NodeKind::Text(_) => None,
        }
    }

    pub(crate) fn attribute(&self, id: NodeId, wanted: &str) -> Option<&str> {
        match &self.node(id).kind {
            NodeKind::Element { attributes, .. } => attributes
                .iter()
                .find(|(name, _)| name == wanted)
                .map(|(_, value)| value.as_str()),
            NodeKind::Text(_) => None,
        }
    }

    pub(crate) fn element_before(&self, id: NodeId) -> Option<NodeId> {
        let node = self.node(id);
        self.node(node.parent?).children[..node.position_among_siblings]
            .iter()
            .rev()
            .copied()
            .find(|sibling| self.name(*sibling).is_some())
    }

    pub(crate) fn element_after(&self, id: NodeId) -> Option<NodeId> {
        let node = self.node(id);
        self.node(node.parent?).children[node.position_among_siblings + 1..]
            .iter()
            .copied()
            .find(|sibling| self.name(*sibling).is_some())
    }

    pub(crate) fn text_inside(&self, id: NodeId) -> String {
        let mut text = String::new();
        self.collect_text(id, &mut text);
        text
    }

    fn collect_text(&self, id: NodeId, text: &mut String) {
        if let NodeKind::Text(own) = &self.node(id).kind {
            text.push_str(own);
        }
        for child in &self.node(id).children {
            self.collect_text(*child, text);
        }
    }

    fn push(&mut self, parent: NodeId, kind: NodeKind) -> NodeId {
        let id = NodeId(self.nodes.len());
        self.nodes.push(Node {
            kind,
            parent: Some(parent),
            children: Vec::new(),
            position_among_siblings: self.nodes[parent.0].children.len(),
        });
        self.nodes[parent.0].children.push(id);
        id
    }

    fn push_element(&mut self, parent: NodeId, start: &BytesStart<'_>) -> NodeId {
        let attributes = start
            .attributes()
            .with_checks(false)
            .flatten()
            .map(|attribute| {
                let value = unescape_with(&attribute.value, resolve_html5_entity)
                    .map(|value| value.into_owned())
                    .unwrap_or_else(|_| attribute.value.to_string());
                (local_name(attribute.key.as_ref()), value)
            })
            .collect();
        self.push(
            parent,
            NodeKind::Element {
                name: local_name(start.name().as_ref()),
                attributes,
            },
        )
    }

    fn push_text(&mut self, parent: NodeId, text: &str) {
        if let Some(last) = self.nodes[parent.0].children.last().copied()
            && let NodeKind::Text(existing) = &mut self.nodes[last.0].kind
        {
            existing.push_str(text);
            return;
        }
        self.push(parent, NodeKind::Text(text.to_string()));
    }

    fn nearest_open(&self, open: NodeId, name: &str) -> Option<NodeId> {
        let mut candidate = Some(open);
        while let Some(id) = candidate {
            if id != self.root() && self.name(id) == Some(name) {
                return Some(id);
            }
            candidate = self.node(id).parent;
        }
        None
    }
}

fn local_name(qualified_name: &str) -> String {
    let local = qualified_name.rsplit(':').next().unwrap_or(qualified_name);
    local.to_ascii_lowercase()
}

#[cfg(test)]
mod tests;
