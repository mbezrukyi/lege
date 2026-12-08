use content::{Block, Chapter, Heading, HeadingLevel, Paragraph, Span};
use css::{Element, Styles};

use crate::tree::{NodeId, NodeKind, Tree};

const BLOCK_ELEMENTS: &[&str] = &[
    "address",
    "article",
    "aside",
    "blockquote",
    "body",
    "br",
    "dd",
    "div",
    "dl",
    "dt",
    "figcaption",
    "figure",
    "footer",
    "h1",
    "h2",
    "h3",
    "h4",
    "h5",
    "h6",
    "header",
    "hr",
    "li",
    "main",
    "nav",
    "ol",
    "p",
    "pre",
    "section",
    "table",
    "td",
    "th",
    "tr",
    "ul",
];

const ELEMENTS_WITH_NO_CONTENT: &[&str] = &["head", "script", "style", "template", "title"];

#[derive(Clone, Copy)]
struct TreeElement<'a> {
    tree: &'a Tree,
    id: NodeId,
}

impl Element for TreeElement<'_> {
    fn name(&self) -> &str {
        self.tree.name(self.id).unwrap_or("")
    }

    fn id(&self) -> Option<&str> {
        self.tree.attribute(self.id, "id")
    }

    fn has_class(&self, class: &str) -> bool {
        self.tree
            .attribute(self.id, "class")
            .is_some_and(|classes| classes.split_ascii_whitespace().any(|own| own == class))
    }

    fn parent(&self) -> Option<Self> {
        let parent = self.tree.node(self.id).parent?;
        (parent != self.tree.root()).then_some(TreeElement {
            tree: self.tree,
            id: parent,
        })
    }
}

struct ContentBuilder<'a> {
    tree: &'a Tree,
    styles: Styles,
    blocks: Vec<Block>,
    open_spans: Vec<Span>,
    open_heading: Option<HeadingLevel>,
}

pub(crate) fn read_chapter(
    markup: &str,
    read_stylesheet: impl Fn(&str) -> Option<String>,
) -> Chapter {
    let tree = Tree::parse(markup);
    let mut styles = Styles::default();
    add_stylesheets(&tree, tree.root(), &mut styles, &read_stylesheet);
    let mut builder = ContentBuilder {
        tree: &tree,
        styles,
        blocks: Vec::new(),
        open_spans: Vec::new(),
        open_heading: None,
    };
    builder.visit(tree.root());
    builder.close_block();
    Chapter {
        blocks: builder.blocks,
    }
}

fn add_stylesheets(
    tree: &Tree,
    id: NodeId,
    styles: &mut Styles,
    read_stylesheet: &impl Fn(&str) -> Option<String>,
) {
    match tree.name(id) {
        Some("link") => {
            let is_stylesheet = tree.attribute(id, "rel").is_some_and(|relations| {
                relations
                    .split_ascii_whitespace()
                    .any(|relation| relation.eq_ignore_ascii_case("stylesheet"))
            });
            if is_stylesheet
                && let Some(css_text) = tree.attribute(id, "href").and_then(read_stylesheet)
            {
                styles.add_stylesheet(&css_text);
            }
        }
        Some("style") => styles.add_stylesheet(&tree.text_inside(id)),
        _ => {}
    }
    for child in &tree.node(id).children {
        add_stylesheets(tree, *child, styles, read_stylesheet);
    }
}

impl ContentBuilder<'_> {
    fn visit(&mut self, id: NodeId) {
        match &self.tree.node(id).kind {
            NodeKind::Text(text) => self.push_text(id, text),
            NodeKind::Element { name, .. } => {
                if ELEMENTS_WITH_NO_CONTENT.contains(&name.as_str()) {
                    return;
                }
                let is_block = BLOCK_ELEMENTS.contains(&name.as_str());
                let heading_outside = self.open_heading;
                if is_block {
                    self.close_block();
                    self.open_heading = heading_level(name).or(heading_outside);
                }
                for child in &self.tree.node(id).children {
                    self.visit(*child);
                }
                if is_block {
                    self.close_block();
                    self.open_heading = heading_outside;
                }
            }
        }
    }

    fn push_text(&mut self, id: NodeId, text: &str) {
        let Some(parent) = self.tree.node(id).parent else {
            return;
        };
        let style = self.styles.style_of(&TreeElement {
            tree: self.tree,
            id: parent,
        });
        let mut collapsed = String::with_capacity(text.len());
        let mut follows_space = self
            .open_spans
            .last()
            .is_none_or(|span| span.text.ends_with(' '));
        for character in text.chars() {
            if character.is_ascii_whitespace() {
                if !follows_space {
                    collapsed.push(' ');
                }
                follows_space = true;
            } else {
                collapsed.push(character);
                follows_space = false;
            }
        }
        if collapsed.is_empty() {
            return;
        }
        match self.open_spans.last_mut() {
            Some(last) if last.is_italic == style.is_italic && last.is_bold == style.is_bold => {
                last.text.push_str(&collapsed);
            }
            _ => self.open_spans.push(Span {
                text: collapsed,
                is_italic: style.is_italic,
                is_bold: style.is_bold,
            }),
        }
    }

    fn close_block(&mut self) {
        let mut spans = std::mem::take(&mut self.open_spans);
        if let Some(last) = spans.last_mut() {
            let trimmed_length = last.text.trim_end_matches(' ').len();
            last.text.truncate(trimmed_length);
            if last.text.is_empty() {
                spans.pop();
            }
        }
        if spans.is_empty() {
            return;
        }
        self.blocks.push(match self.open_heading {
            Some(level) => Block::Heading(Heading { level, spans }),
            None => Block::Paragraph(Paragraph { spans }),
        });
    }
}

fn heading_level(name: &str) -> Option<HeadingLevel> {
    match name {
        "h1" => Some(HeadingLevel::One),
        "h2" => Some(HeadingLevel::Two),
        "h3" => Some(HeadingLevel::Three),
        "h4" => Some(HeadingLevel::Four),
        "h5" => Some(HeadingLevel::Five),
        "h6" => Some(HeadingLevel::Six),
        _ => None,
    }
}

#[cfg(test)]
mod tests;
