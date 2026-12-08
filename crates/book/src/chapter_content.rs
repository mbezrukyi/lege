use content::{
    Alignment, Block, BlockQuote, Chapter, CodeBlock, Heading, HeadingLevel, LanguageTag, List,
    ListItem, ListKind, Paragraph, Picture, PictureFile, Span, Table, TableCell, TableRow,
};
use css::{Element, Styles, TextAlign};

use crate::tree::{NodeId, NodeKind, Tree};

const BLOCK_ELEMENTS: &[&str] = &[
    "address",
    "article",
    "aside",
    "blockquote",
    "body",
    "br",
    "caption",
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
const TABLE_CELL_ELEMENTS: &[&str] = &["td", "th"];
const SPACES_OF_A_TAB: &str = "    ";
const LINE_BREAK: char = '\n';

pub(crate) trait FilesOfBook {
    fn stylesheet(&self, href: &str) -> Option<String>;
    fn picture(&self, href: &str) -> Option<PictureFile>;
}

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
    files: &'a dyn FilesOfBook,
    styles: Styles,
    blocks: Vec<Block>,
    items_of_open_list: Option<Vec<ListItem>>,
    open_spans: Vec<Span>,
    open_alignment: Alignment,
    open_heading: Option<HeadingLevel>,
}

pub(crate) fn read_chapter(
    markup: &str,
    language_of_book: Option<LanguageTag>,
    files: &dyn FilesOfBook,
) -> Chapter {
    let tree = Tree::parse(markup);
    let mut styles = Styles::default();
    add_stylesheets(&tree, tree.root(), &mut styles, files);
    let mut builder = ContentBuilder {
        tree: &tree,
        files,
        styles,
        blocks: Vec::new(),
        items_of_open_list: None,
        open_spans: Vec::new(),
        open_alignment: Alignment::default(),
        open_heading: None,
    };
    builder.visit(tree.root());
    builder.close_block();
    Chapter {
        language: language_of_chapter(&tree).or(language_of_book),
        blocks: builder.blocks,
    }
}

fn language_of_chapter(tree: &Tree) -> Option<LanguageTag> {
    tree.node(tree.root())
        .children
        .iter()
        .filter(|child| tree.name(**child) == Some("html"))
        .find_map(|html| tree.attribute(*html, "lang"))
        .filter(|language| !language.is_empty())
        .map(|language| LanguageTag(language.to_string()))
}

fn add_stylesheets(tree: &Tree, id: NodeId, styles: &mut Styles, files: &dyn FilesOfBook) {
    match tree.name(id) {
        Some("link") => {
            let is_stylesheet = tree.attribute(id, "rel").is_some_and(|relations| {
                relations
                    .split_ascii_whitespace()
                    .any(|relation| relation.eq_ignore_ascii_case("stylesheet"))
            });
            if is_stylesheet
                && let Some(css_text) = tree
                    .attribute(id, "href")
                    .and_then(|href| files.stylesheet(href))
            {
                styles.add_stylesheet(&css_text);
            }
        }
        Some("style") => styles.add_stylesheet(&tree.text_inside(id)),
        _ => {}
    }
    for child in &tree.node(id).children {
        add_stylesheets(tree, *child, styles, files);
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
                match name.as_str() {
                    "blockquote" => self.visit_block_quote(id),
                    "ul" => self.visit_list(id, ListKind::Bulleted),
                    "ol" => self.visit_list(id, ListKind::Numbered),
                    "li" if self.items_of_open_list.is_some() => self.visit_list_item(id),
                    "pre" => self.visit_code_block(id),
                    "table" => self.visit_table(id),
                    "img" => self.visit_picture(id, "src"),
                    "image" => self.visit_picture(id, "href"),
                    name if BLOCK_ELEMENTS.contains(&name) => self.visit_plain_block(id, name),
                    _ => self.visit_children(id),
                }
            }
        }
    }

    fn visit_children(&mut self, id: NodeId) {
        for child in &self.tree.node(id).children {
            self.visit(*child);
        }
    }

    fn visit_plain_block(&mut self, id: NodeId, name: &str) {
        let heading_outside = self.open_heading;
        self.close_block();
        self.open_heading = heading_level(name).or(heading_outside);
        self.visit_children(id);
        self.close_block();
        self.open_heading = heading_outside;
    }

    fn blocks_inside(&mut self, id: NodeId) -> Vec<Block> {
        self.close_block();
        let blocks_outside = std::mem::take(&mut self.blocks);
        self.visit_children(id);
        self.close_block();
        std::mem::replace(&mut self.blocks, blocks_outside)
    }

    fn visit_block_quote(&mut self, id: NodeId) {
        let items_outside = self.items_of_open_list.take();
        let blocks = self.blocks_inside(id);
        self.items_of_open_list = items_outside;
        if !blocks.is_empty() {
            self.blocks.push(Block::BlockQuote(BlockQuote { blocks }));
        }
    }

    fn visit_list(&mut self, id: NodeId, kind: ListKind) {
        let items_outside = self.items_of_open_list.replace(Vec::new());
        let blocks_outside_any_item = self.blocks_inside(id);
        let mut items =
            std::mem::replace(&mut self.items_of_open_list, items_outside).unwrap_or_default();
        if !blocks_outside_any_item.is_empty() {
            items.push(ListItem {
                blocks: blocks_outside_any_item,
            });
        }
        if !items.is_empty() {
            self.blocks.push(Block::List(List { kind, items }));
        }
    }

    fn visit_list_item(&mut self, id: NodeId) {
        self.close_block();
        let blocks_before_the_item = std::mem::take(&mut self.blocks);
        let blocks_of_the_item = self.blocks_inside(id);
        if let Some(items) = &mut self.items_of_open_list {
            for blocks in [blocks_before_the_item, blocks_of_the_item] {
                if !blocks.is_empty() {
                    items.push(ListItem { blocks });
                }
            }
        }
    }

    fn visit_code_block(&mut self, id: NodeId) {
        self.close_block();
        let mut text = String::new();
        self.collect_code(id, &mut text);
        let text = text
            .strip_prefix(LINE_BREAK)
            .unwrap_or(&text)
            .trim_end()
            .replace('\t', SPACES_OF_A_TAB)
            .replace('\r', "");
        if !text.trim().is_empty() {
            self.blocks.push(Block::CodeBlock(CodeBlock { text }));
        }
    }

    fn collect_code(&self, id: NodeId, text: &mut String) {
        match &self.tree.node(id).kind {
            NodeKind::Text(own) => text.push_str(own),
            NodeKind::Element { name, .. } if name == "br" => text.push(LINE_BREAK),
            NodeKind::Element { .. } => {
                for child in &self.tree.node(id).children {
                    self.collect_code(*child, text);
                }
            }
        }
    }

    fn visit_table(&mut self, id: NodeId) {
        self.close_block();
        let items_outside = self.items_of_open_list.take();
        let heading_outside = self.open_heading.take();
        let mut rows = Vec::new();
        self.collect_rows(id, &mut rows);
        self.items_of_open_list = items_outside;
        self.open_heading = heading_outside;
        if !rows.is_empty() {
            self.blocks.push(Block::Table(Table { rows }));
        }
    }

    fn collect_rows(&mut self, id: NodeId, rows: &mut Vec<TableRow>) {
        for child in &self.tree.node(id).children {
            match self.tree.name(*child) {
                Some("tr") => {
                    let cells: Vec<TableCell> = self
                        .tree
                        .node(*child)
                        .children
                        .iter()
                        .filter(|cell| {
                            self.tree
                                .name(**cell)
                                .is_some_and(|name| TABLE_CELL_ELEMENTS.contains(&name))
                        })
                        .map(|cell| {
                            let mut flattened = TableCell::default();
                            flatten_into_cell(self.blocks_inside(*cell), &mut flattened);
                            flattened
                        })
                        .collect();
                    if !cells.is_empty() {
                        rows.push(TableRow { cells });
                    }
                }
                Some("caption") => self.visit_plain_block(*child, "caption"),
                Some(_) => self.collect_rows(*child, rows),
                None => {}
            }
        }
    }

    fn visit_picture(&mut self, id: NodeId, attribute_with_href: &str) {
        self.close_block();
        let file = self
            .tree
            .attribute(id, attribute_with_href)
            .and_then(|href| self.files.picture(href));
        let description = self
            .tree
            .attribute(id, "alt")
            .map(|description| {
                description
                    .split_whitespace()
                    .collect::<Vec<&str>>()
                    .join(" ")
            })
            .filter(|description| !description.is_empty());
        if file.is_some() || description.is_some() {
            self.blocks
                .push(Block::Picture(Picture { file, description }));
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
        if self.open_spans.is_empty() {
            self.open_alignment = match style.text_align {
                TextAlign::Start => Alignment::Start,
                TextAlign::Centre => Alignment::Centred,
                TextAlign::End => Alignment::End,
            };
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
        let alignment = self.open_alignment;
        self.blocks.push(match self.open_heading {
            Some(level) => Block::Heading(Heading {
                level,
                alignment,
                spans,
            }),
            None => Block::Paragraph(Paragraph { alignment, spans }),
        });
    }
}

fn flatten_into_cell(blocks: Vec<Block>, cell: &mut TableCell) {
    for block in blocks {
        match block {
            Block::Heading(Heading {
                alignment, spans, ..
            })
            | Block::Paragraph(Paragraph { alignment, spans }) => {
                match cell.spans.last_mut() {
                    Some(last) => last.text.push(' '),
                    None => cell.alignment = alignment,
                }
                cell.spans.extend(spans);
            }
            Block::BlockQuote(BlockQuote { blocks }) => flatten_into_cell(blocks, cell),
            Block::List(list) => {
                for item in list.items {
                    flatten_into_cell(item.blocks, cell);
                }
            }
            Block::CodeBlock(code) => flatten_into_cell(
                vec![Block::Paragraph(Paragraph {
                    alignment: Alignment::Start,
                    spans: vec![Span {
                        text: code
                            .text
                            .split_whitespace()
                            .collect::<Vec<&str>>()
                            .join(" "),
                        is_italic: false,
                        is_bold: false,
                    }],
                })],
                cell,
            ),
            Block::Table(table) => {
                for inner_cell in table.rows.into_iter().flat_map(|row| row.cells) {
                    flatten_into_cell(
                        vec![Block::Paragraph(Paragraph {
                            alignment: inner_cell.alignment,
                            spans: inner_cell.spans,
                        })],
                        cell,
                    );
                }
            }
            Block::Picture(_) => {}
        }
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
