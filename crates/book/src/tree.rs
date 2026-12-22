use std::fmt;

use quick_xml::Reader;
use quick_xml::errors::{Error, IllFormedError};
use quick_xml::escape::{EscapeError, resolve_html5_entity, unescape_with};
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

#[derive(Debug)]
pub(crate) struct XmlMistake {
    line: usize,
    error: Error,
}

const ROOT_NAME: &str = "#root";

impl Tree {
    pub(crate) fn parse(markup: &str) -> Result<Tree, XmlMistake> {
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
        let mut open = tree.root();
        loop {
            let event = reader
                .read_event()
                .map_err(|error| XmlMistake::at(markup, reader.error_position(), error))?;
            let mistake_in_event =
                |error: Error| XmlMistake::at(markup, reader.buffer_position(), error);
            match event {
                Event::Start(start) => {
                    open = tree.push_element(open, &start).map_err(mistake_in_event)?
                }
                Event::Empty(start) => {
                    tree.push_element(open, &start).map_err(mistake_in_event)?;
                }
                Event::End(_) => open = tree.node(open).parent.unwrap_or(tree.root()),
                Event::Text(text) => tree.push_text(open, &text.into_inner()),
                Event::CData(data) => tree.push_text(open, &data.into_inner()),
                Event::GeneralRef(reference) => {
                    match reference.resolve_char_ref().map_err(mistake_in_event)? {
                        Some(character) => tree.push_text(open, character.encode_utf8(&mut [0; 4])),
                        None => {
                            let name = reference.into_inner();
                            match resolve_html5_entity(&name) {
                                Some(text) => tree.push_text(open, text),
                                None => tree.push_text(open, &format!("&{name};")),
                            }
                        }
                    }
                }
                Event::Eof => break,
                _ => {}
            }
        }
        if open != tree.root()
            && let Some(name) = tree.name(open)
        {
            let never_closed = IllFormedError::MissingEndTag(name.to_string());
            return Err(XmlMistake::at(
                markup,
                reader.buffer_position(),
                never_closed.into(),
            ));
        }
        Ok(tree)
    }

    pub(crate) fn root(&self) -> NodeId {
        NodeId(0)
    }

    pub(crate) fn elements(&self) -> impl Iterator<Item = NodeId> {
        (0..self.nodes.len())
            .map(NodeId)
            .filter(|id| self.name(*id).is_some())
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

    fn push_element(&mut self, parent: NodeId, start: &BytesStart<'_>) -> Result<NodeId, Error> {
        let attributes = start
            .attributes()
            .map(|attribute| {
                let attribute = attribute?;
                let value = attribute_value(&attribute.value)?;
                Ok((local_name(attribute.key.as_ref()), value))
            })
            .collect::<Result<_, Error>>()?;
        Ok(self.push(
            parent,
            NodeKind::Element {
                name: local_name(start.name().as_ref()),
                attributes,
            },
        ))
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
}

impl XmlMistake {
    fn at(markup: &str, position: u64, error: Error) -> XmlMistake {
        let end = usize::try_from(position).map_or(markup.len(), |end| end.min(markup.len()));
        let line = markup
            .bytes()
            .take(end)
            .filter(|byte| *byte == b'\n')
            .count()
            + 1;
        XmlMistake { line, error }
    }
}

impl fmt::Display for XmlMistake {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "line {}: {}", self.line, self.error)
    }
}

fn attribute_value(raw: &str) -> Result<String, EscapeError> {
    let mut value = String::with_capacity(raw.len());
    let mut rest = raw;
    loop {
        match unescape_with(rest, resolve_html5_entity) {
            Ok(unescaped) => {
                value.push_str(&unescaped);
                return Ok(value);
            }
            Err(EscapeError::UnrecognizedEntity(name, _)) => {
                let reference = name.start.saturating_sub(1)..name.end + 1;
                value.push_str(&unescape_with(
                    &rest[..reference.start],
                    resolve_html5_entity,
                )?);
                value.push_str(&rest[reference.clone()]);
                rest = &rest[reference.end..];
            }
            Err(error) => return Err(error),
        }
    }
}

fn local_name(qualified_name: &str) -> String {
    let local = qualified_name.rsplit(':').next().unwrap_or(qualified_name);
    local.to_string()
}

#[cfg(test)]
mod tests;
