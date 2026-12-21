use content::{
    Alignment, Anchor, AnchorName, Block, BlockQuote, Chapter, CharacterCount, CodeBlock, Heading,
    HeadingLevel, Inline, LanguageTag, LinkTarget, List, ListItem, ListKind, Paragraph, Picture,
    PictureFile, Span, Table, TableCell, TableRow, length_of,
};
use std::collections::HashMap;

use css::cascade::{Style, Styles, TextAlign};
use css::{Element, Stylesheet, stylesheet};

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
const TAB_SPACES: &str = "    ";
const LINE_BREAK: char = '\n';
const LINK_ELEMENT: &str = "a";
const LINK_TARGET_ATTRIBUTE: &str = "href";
const ANCHOR_NAME_ATTRIBUTE: &str = "id";
const OLD_ANCHOR_NAME_ATTRIBUTE: &str = "name";
const NON_BREAKING_SPACE: char = '\u{a0}';
const LINE_BREAK_ELEMENT: &str = "br";
const HORIZONTAL_RULE_ELEMENT: &str = "hr";

const STYLESHEET_RELATION: &str = "stylesheet";
const ALTERNATE_RELATION: &str = "alternate";

pub(crate) trait BookFiles {
    fn chapter_href(&self) -> &str;
    fn stylesheet(&self, referrer_href: &str, url: &str) -> Option<Stylesheet>;
    fn picture(&self, href: &str) -> Option<PictureFile>;
    fn link_target(&self, href: &str) -> LinkTarget;
}

struct ImportsFrom<'a> {
    files: &'a dyn BookFiles,
}

impl stylesheet::Imports for ImportsFrom<'_> {
    fn stylesheet(&self, importer_href: &str, url: &str) -> Option<Stylesheet> {
        self.files.stylesheet(importer_href, url)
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
    files: &'a dyn BookFiles,
    styles: Styles,
    element_styles: HashMap<NodeId, Style>,
    blocks: Vec<Block>,
    open_list_items: Option<Vec<ListItem>>,
    open_inlines: Vec<Inline>,
    open_alignment: Alignment,
    open_heading: Option<HeadingLevel>,
    open_link: Option<LinkTarget>,
    closed_blocks_length: CharacterCount,
    anchors: Vec<Anchor>,
    anchors_waiting_for_content: Vec<AnchorName>,
}

pub(crate) fn read_chapter(
    markup: &str,
    book_language: Option<LanguageTag>,
    files: &dyn BookFiles,
) -> Chapter {
    let tree = Tree::parse(markup);
    let mut styles = Styles::default();
    add_stylesheets(&tree, tree.root(), &mut styles, files);
    let mut builder = ContentBuilder {
        tree: &tree,
        files,
        styles,
        element_styles: HashMap::new(),
        blocks: Vec::new(),
        open_list_items: None,
        open_inlines: Vec::new(),
        open_alignment: Alignment::default(),
        open_heading: None,
        open_link: None,
        closed_blocks_length: CharacterCount(0),
        anchors: Vec::new(),
        anchors_waiting_for_content: Vec::new(),
    };
    builder.visit(tree.root());
    builder.close_block();
    builder.add_waiting_anchors_at(builder.closed_blocks_length);
    Chapter {
        language: chapter_language(&tree).or(book_language),
        blocks: builder.blocks,
        anchors: builder.anchors,
    }
}

fn chapter_language(tree: &Tree) -> Option<LanguageTag> {
    tree.node(tree.root())
        .children
        .iter()
        .filter(|child| tree.name(**child) == Some("html"))
        .find_map(|html| tree.attribute(*html, "lang"))
        .filter(|language| !language.is_empty())
        .map(|language| LanguageTag(language.to_string()))
}

fn add_stylesheets(tree: &Tree, id: NodeId, styles: &mut Styles, files: &dyn BookFiles) {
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
            let is_stylesheet_in_use =
                has_relation(STYLESHEET_RELATION) && !has_relation(ALTERNATE_RELATION);
            if is_stylesheet_in_use
                && let Some(stylesheet) = tree
                    .attribute(id, "href")
                    .and_then(|url| files.stylesheet(files.chapter_href(), url))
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
                href: files.chapter_href().to_string(),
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
                self.note_anchors_of(id, name);
                let style = self.style_of(id);
                if !style.is_displayed {
                    return;
                }
                let can_break_page = BLOCK_ELEMENTS.contains(&name.as_str());
                if can_break_page && style.starts_new_page {
                    self.break_page();
                }
                match name.as_str() {
                    "blockquote" => self.visit_block_quote(id),
                    "ul" => self.visit_list(id, ListKind::Bulleted),
                    "ol" => self.visit_list(id, ListKind::Numbered),
                    "li" if self.open_list_items.is_some() => self.visit_list_item(id),
                    "pre" => self.visit_code_block(id),
                    "table" => self.visit_table(id),
                    "img" => self.visit_picture(id, "src"),
                    "image" => self.visit_picture(id, "href"),
                    LINK_ELEMENT => self.visit_link(id),
                    LINE_BREAK_ELEMENT => self.visit_line_break(),
                    HORIZONTAL_RULE_ELEMENT => self.visit_horizontal_rule(id),
                    name if BLOCK_ELEMENTS.contains(&name) => self.visit_plain_block(id, name),
                    _ => self.visit_children(id),
                }
                if can_break_page && style.ends_its_page {
                    self.break_page();
                }
            }
        }
    }

    fn style_of(&mut self, id: NodeId) -> Style {
        if let Some(style) = self.element_styles.get(&id) {
            return *style;
        }
        let element = TreeElement {
            tree: self.tree,
            id,
        };
        let parent_style = element
            .parent()
            .map(|parent| self.style_of(parent.id))
            .unwrap_or_default();
        let style = self.styles.style_of(&element, &parent_style);
        self.element_styles.insert(id, style);
        style
    }

    fn note_anchors_of(&mut self, id: NodeId, element_name: &str) {
        let tree = self.tree;
        let old_name = (element_name == LINK_ELEMENT)
            .then(|| tree.attribute(id, OLD_ANCHOR_NAME_ATTRIBUTE))
            .flatten();
        let names = [tree.attribute(id, ANCHOR_NAME_ATTRIBUTE), old_name];
        for name in names.into_iter().flatten() {
            if !name.is_empty() {
                self.anchors_waiting_for_content
                    .push(AnchorName(name.to_string()));
            }
        }
    }

    fn add_waiting_anchors_at(&mut self, distance_from_chapter_start: CharacterCount) {
        for name in self.anchors_waiting_for_content.drain(..) {
            self.anchors.push(Anchor {
                name,
                distance_from_chapter_start,
            });
        }
    }

    fn add_closed(&mut self, block: Block) {
        self.closed_blocks_length += block.length();
        self.blocks.push(block);
    }

    fn visit_link(&mut self, id: NodeId) {
        let files = self.files;
        let target = self
            .tree
            .attribute(id, LINK_TARGET_ATTRIBUTE)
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
        let is_alone_on_its_line = self.open_inlines.is_empty();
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
        let items_outside = self.open_list_items.take();
        let blocks = self.blocks_inside(id);
        self.open_list_items = items_outside;
        if !blocks.is_empty() {
            self.blocks.push(Block::BlockQuote(BlockQuote { blocks }));
        }
    }

    fn visit_list(&mut self, id: NodeId, kind: ListKind) {
        let items_outside = self.open_list_items.replace(Vec::new());
        let blocks_outside_any_item = self.blocks_inside(id);
        let mut items =
            std::mem::replace(&mut self.open_list_items, items_outside).unwrap_or_default();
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
        let blocks_before_item = std::mem::take(&mut self.blocks);
        let item_blocks = self.blocks_inside(id);
        if let Some(items) = &mut self.open_list_items {
            for blocks in [blocks_before_item, item_blocks] {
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
            .replace('\t', TAB_SPACES)
            .replace('\r', "");
        if !text.trim().is_empty() {
            self.add_waiting_anchors_at(self.closed_blocks_length);
            self.add_closed(Block::CodeBlock(CodeBlock { text }));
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
        let items_outside = self.open_list_items.take();
        let heading_outside = self.open_heading.take();
        let mut rows = Vec::new();
        self.collect_rows(id, &mut rows);
        self.open_list_items = items_outside;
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
        let length_before_cell = self.closed_blocks_length;
        let anchor_count_before_cell = self.anchors.len();
        let mut flattened = TableCell::default();
        flatten_into_cell(self.blocks_inside(cell), &mut flattened);
        for anchor in &mut self.anchors[anchor_count_before_cell..] {
            anchor.distance_from_chapter_start = length_before_cell;
        }
        self.closed_blocks_length = length_before_cell + flattened.length();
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
        let style = self.style_of(id);
        if !style.is_visible {
            return;
        }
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
        if file.is_none() && description.is_none() {
            return;
        }
        self.add_waiting_anchors_at(self.closed_blocks_length + length_of(&self.open_inlines));
        if self.open_inlines.is_empty() {
            self.open_alignment = alignment_of(&style);
        }
        self.open_inlines
            .push(Inline::Picture(Picture { file, description }));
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
        let mut follows_space = match self.open_inlines.last() {
            None => true,
            Some(Inline::Text(span)) => span.text.ends_with(' '),
            Some(Inline::Picture(_)) => false,
        };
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
            let spaces_before_text = CharacterCount(usize::from(collapsed.starts_with(' ')));
            self.add_waiting_anchors_at(
                self.closed_blocks_length + length_of(&self.open_inlines) + spaces_before_text,
            );
        }
        if self.open_inlines.is_empty() {
            self.open_alignment = alignment_of(&style);
        }
        match self.open_inlines.last_mut() {
            Some(Inline::Text(last))
                if last.is_italic == style.is_italic
                    && last.is_bold == style.is_bold()
                    && last.link == self.open_link =>
            {
                last.text.push_str(&collapsed);
            }
            _ => self.open_inlines.push(Inline::Text(Span {
                text: collapsed,
                is_italic: style.is_italic,
                is_bold: style.is_bold(),
                link: self.open_link.clone(),
            })),
        }
    }

    fn close_block(&mut self) {
        let mut inlines = std::mem::take(&mut self.open_inlines);
        if let Some(Inline::Text(last)) = inlines.last_mut() {
            let trimmed_length = last.text.trim_end_matches(' ').len();
            last.text.truncate(trimmed_length);
            if last.text.is_empty() {
                inlines.pop();
            }
        }
        if inlines.is_empty() {
            return;
        }
        let holds_words = inlines.iter().any(|inline| match inline {
            Inline::Text(span) => span
                .text
                .chars()
                .any(|character| character != NON_BREAKING_SPACE && character != ' '),
            Inline::Picture(_) => false,
        });
        if !holds_words {
            let mut pictures = inlines.iter().filter_map(|inline| match inline {
                Inline::Picture(picture) => Some(picture),
                Inline::Text(_) => None,
            });
            match (pictures.next(), pictures.next()) {
                (None, _) => {
                    self.blocks.push(Block::BlankLine);
                    return;
                }
                (Some(picture), None) => {
                    let picture = picture.clone();
                    self.move_line_anchors_to_closed_blocks_end();
                    self.add_closed(Block::Picture(picture));
                    return;
                }
                (Some(_), Some(_)) => {}
            }
        }
        let alignment = self.open_alignment;
        self.add_closed(match self.open_heading {
            Some(level) => Block::Heading(Heading {
                level,
                alignment,
                inlines,
            }),
            None => Block::Paragraph(Paragraph { alignment, inlines }),
        });
    }

    fn move_line_anchors_to_closed_blocks_end(&mut self) {
        let end = self.closed_blocks_length;
        for anchor in self.anchors.iter_mut().rev() {
            if anchor.distance_from_chapter_start <= end {
                break;
            }
            anchor.distance_from_chapter_start = end;
        }
    }
}

fn alignment_of(style: &Style) -> Alignment {
    match style.text_align {
        TextAlign::Start => Alignment::Start,
        TextAlign::Centre => Alignment::Centred,
        TextAlign::End => Alignment::End,
    }
}

fn flatten_into_cell(blocks: Vec<Block>, cell: &mut TableCell) {
    for block in blocks {
        match block {
            Block::Heading(Heading {
                alignment, inlines, ..
            })
            | Block::Paragraph(Paragraph { alignment, inlines }) => {
                match cell.spans.last_mut() {
                    Some(last) => last.text.push(' '),
                    None => cell.alignment = alignment,
                }
                cell.spans
                    .extend(inlines.into_iter().filter_map(|inline| match inline {
                        Inline::Text(span) => Some(span),
                        Inline::Picture(_) => None,
                    }));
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
                    inlines: vec![Inline::Text(Span {
                        text: code
                            .text
                            .split_whitespace()
                            .collect::<Vec<&str>>()
                            .join(" "),
                        is_italic: false,
                        is_bold: false,
                        link: None,
                    })],
                })],
                cell,
            ),
            Block::Table(table) => {
                for inner_cell in table.rows.into_iter().flat_map(|row| row.cells) {
                    flatten_into_cell(
                        vec![Block::Paragraph(Paragraph {
                            alignment: inner_cell.alignment,
                            inlines: inner_cell.spans.into_iter().map(Inline::Text).collect(),
                        })],
                        cell,
                    );
                }
            }
            Block::Picture(_) | Block::BlankLine | Block::HorizontalRule | Block::PageBreak => {}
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
