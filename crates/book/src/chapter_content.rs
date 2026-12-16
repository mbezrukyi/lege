use content::{
    Alignment, Anchor, AnchorName, Block, BlockQuote, Chapter, CharacterCount, CodeBlock, Column,
    Heading, HeadingLevel, LanguageTag, LinkTarget, List, ListItem, ListKind, Paragraph, Picture,
    PictureFile, Span, Table, TableCell, TableRow,
};
use std::collections::HashMap;

use css::{Element, Imports, Screen, Style, Styles, Stylesheet, TextAlign};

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
const ELEMENT_OF_A_LINK: &str = "a";
const ATTRIBUTE_WITH_THE_TARGET_OF_A_LINK: &str = "href";
const ATTRIBUTE_WITH_THE_NAME_OF_AN_ANCHOR: &str = "id";
const OLD_ATTRIBUTE_WITH_THE_NAME_OF_AN_ANCHOR: &str = "name";
const CHARACTERS_OF_A_PICTURE: usize = 1;
const NON_BREAKING_SPACE: char = '\u{a0}';
const ELEMENT_OF_A_LINE_BREAK: &str = "br";
const ELEMENT_OF_A_HORIZONTAL_RULE: &str = "hr";

const RELATION_OF_A_STYLESHEET: &str = "stylesheet";
const RELATION_OF_A_STYLESHEET_NOT_IN_USE: &str = "alternate";

pub(crate) trait FilesOfBook {
    fn href_of_chapter(&self) -> &str;
    fn stylesheet(&self, href_of_referrer: &str, url: &str) -> Option<Stylesheet>;
    fn picture(&self, href: &str) -> Option<PictureFile>;
    fn link_target(&self, href: &str) -> LinkTarget;
}

struct ImportsFrom<'a> {
    files: &'a dyn FilesOfBook,
}

impl Imports for ImportsFrom<'_> {
    fn stylesheet(&self, href_of_importer: &str, url: &str) -> Option<Stylesheet> {
        self.files.stylesheet(href_of_importer, url)
    }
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

    fn is_empty(&self) -> bool {
        self.tree.node(self.id).children.is_empty()
    }
}

impl<'a> TreeElement<'a> {
    fn at(&self, id: NodeId) -> TreeElement<'a> {
        TreeElement {
            tree: self.tree,
            id,
        }
    }
}

struct ContentBuilder<'a> {
    tree: &'a Tree,
    files: &'a dyn FilesOfBook,
    styles: Styles,
    styles_of_elements: HashMap<NodeId, Style>,
    blocks: Vec<Block>,
    items_of_open_list: Option<Vec<ListItem>>,
    open_spans: Vec<Span>,
    open_alignment: Alignment,
    open_heading: Option<HeadingLevel>,
    open_link: Option<LinkTarget>,
    is_picture_on_open_line: bool,
    characters_of_closed_blocks: usize,
    anchors: Vec<Anchor>,
    anchors_waiting_for_content: Vec<AnchorName>,
}

pub(crate) fn read_chapter(
    markup: &str,
    language_of_book: Option<LanguageTag>,
    column: Column,
    files: &dyn FilesOfBook,
) -> Chapter {
    let tree = Tree::parse(markup);
    let mut styles = Styles::for_screen(Screen {
        width_in_pixels: column.width.0,
        text_size_in_pixels: column.text_size.0,
    });
    add_stylesheets(&tree, tree.root(), &mut styles, files);
    let mut builder = ContentBuilder {
        tree: &tree,
        files,
        styles,
        styles_of_elements: HashMap::new(),
        blocks: Vec::new(),
        items_of_open_list: None,
        open_spans: Vec::new(),
        open_alignment: Alignment::default(),
        open_heading: None,
        open_link: None,
        is_picture_on_open_line: false,
        characters_of_closed_blocks: 0,
        anchors: Vec::new(),
        anchors_waiting_for_content: Vec::new(),
    };
    builder.visit(tree.root());
    builder.close_block();
    builder.place_the_waiting_anchors_at(builder.characters_of_closed_blocks);
    Chapter {
        language: language_of_chapter(&tree).or(language_of_book),
        blocks: builder.blocks,
        anchors: builder.anchors,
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
    let media = tree.attribute(id, "media").unwrap_or("").to_string();
    let imports = ImportsFrom { files };
    match tree.name(id) {
        Some("link") => {
            let has_relation = |wanted: &str| {
                tree.attribute(id, "rel").is_some_and(|relations| {
                    relations
                        .split_ascii_whitespace()
                        .any(|relation| relation.eq_ignore_ascii_case(wanted))
                })
            };
            let is_stylesheet_in_use = has_relation(RELATION_OF_A_STYLESHEET)
                && !has_relation(RELATION_OF_A_STYLESHEET_NOT_IN_USE);
            if is_stylesheet_in_use
                && let Some(stylesheet) = tree
                    .attribute(id, "href")
                    .and_then(|url| files.stylesheet(files.href_of_chapter(), url))
            {
                styles.add_stylesheet(
                    &Stylesheet {
                        media,
                        ..stylesheet
                    },
                    &imports,
                );
            }
        }
        Some("style") => styles.add_stylesheet(
            &Stylesheet {
                href: files.href_of_chapter().to_string(),
                css_text: tree.text_inside(id),
                media,
            },
            &imports,
        ),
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
                self.note_the_anchors_of(id, name);
                let style = self.style_of(id);
                if !style.is_displayed {
                    return;
                }
                let can_break_the_page = BLOCK_ELEMENTS.contains(&name.as_str());
                if can_break_the_page && style.starts_new_page {
                    self.break_page();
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
                    ELEMENT_OF_A_LINK => self.visit_link(id),
                    ELEMENT_OF_A_LINE_BREAK => self.visit_line_break(),
                    ELEMENT_OF_A_HORIZONTAL_RULE => self.visit_horizontal_rule(id),
                    name if BLOCK_ELEMENTS.contains(&name) => self.visit_plain_block(id, name),
                    _ => self.visit_children(id),
                }
                if can_break_the_page && style.ends_its_page {
                    self.break_page();
                }
            }
        }
    }

    fn style_of(&mut self, id: NodeId) -> Style {
        if let Some(style) = self.styles_of_elements.get(&id) {
            return *style;
        }
        let element = TreeElement {
            tree: self.tree,
            id,
        };
        let style_of_parent = element
            .parent()
            .map(|parent| self.style_of(parent.id))
            .unwrap_or_default();
        let style = self.styles.style_of(&element, &style_of_parent);
        self.styles_of_elements.insert(id, style);
        style
    }

    fn note_the_anchors_of(&mut self, id: NodeId, name_of_element: &str) {
        let tree = self.tree;
        let old_name = (name_of_element == ELEMENT_OF_A_LINK)
            .then(|| tree.attribute(id, OLD_ATTRIBUTE_WITH_THE_NAME_OF_AN_ANCHOR))
            .flatten();
        let names = [
            tree.attribute(id, ATTRIBUTE_WITH_THE_NAME_OF_AN_ANCHOR),
            old_name,
        ];
        for name in names.into_iter().flatten() {
            if !name.is_empty() {
                self.anchors_waiting_for_content
                    .push(AnchorName(name.to_string()));
            }
        }
    }

    fn place_the_waiting_anchors_at(&mut self, characters_from_chapter_start: usize) {
        for name in self.anchors_waiting_for_content.drain(..) {
            self.anchors.push(Anchor {
                name,
                characters_from_chapter_start: CharacterCount(characters_from_chapter_start),
            });
        }
    }

    fn visit_link(&mut self, id: NodeId) {
        let files = self.files;
        let target = self
            .tree
            .attribute(id, ATTRIBUTE_WITH_THE_TARGET_OF_A_LINK)
            .map(|href| files.link_target(href));
        if target.is_none() {
            self.visit_children(id);
            return;
        }
        let link_outside = std::mem::replace(&mut self.open_link, target);
        self.visit_children(id);
        self.open_link = link_outside;
    }

    fn break_page(&mut self) {
        self.close_block();
        self.blocks.push(Block::PageBreak);
    }

    fn visit_children(&mut self, id: NodeId) {
        for child in &self.tree.node(id).children {
            self.visit(*child);
        }
    }

    fn visit_line_break(&mut self) {
        let is_alone_on_its_line = self.open_spans.is_empty() && !self.is_picture_on_open_line;
        self.close_block();
        if is_alone_on_its_line {
            self.blocks.push(Block::BlankLine);
        }
    }

    fn visit_horizontal_rule(&mut self, id: NodeId) {
        self.close_block();
        let is_visible = self.style_of(id).is_visible;
        self.blocks.push(if is_visible {
            Block::HorizontalRule
        } else {
            Block::BlankLine
        });
    }

    fn visit_plain_block(&mut self, id: NodeId, name: &str) {
        let heading_outside = self.open_heading;
        let has_height = self.style_of(id).has_height;
        self.close_block();
        let block_count_before = self.blocks.len();
        self.open_heading = heading_level(name).or(heading_outside);
        self.visit_children(id);
        self.close_block();
        self.open_heading = heading_outside;
        let is_empty = self.blocks.len() == block_count_before;
        if is_empty && has_height {
            self.blocks.push(Block::BlankLine);
        }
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
            self.place_the_waiting_anchors_at(self.characters_of_closed_blocks);
            self.characters_of_closed_blocks += text.chars().count();
            self.blocks.push(Block::CodeBlock(CodeBlock { text }));
        }
    }

    fn collect_code(&mut self, id: NodeId, text: &mut String) {
        let tree = self.tree;
        match &tree.node(id).kind {
            NodeKind::Text(own) => {
                if self.shows_text_of(id) {
                    text.push_str(own);
                }
            }
            NodeKind::Element { .. } if !self.style_of(id).is_displayed => {}
            NodeKind::Element { name, .. } if name == "br" => text.push(LINE_BREAK),
            NodeKind::Element { .. } => {
                for child in &tree.node(id).children {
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
            if self.tree.name(*child).is_some() && !self.style_of(*child).is_displayed {
                continue;
            }
            match self.tree.name(*child) {
                Some("tr") => {
                    let shown_cells: Vec<NodeId> = self
                        .tree
                        .node(*child)
                        .children
                        .iter()
                        .copied()
                        .filter(|cell| {
                            self.tree
                                .name(*cell)
                                .is_some_and(|name| TABLE_CELL_ELEMENTS.contains(&name))
                                && self.style_of(*cell).is_displayed
                        })
                        .collect();
                    let cells: Vec<TableCell> = shown_cells
                        .iter()
                        .map(|cell| self.flattened_cell(*cell))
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

    fn flattened_cell(&mut self, cell: NodeId) -> TableCell {
        let characters_before_the_cell = self.characters_of_closed_blocks;
        let anchors_before_the_cell = self.anchors.len();
        let mut flattened = TableCell::default();
        flatten_into_cell(self.blocks_inside(cell), &mut flattened);
        for anchor in &mut self.anchors[anchors_before_the_cell..] {
            anchor.characters_from_chapter_start = CharacterCount(characters_before_the_cell);
        }
        self.characters_of_closed_blocks =
            characters_before_the_cell + character_count_of(&flattened.spans);
        flattened
    }

    fn shows_text_of(&mut self, text_id: NodeId) -> bool {
        self.tree
            .node(text_id)
            .parent
            .filter(|parent| *parent != self.tree.root())
            .is_none_or(|parent| self.style_of(parent).is_visible)
    }

    fn visit_picture(&mut self, id: NodeId, attribute_with_href: &str) {
        if !self.style_of(id).is_visible {
            return;
        }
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
            self.place_the_waiting_anchors_at(self.characters_of_closed_blocks);
            self.characters_of_closed_blocks += CHARACTERS_OF_A_PICTURE;
            self.blocks
                .push(Block::Picture(Picture { file, description }));
            self.is_picture_on_open_line = true;
        }
    }

    fn push_text(&mut self, id: NodeId, text: &str) {
        let Some(parent) = self.tree.node(id).parent else {
            return;
        };
        let style = if parent == self.tree.root() {
            Style::default()
        } else {
            self.style_of(parent)
        };
        if !style.is_visible {
            return;
        }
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
        if collapsed != " " {
            let spaces_before_the_text = usize::from(collapsed.starts_with(' '));
            self.place_the_waiting_anchors_at(
                self.characters_of_closed_blocks
                    + character_count_of(&self.open_spans)
                    + spaces_before_the_text,
            );
        }
        if self.open_spans.is_empty() {
            self.open_alignment = match style.text_align {
                TextAlign::Start => Alignment::Start,
                TextAlign::Centre => Alignment::Centred,
                TextAlign::End => Alignment::End,
            };
        }
        match self.open_spans.last_mut() {
            Some(last)
                if last.is_italic == style.is_italic
                    && last.is_bold == style.is_bold()
                    && last.link == self.open_link =>
            {
                last.text.push_str(&collapsed);
            }
            _ => self.open_spans.push(Span {
                text: collapsed,
                is_italic: style.is_italic,
                is_bold: style.is_bold(),
                link: self.open_link.clone(),
            }),
        }
    }

    fn close_block(&mut self) {
        self.is_picture_on_open_line = false;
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
        let holds_only_non_breaking_spaces = spans.iter().all(|span| {
            span.text
                .chars()
                .all(|character| character == NON_BREAKING_SPACE || character == ' ')
        });
        if holds_only_non_breaking_spaces {
            self.blocks.push(Block::BlankLine);
            return;
        }
        self.characters_of_closed_blocks += character_count_of(&spans);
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
                        link: None,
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
            Block::Picture(_) | Block::BlankLine | Block::HorizontalRule | Block::PageBreak => {}
        }
    }
}

fn character_count_of(spans: &[Span]) -> usize {
    spans.iter().map(|span| span.text.chars().count()).sum()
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
