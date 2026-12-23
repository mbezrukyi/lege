use content::Name;

use crate::tree::{NodeId, NodeKind, Tree};
use crate::tree_element::TreeElement;
use crate::{ContentsLevel, with_single_spaces};

const NAVIGATION_ELEMENT: &str = "nav";
const NAVIGATION_TYPE_ATTRIBUTE: &str = "type";
const TABLE_OF_CONTENTS_TYPE: &str = "toc";
const LIST_ITEM: &str = "li";
const LINK: &str = "a";
const LINK_TARGET_ATTRIBUTE: &str = "href";
const HEADING: &str = "span";
const NCX_TABLE_OF_CONTENTS: &str = "navMap";
const NCX_ENTRY: &str = "navPoint";
const NCX_LABEL: &str = "navLabel";
const NCX_LINK: &str = "content";
const NCX_LINK_TARGET_ATTRIBUTE: &str = "src";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Format {
    NavigationDocument,
    Ncx,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ListedEntry<'a> {
    pub(crate) name: Name,
    pub(crate) level: ContentsLevel,
    pub(crate) href: Option<&'a str>,
}

pub(crate) fn entries_in(tree: &Tree, format: Format) -> Vec<ListedEntry<'_>> {
    let mut entries = Vec::new();
    let table_of_contents = tree
        .elements()
        .find(|id| format.is_table_of_contents(tree, *id));
    if let Some(id) = table_of_contents {
        add_entries_inside(id, ContentsLevel::TOP, tree, format, &mut entries);
    }
    entries
}

fn add_entries_inside<'a>(
    id: NodeId,
    level: ContentsLevel,
    tree: &'a Tree,
    format: Format,
    entries: &mut Vec<ListedEntry<'a>>,
) {
    for child in &tree.node(id).children {
        if tree.name(*child) == Some(format.entry_element()) {
            entries.push(format.entry_at(*child, level, tree));
            let lower_level = ContentsLevel(level.0 + 1);
            add_entries_inside(*child, lower_level, tree, format, entries);
        } else {
            add_entries_inside(*child, level, tree, format, entries);
        }
    }
}

impl Format {
    fn is_table_of_contents(self, tree: &Tree, id: NodeId) -> bool {
        match self {
            Format::NavigationDocument => {
                tree.name(id) == Some(NAVIGATION_ELEMENT)
                    && tree
                        .attribute(id, NAVIGATION_TYPE_ATTRIBUTE)
                        .is_some_and(|types| {
                            types
                                .split_ascii_whitespace()
                                .any(|navigation_type| navigation_type == TABLE_OF_CONTENTS_TYPE)
                        })
            }
            Format::Ncx => tree.name(id) == Some(NCX_TABLE_OF_CONTENTS),
        }
    }

    fn entry_element(self) -> &'static str {
        match self {
            Format::NavigationDocument => LIST_ITEM,
            Format::Ncx => NCX_ENTRY,
        }
    }

    fn link_element(self) -> &'static str {
        match self {
            Format::NavigationDocument => LINK,
            Format::Ncx => NCX_LINK,
        }
    }

    fn link_target_attribute(self) -> &'static str {
        match self {
            Format::NavigationDocument => LINK_TARGET_ATTRIBUTE,
            Format::Ncx => NCX_LINK_TARGET_ATTRIBUTE,
        }
    }

    fn entry_at(self, id: NodeId, level: ContentsLevel, tree: &Tree) -> ListedEntry<'_> {
        let mut own_nodes = Vec::new();
        self.add_nodes_outside_inner_entries(id, tree, &mut own_nodes);
        let own_element = |name: &str| {
            own_nodes
                .iter()
                .copied()
                .find(|node| tree.name(*node) == Some(name))
        };
        let link = own_element(self.link_element());
        let (name_element, text) = match self {
            Format::NavigationDocument => {
                let own_text = own_nodes
                    .iter()
                    .filter_map(|node| match &tree.node(*node).kind {
                        NodeKind::Text(text) => Some(text.as_str()),
                        NodeKind::Element { .. } => None,
                    })
                    .collect();
                (link.or_else(|| own_element(HEADING)), own_text)
            }
            Format::Ncx => {
                let label = own_element(NCX_LABEL);
                let label_text = label.map(|label| tree.text_inside(label));
                (label, label_text.unwrap_or_default())
            }
        };
        let name_element = TreeElement {
            tree,
            id: name_element.unwrap_or(id),
        };
        ListedEntry {
            name: Name {
                text: with_single_spaces(&text),
                text_direction: name_element.text_direction(),
            },
            level,
            href: link.and_then(|link| tree.attribute(link, self.link_target_attribute())),
        }
    }

    fn add_nodes_outside_inner_entries(self, id: NodeId, tree: &Tree, nodes: &mut Vec<NodeId>) {
        for child in &tree.node(id).children {
            if tree.name(*child) != Some(self.entry_element()) {
                nodes.push(*child);
                self.add_nodes_outside_inner_entries(*child, tree, nodes);
            }
        }
    }
}

#[cfg(test)]
mod tests;
