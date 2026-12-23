use content::TextDirection;
use css::cascade::Direction;
use css::directionality::directionality_of;
use css::{Child, Element};

use crate::tree::{NodeId, NodeKind, Tree};

#[derive(Clone, Copy)]
pub(crate) struct TreeElement<'a> {
    pub(crate) tree: &'a Tree,
    pub(crate) id: NodeId,
}

impl Element for TreeElement<'_> {
    fn name(&self) -> &str {
        self.tree.name(self.id).unwrap_or("")
    }

    fn attribute(&self, name: &str) -> Option<&str> {
        self.tree.attribute(self.id, name)
    }

    fn parent(&self) -> Option<Self> {
        let parent = self.tree.node(self.id).parent?;
        (parent != self.tree.root()).then_some(self.at(parent))
    }

    fn previous_sibling(&self) -> Option<Self> {
        Some(self.at(self.tree.element_before(self.id)?))
    }

    fn next_sibling(&self) -> Option<Self> {
        Some(self.at(self.tree.element_after(self.id)?))
    }

    fn children(&self) -> impl Iterator<Item = Child<'_, Self>> {
        let children = &self.tree.node(self.id).children;
        children
            .iter()
            .map(|child| match &self.tree.node(*child).kind {
                NodeKind::Element { .. } => Child::Element(self.at(*child)),
                NodeKind::Text(text) => Child::Text(text),
            })
    }
}

impl<'a> TreeElement<'a> {
    fn at(&self, id: NodeId) -> TreeElement<'a> {
        TreeElement {
            tree: self.tree,
            id,
        }
    }

    pub(crate) fn text_direction(&self) -> TextDirection {
        text_direction_from(directionality_of(self))
    }
}

pub(crate) fn text_direction_from(direction: Direction) -> TextDirection {
    match direction {
        Direction::LeftToRight => TextDirection::LeftToRight,
        Direction::RightToLeft => TextDirection::RightToLeft,
    }
}
