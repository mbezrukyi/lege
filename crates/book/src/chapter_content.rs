mod code_lines;

use content::{
    Alignment, Anchor, AnchorName, Block, BlockStyle, Border, BorderModel, BorderStyle, BoxArea,
    Break, BreakInside, CellVerticalAlign, Chapter, CharacterCount, CharacterRanges, Clear,
    ColumnGroup, ColumnSpan, DecoratedRun, DecoratedRunIndex, Decoration, Description, DirectedRun,
    EmptyBlock, Font, FontFace, FontFamily, FontHref, FontList, FontListIndex, FontSetting,
    FontWeight, Inline, Inside, LanguageTag, LeastLines, Length, LineHeight, LinkIndex, LinkTarget,
    ListItem, Marker, Offset, PaintedPicture, PaintedPicturesIndex, PaintedPosition, PaintedSize,
    Picture, PictureDisplay, PictureFile, PictureStyle, Pixels, Repeat, Repeats, RowGroup, RowSpan,
    Sides, Size, Span, Table, TableCell, TableRow, TextDirection, TextDirectionSource, TextSide,
    TextSizes, Typeface, VerticalAlign, WhiteSpace,
};
use std::collections::HashMap;
use std::num::NonZeroUsize;
use std::ops::Range;
use std::rc::Rc;

use css::cascade::{
    self, ContentItem, DefaultStyle, Direction, Display, Float, ListStylePosition, PageBreak,
    PseudoElement, QuotePair, Referrer, Style, Styles, TextAlign, UnicodeBidi, Url,
};
use css::counter_style::CounterStyle;
use css::directionality::attribute_text_direction;
use css::fonts::{FontFamilies, GenericFamily};
use css::{Element, Stylesheet, stylesheet};

use crate::first_letter::first_letter_in;
use crate::tree::{NodeId, NodeKind, Tree};
use crate::tree_element::{TreeElement, text_direction_from};
use crate::with_single_spaces;
use code_lines::{LettersByTypeface, set_code_apart_from_paragraphs};

const ELEMENTS_WITH_NO_CONTENT: &[&str] = &["head", "script", "style", "template", "title"];
const ELEMENTS_WHOSE_SPACE_COLUMN_TAKES: &[&str] = &["html", "body"];
const ELEMENTS_THAT_DROP_FIRST_LINE_BREAK: &[&str] = &["pre", "listing", "textarea"];
const ROW_GROUP_ELEMENTS: &[&str] = &["thead", "tbody", "tfoot"];
const TABLE_CELL_ELEMENTS: &[&str] = &["td", "th"];
const COLUMN_COUNT_ATTRIBUTE: &str = "span";
const COLUMN_SPAN_ATTRIBUTE: &str = "colspan";
const ROW_SPAN_ATTRIBUTE: &str = "rowspan";
const MOST_COLUMNS: usize = 1000;
const MOST_SPANNED_ROWS: usize = 65534;
const TAB_SPACES: &str = "    ";
const LINE_BREAK: char = '\n';
const CARRIAGE_RETURN: char = '\r';
const TAB: char = '\t';
const SPACE: char = ' ';
const NON_BREAKING_SPACE: char = '\u{a0}';
const LINK_ELEMENT: &str = "a";
const LINK_TARGET_ATTRIBUTE: &str = "href";
const ANCHOR_NAME_ATTRIBUTE: &str = "id";
const OLD_ANCHOR_NAME_ATTRIBUTE: &str = "name";
const LINE_BREAK_ELEMENT: &str = "br";
const PICTURE_ELEMENTS: &[&str] = &["img", "image"];
const DESCRIPTION_ATTRIBUTE: &str = "alt";
const LIST_OWNERS: &[&str] = &["ol", "ul", "menu"];
const NUMBERED_LIST: &str = "ol";
const LIST_ITEM: &str = "li";
const START_ATTRIBUTE: &str = "start";
const REVERSED_ATTRIBUTE: &str = "reversed";
const VALUE_ATTRIBUTE: &str = "value";
const COUNTING_UP: i64 = 1;
const COUNTING_DOWN: i64 = -1;
const FIRST_NUMBER: i64 = 1;
const DECIMAL_RADIX: u32 = 10;
const PERCENT: f32 = 100.0;
const PSEUDO_ELEMENT_NAME: &str = "";
const COUNTER_VALUE_WITHOUT_RESET: i64 = 0;

const STYLESHEET_RELATION: &str = "stylesheet";
const ALTERNATE_RELATION: &str = "alternate";

pub(crate) trait BookFiles {
    fn chapter_href(&self) -> &str;
    fn stylesheet(&self, referrer_href: &str, url: &str) -> Option<Stylesheet>;
    fn picture(&self, referrer_href: &str, href: &str) -> Option<PictureFile>;
    fn font(&self, referrer_href: &str, href: &str) -> Option<FontHref>;
    fn index_of_font_list(&self, font_list: FontList) -> Option<FontListIndex>;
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

struct ListNumbering {
    next: i64,
    step: i64,
}

struct Counter {
    name: String,
    value: i64,
    owner: NodeId,
}

struct VisitedText {
    characters: Range<CharacterCount>,
    anchors: Range<usize>,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
enum RowGroupKind {
    Head,
    #[default]
    Body,
    Foot,
}

#[derive(Default)]
struct VisitedRowGroup {
    kind: RowGroupKind,
    group: RowGroup,
    texts: Vec<VisitedText>,
}

struct TableParts {
    head: Option<NodeId>,
    foot: Option<NodeId>,
    captions: Vec<VisitedText>,
    column_groups: Vec<ColumnGroup>,
    row_groups: Vec<VisitedRowGroup>,
}

struct OpenBlock {
    style: BlockStyle,
    lines_style: BlockStyle,
    blocks: Vec<Block>,
    inlines: Vec<Inline>,
    open_runs: Vec<DirectedRun>,
    runs_started_in_lines: usize,
    drops_first_line_break: bool,
    starts_after_space: bool,
    inline_block_width: Length,
    decorated_run: Option<DecoratedRunIndex>,
}

struct AskedPaintedPictures {
    asked: Vec<css::PaintedPicture>,
    index: Option<PaintedPicturesIndex>,
}

struct ContentBuilder<'a> {
    tree: &'a Tree,
    language: Option<LanguageTag>,
    files: &'a dyn BookFiles,
    styles: Styles,
    element_styles: HashMap<NodeId, Rc<Style>>,
    chapter: OpenBlock,
    open_blocks: Vec<OpenBlock>,
    list_numberings: HashMap<NodeId, ListNumbering>,
    open_link: Option<LinkIndex>,
    links: Vec<LinkTarget>,
    decorated_runs: Vec<DecoratedRun>,
    painted_pictures: Vec<Vec<PaintedPicture>>,
    asked_painted_pictures: Vec<AskedPaintedPictures>,
    typefaces: Vec<(FontFamilies, Typeface)>,
    code_letters: LettersByTypeface,
    characters: CharacterCount,
    anchors: Vec<Anchor>,
    anchors_waiting_for_content: Vec<AnchorName>,
    elements_waiting_for_first_letter: Vec<NodeId>,
    counters: Vec<Counter>,
    quote_depth: usize,
}

pub(crate) fn read_chapter(
    tree: &Tree,
    book_language: Option<LanguageTag>,
    files: &dyn BookFiles,
    default_style: DefaultStyle,
) -> Chapter {
    let mut styles = Styles::with(default_style);
    add_stylesheets(tree, tree.root(), &mut styles, files);
    let mut builder = ContentBuilder {
        tree,
        language: chapter_language(tree).or(book_language),
        files,
        styles,
        element_styles: HashMap::new(),
        chapter: OpenBlock::with(BlockStyle::default(), BlockStyle::default()),
        open_blocks: Vec::new(),
        list_numberings: HashMap::new(),
        open_link: None,
        links: Vec::new(),
        decorated_runs: Vec::new(),
        painted_pictures: Vec::new(),
        asked_painted_pictures: Vec::new(),
        typefaces: Vec::new(),
        code_letters: LettersByTypeface::default(),
        characters: CharacterCount(0),
        anchors: Vec::new(),
        anchors_waiting_for_content: Vec::new(),
        elements_waiting_for_first_letter: Vec::new(),
        counters: Vec::new(),
        quote_depth: 0,
    };
    builder.visit(tree.root());
    let chapter_block = builder.closed_open_block();
    builder.add_waiting_anchors_at(builder.characters);
    let mut blocks = chapter_block.into_blocks();
    set_code_apart_from_paragraphs(&mut blocks, &builder.code_letters);
    Chapter {
        language: builder.language,
        blocks,
        anchors: builder.anchors,
        links: builder.links,
        decorated_runs: builder.decorated_runs,
        painted_pictures: builder.painted_pictures,
        usual_code_typeface: builder.code_letters.usual_typeface(),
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

impl TableParts {
    fn kind_of(&self, element: NodeId) -> RowGroupKind {
        if self.head == Some(element) {
            RowGroupKind::Head
        } else if self.foot == Some(element) {
            RowGroupKind::Foot
        } else {
            RowGroupKind::Body
        }
    }

    fn sort_row_groups_as_shown(&mut self) {
        self.row_groups.sort_by_key(|visited| visited.kind);
    }

    fn texts(&self) -> impl Iterator<Item = &VisitedText> {
        let rows = self.row_groups.iter().flat_map(|visited| &visited.texts);
        self.captions.iter().chain(rows)
    }

    fn into_table(self, border_model: BorderModel) -> Table {
        let mut table = Table {
            border_model,
            column_groups: self.column_groups,
            ..Table::default()
        };
        table
            .column_groups
            .retain(|group| !group.columns.is_empty());
        for visited in self.row_groups {
            if visited.group.rows.is_empty() {
                continue;
            }
            match visited.kind {
                RowGroupKind::Head => table.head = Some(visited.group),
                RowGroupKind::Body => table.bodies.push(visited.group),
                RowGroupKind::Foot => table.foot = Some(visited.group),
            }
        }
        table
    }
}

impl OpenBlock {
    fn with(style: BlockStyle, lines_style: BlockStyle) -> OpenBlock {
        OpenBlock {
            style,
            lines_style,
            blocks: Vec::new(),
            inlines: Vec::new(),
            open_runs: Vec::new(),
            runs_started_in_lines: 0,
            drops_first_line_break: false,
            starts_after_space: true,
            inline_block_width: Length::Auto,
            decorated_run: None,
        }
    }

    fn push(&mut self, inline: Inline) {
        if matches!(inline, Inline::Floated(_)) {
            self.inlines.push(inline);
            return;
        }
        let starting = &self.open_runs[self.runs_started_in_lines..];
        self.inlines
            .extend(starting.iter().copied().map(Inline::RunStart));
        self.runs_started_in_lines = self.open_runs.len();
        match (self.inlines.last_mut(), inline) {
            (Some(Inline::Text(last)), Inline::Text(span)) if looks_same(last, &span) => {
                last.text.push_str(&span.text);
            }
            (_, inline) => self.inlines.push(inline),
        }
    }

    fn push_floated(&mut self, block: Block, style: &Style, side: TextSide) {
        self.push(floated(block, style, side, self.inline_block_width));
    }

    fn does_text_end_with_space(&self) -> bool {
        let last = self.inlines.iter().rev().find_map(|inline| match inline {
            Inline::Text(span) | Inline::AddedText(span) => {
                Some(span.text.ends_with([SPACE, LINE_BREAK]))
            }
            Inline::Picture(_) | Inline::EmptyBlock(_) => Some(false),
            Inline::Marker(_) | Inline::LineBreak => Some(true),
            Inline::Floated(block) => does_end_with_text(block).then_some(false),
            Inline::RunStart(_) | Inline::RunEnd(_) => None,
        });
        last.unwrap_or(self.starts_after_space)
    }

    fn end_runs_down_to(&mut self, remaining: usize) {
        let ending = self.open_runs.get(remaining..self.runs_started_in_lines);
        self.inlines.extend(
            ending
                .unwrap_or_default()
                .iter()
                .rev()
                .copied()
                .map(Inline::RunEnd),
        );
        self.runs_started_in_lines = self.runs_started_in_lines.min(remaining);
    }

    fn into_inside(self) -> Inside {
        if self.blocks.is_empty() && !self.inlines.is_empty() {
            Inside::Lines(self.inlines)
        } else {
            Inside::Blocks(self.into_blocks())
        }
    }

    fn into_blocks(mut self) -> Vec<Block> {
        if !self.inlines.is_empty() {
            self.blocks.push(Block {
                style: self.lines_style,
                inside: Inside::Lines(self.inlines),
            });
        }
        self.blocks.shrink_to_fit();
        self.blocks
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
                let counters_outside = self.enter_counter_scope(id, &style);
                let link_outside = self.open_link_of(id, name);
                match floated_side_of(&style, name) {
                    Some(side) => self.visit_apart(|builder| {
                        builder.visit_floated(id, &style, name, side);
                    }),
                    None => self.visit_in_flow(id, &style, name),
                }
                self.counters.truncate(counters_outside);
                if let Some(link_outside) = link_outside {
                    self.open_link = link_outside;
                }
            }
        }
    }

    fn visit_in_flow(&mut self, id: NodeId, style: &Style, name: &str) {
        match (name, style.display) {
            ("img", _) => self.visit_picture(id, "src", style, name),
            ("image", _) => self.visit_picture(id, "href", style, name),
            (LINE_BREAK_ELEMENT, _) => self.visit_line_break(),
            ("table", Display::Block) => self.visit_table(id, style, name),
            (_, Display::ListItem) => self.visit_list_item(id, style, name),
            (_, Display::Block | Display::TableHeaderGroup | Display::TableFooterGroup) => {
                self.visit_block(id, style, name)
            }
            (_, Display::InlineBlock) => self.visit_inline_block(id, style),
            (_, Display::Inline) => {
                self.visit_in_runs(style, |builder| builder.visit_inside(id, style))
            }
            (_, Display::Contents) => self.visit_inside(id, style),
        }
    }

    fn visit_apart(&mut self, visit: impl FnOnce(&mut Self)) {
        let elements_outside = std::mem::take(&mut self.elements_waiting_for_first_letter);
        visit(self);
        self.elements_waiting_for_first_letter = elements_outside;
    }

    fn visit_floated(&mut self, id: NodeId, style: &Style, name: &str, side: TextSide) {
        let is_in_line = matches!(style.display, Display::Inline | Display::InlineBlock);
        if is_in_line && !PICTURE_ELEMENTS.contains(&name) {
            return self.visit_floated_in_line(id, style, name, side);
        }
        let mut block_level = style.clone();
        if style.display != Display::ListItem {
            block_level.display = Display::Block;
        }
        let width_around = self.open_block().inline_block_width;
        self.open_blocks.push(OpenBlock {
            inline_block_width: width_around,
            ..OpenBlock::with(BlockStyle::default(), BlockStyle::default())
        });
        self.visit_in_flow(id, &block_level, name);
        let font = self.font_of(style);
        for mut block in self.closed_open_block().into_blocks() {
            if matches!(block.inside, Inside::Lines(_)) {
                block.inside = Inside::Blocks(vec![Block {
                    style: lines_style_of(style, font),
                    inside: block.inside,
                }]);
            }
            self.open_block().push_floated(block, style, side);
        }
    }

    fn visit_floated_in_line(&mut self, id: NodeId, style: &Style, name: &str, side: TextSide) {
        let starts_after_space = self.open_block().does_text_end_with_space();
        let open = OpenBlock {
            starts_after_space,
            ..self.new_block(style, name)
        };
        self.open_blocks.push(open);
        self.visit_in_box(id, style);
        let characters_with_spaces = self.characters;
        let visited = self.closed_open_block();
        let block = Block {
            style: visited.style,
            inside: visited.into_inside(),
        };
        let has_space_after_text =
            self.characters < characters_with_spaces && does_end_with_text(&block);
        self.open_block().push_floated(block, style, side);
        if has_space_after_text && starts_after_space {
            let style = self.text_style(id);
            self.push_collapsed_text(&SPACE.to_string(), &style);
        }
    }

    fn visit_in_box(&mut self, id: NodeId, style: &Style) {
        let elements_outside = self.elements_waiting_for_first_letter.len();
        self.elements_waiting_for_first_letter.push(id);
        self.visit_inside(id, style);
        self.elements_waiting_for_first_letter
            .truncate(elements_outside);
    }

    fn style_of(&mut self, id: NodeId) -> Rc<Style> {
        if let Some(style) = self.element_styles.get(&id) {
            return Rc::clone(style);
        }
        let element = TreeElement {
            tree: self.tree,
            id,
        };
        let parent_style = element
            .parent()
            .map(|parent| self.style_of(parent.id))
            .unwrap_or_default();
        let style = Rc::new(self.styles.style_of(&element, &parent_style));
        self.element_styles.insert(id, Rc::clone(&style));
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

    fn open_link_of(&mut self, id: NodeId, element_name: &str) -> Option<Option<LinkIndex>> {
        if element_name != LINK_ELEMENT {
            return None;
        }
        let files = self.files;
        let target = self
            .tree
            .attribute(id, LINK_TARGET_ATTRIBUTE)
            .map(|href| files.link_target(href))?;
        let link = LinkIndex(self.links.len());
        self.links.push(target);
        Some(self.open_link.replace(link))
    }

    fn visit_children(&mut self, id: NodeId) {
        for child in &self.tree.node(id).children {
            self.visit(*child);
        }
    }

    fn visit_inside(&mut self, id: NodeId, style: &Style) {
        self.add_pseudo_element(id, style, PseudoElement::Before);
        self.visit_children(id);
        self.add_pseudo_element(id, style, PseudoElement::After);
    }

    fn visit_in_runs(&mut self, style: &Style, visit: impl FnOnce(&mut Self)) {
        self.visit_in(inline_runs(style, style.direction), |builder| {
            builder.visit_in_decorated_run(style, visit);
        });
    }

    fn visit_in_decorated_run(&mut self, style: &Style, visit: impl FnOnce(&mut Self)) {
        let outer = self.open_block().decorated_run;
        let decoration = self.decoration_of(style);
        let font = self.font_of(style);
        let Some(run) = decorated_run_of(style, font, decoration, outer) else {
            return visit(self);
        };
        self.open_decorated_run(run);
        visit(self);
        self.open_block().decorated_run = self.innermost_decorated_run().and_then(|run| run.outer);
    }

    fn open_decorated_run(&mut self, run: DecoratedRun) {
        let index = DecoratedRunIndex(self.decorated_runs.len());
        self.decorated_runs.push(run);
        self.open_block().decorated_run = Some(index);
    }

    fn innermost_decorated_run(&mut self) -> Option<DecoratedRun> {
        let DecoratedRunIndex(index) = self.open_block().decorated_run?;
        self.decorated_runs.get(index).copied()
    }

    fn go_on_after_block(&mut self, cut_run: Option<DecoratedRunIndex>) {
        let Some(DecoratedRunIndex(index)) = cut_run else {
            return;
        };
        let whole = self.decorated_runs[index];
        self.decorated_runs[index] = whole.without_end();
        self.go_on_after_block(whole.outer);
        let outer = self.open_block().decorated_run;
        self.open_decorated_run(DecoratedRun {
            outer,
            ..whole.without_start()
        });
    }

    fn visit_in(&mut self, runs: Vec<DirectedRun>, visit: impl FnOnce(&mut Self)) {
        let open = self.open_block();
        let runs_outside = open.open_runs.len();
        open.open_runs.extend(runs);
        visit(self);
        let open = self.open_block();
        open.end_runs_down_to(runs_outside);
        open.open_runs.truncate(runs_outside);
    }

    fn visit_inline_block(&mut self, id: NodeId, style: &Style) {
        self.elements_waiting_for_first_letter.clear();
        let decoration = self.decoration_of(style);
        if decoration.is_visible() && self.holds_only_spaces(id, style) {
            return self.visit_empty_block(id, style, decoration);
        }
        let open = self.open_block();
        let width_outside = open.inline_block_width;
        open.inline_block_width = block_width_from(style.width, width_outside);
        self.visit_in_runs(style, |builder| builder.visit_in_box(id, style));
        self.open_block().inline_block_width = width_outside;
    }

    fn visit_empty_block(&mut self, id: NodeId, style: &Style, decoration: Decoration) {
        let lines_style = lines_style_of(style, self.font_of(style));
        self.open_blocks
            .push(OpenBlock::with(BlockStyle::default(), lines_style));
        self.visit_apart(|builder| builder.visit_inside(id, style));
        let spaces = self
            .closed_open_block()
            .into_blocks()
            .iter()
            .flat_map(spans_in)
            .cloned()
            .reduce(|mut spaces, span| {
                spaces.text.push_str(&span.text);
                spaces
            });
        self.push_empty_block(style, decoration, spaces);
    }

    fn push_empty_block(&mut self, style: &Style, decoration: Decoration, spaces: Option<Span>) {
        let font = self.font_of(style);
        let open = self.open_block();
        let block = EmptyBlock {
            style: PictureStyle {
                text_direction: text_direction_from(style.direction),
                ..picture_style_of(style, font, decoration, open.inline_block_width)
            },
            spaces,
            decorated_run: open.decorated_run,
        };
        self.visit_in(inline_runs(style, style.direction), |builder| {
            builder
                .open_block()
                .push(Inline::EmptyBlock(Box::new(block)));
        });
    }

    fn holds_only_spaces(&mut self, id: NodeId, style: &Style) -> bool {
        let tree = self.tree;
        let element = TreeElement { tree, id };
        let adds_text = [PseudoElement::Before, PseudoElement::After]
            .into_iter()
            .filter_map(|pseudo_element| {
                self.styles
                    .pseudo_element_style_of(&element, pseudo_element, style)
            })
            .any(|added| !adds_nothing(&added));
        if adds_text {
            return false;
        }
        for child in &tree.node(id).children {
            match &tree.node(*child).kind {
                NodeKind::Text(text) => {
                    let is_space = |character: char| {
                        character.is_ascii_whitespace() || character == NON_BREAKING_SPACE
                    };
                    if !text.chars().all(is_space) {
                        return false;
                    }
                }
                NodeKind::Element { name, .. } => {
                    let name = name.as_str();
                    if ELEMENTS_WITH_NO_CONTENT.contains(&name) {
                        continue;
                    }
                    let style = self.style_of(*child);
                    if !style.is_displayed {
                        continue;
                    }
                    let shows_something = PICTURE_ELEMENTS.contains(&name)
                        || name == LINE_BREAK_ELEMENT
                        || name == LINK_ELEMENT
                        || style.display == Display::ListItem
                        || is_decorated(&style);
                    if shows_something || !self.holds_only_spaces(*child, &style) {
                        return false;
                    }
                }
            }
        }
        true
    }

    fn decoration_of(&mut self, style: &Style) -> Decoration {
        if !style.is_visible {
            return Decoration::default();
        }
        Decoration {
            border: border_of(style),
            has_ground: style.has_background_colour,
            painted_pictures: self.painted_pictures_of(style),
        }
    }

    fn painted_pictures_of(&mut self, style: &Style) -> Option<PaintedPicturesIndex> {
        let asked = style.painted_pictures();
        if asked.is_empty() {
            return None;
        }
        let known = self
            .asked_painted_pictures
            .iter()
            .find(|known| known.asked == asked);
        if let Some(known) = known {
            return known.index;
        }
        let pictures: Vec<PaintedPicture> = asked
            .iter()
            .filter_map(|picture| {
                let file = self.picture_at(&picture.url)?;
                Some(painted_picture_from(picture, file))
            })
            .collect();
        let index =
            (!pictures.is_empty()).then_some(PaintedPicturesIndex(self.painted_pictures.len()));
        if index.is_some() {
            self.painted_pictures.push(pictures);
        }
        self.asked_painted_pictures
            .push(AskedPaintedPictures { asked, index });
        index
    }

    fn picture_at(&self, url: &Url) -> Option<PictureFile> {
        self.files.picture(self.referrer_href(url), &url.href)
    }

    fn referrer_href<'a>(&'a self, url: &'a Url) -> &'a str {
        match &url.referrer {
            Referrer::Document => self.files.chapter_href(),
            Referrer::Stylesheet(href) => href,
        }
    }

    fn font_of(&mut self, style: &Style) -> Font {
        Font {
            size: size_from(style.font_size),
            weight: FontWeight(style.weight),
            is_italic: style.is_italic,
            typeface: self.typeface_of(&style.font_families),
        }
    }

    fn typeface_of(&mut self, families: &FontFamilies) -> Typeface {
        let known = self.typefaces.iter().find(|(known, _)| known == families);
        if let Some((_, typeface)) = known {
            return *typeface;
        }
        let last = match families.generic {
            None | Some(GenericFamily::Proportional) => FontSetting::Reading,
            Some(GenericFamily::Monospace) => FontSetting::Code,
        };
        let typeface = match families.names.is_empty() {
            true => Typeface::FromSettings(last),
            false => {
                let font_list = FontList {
                    families: families
                        .names
                        .iter()
                        .map(|name| self.font_family_named(name))
                        .collect(),
                    last,
                };
                self.files
                    .index_of_font_list(font_list)
                    .map_or(Typeface::FromSettings(last), Typeface::Listed)
            }
        };
        self.typefaces.push((families.clone(), typeface));
        typeface
    }

    fn font_family_named(&self, name: &str) -> FontFamily {
        let lowercase = name.to_lowercase();
        let mut faces: Vec<FontFace> = Vec::new();
        for face in self.styles.font_faces() {
            if face.family.to_lowercase() != lowercase {
                continue;
            }
            let face = FontFace {
                files: face
                    .files
                    .iter()
                    .filter_map(|url| self.files.font(self.referrer_href(url), &url.href))
                    .collect(),
                weight: FontWeight(face.weight),
                is_italic: face.is_italic,
                characters: face.characters.clone().map(CharacterRanges),
            };
            if !face.files.is_empty() && !faces.contains(&face) {
                faces.push(face);
            }
        }
        match faces.is_empty() {
            true => FontFamily::Named(name.to_string()),
            false => FontFamily::Brought {
                name: name.to_string(),
                faces,
            },
        }
    }

    fn add_pseudo_element(&mut self, id: NodeId, style: &Style, pseudo_element: PseudoElement) {
        let element = TreeElement {
            tree: self.tree,
            id,
        };
        let Some(added_style) =
            self.styles
                .pseudo_element_style_of(&element, pseudo_element, style)
        else {
            return;
        };
        self.apply_counter_changes(id, &added_style);
        let text = self.added_text_of(id, &added_style);
        if let Some(side) = floated_side_of(&added_style, PSEUDO_ELEMENT_NAME) {
            self.visit_apart(|builder| {
                let block = builder.added_block(&text, &added_style);
                builder.open_block().push_floated(block, &added_style, side);
            });
            return;
        }
        match added_style.display {
            Display::Block
            | Display::ListItem
            | Display::TableHeaderGroup
            | Display::TableFooterGroup => {
                self.close_lines();
                let block = self.added_block(&text, &added_style);
                self.add_block(block);
            }
            Display::InlineBlock if text.is_empty() => {
                let decoration = self.decoration_of(&added_style);
                if decoration.is_visible() {
                    self.push_empty_block(&added_style, decoration, None);
                }
            }
            Display::Inline | Display::InlineBlock => {
                self.visit_in_runs(&added_style, |builder| {
                    builder.add_added_text(&text, &added_style)
                });
            }
            Display::Contents => self.add_added_text(&text, &added_style),
        }
    }

    fn added_block(&mut self, text: &str, style: &Style) -> Block {
        let open = self.new_block(style, PSEUDO_ELEMENT_NAME);
        self.open_blocks.push(open);
        self.add_added_text(text, style);
        let visited = self.closed_open_block();
        Block {
            style: visited.style,
            inside: visited.into_inside(),
        }
    }

    fn added_text_of(&mut self, id: NodeId, style: &Style) -> String {
        let mut text = String::new();
        for item in style.content.iter().flatten() {
            match item {
                ContentItem::Text(words) => text.push_str(words),
                ContentItem::Counter {
                    name,
                    style: counter_style,
                } => {
                    let value = self.counter_value(id, name);
                    text.push_str(&representation_in(*counter_style, value, style.direction));
                }
                ContentItem::Counters {
                    name,
                    separator,
                    style: counter_style,
                } => {
                    self.counter_value(id, name);
                    let values: Vec<String> = self
                        .counters
                        .iter()
                        .filter(|counter| counter.name == *name)
                        .map(|counter| {
                            representation_in(*counter_style, counter.value, style.direction)
                        })
                        .collect();
                    text.push_str(&values.join(separator));
                }
                ContentItem::Attribute(name) => {
                    text.push_str(self.tree.attribute(id, name).unwrap_or_default());
                }
                ContentItem::OpenQuote => {
                    if let Some(pair) = quote_pair_at(style.quote_pairs(), self.quote_depth) {
                        text.push_str(&pair.open);
                    }
                    self.quote_depth += 1;
                }
                ContentItem::CloseQuote => {
                    if let Some(depth) = self.quote_depth.checked_sub(1) {
                        self.quote_depth = depth;
                        if let Some(pair) = quote_pair_at(style.quote_pairs(), depth) {
                            text.push_str(&pair.close);
                        }
                    }
                }
                ContentItem::NoOpenQuote => self.quote_depth += 1,
                ContentItem::NoCloseQuote => {
                    self.quote_depth = self.quote_depth.saturating_sub(1);
                }
            }
        }
        text
    }

    fn add_added_text(&mut self, text: &str, style: &Style) {
        if !style.is_visible {
            return;
        }
        match style.white_space {
            cascade::WhiteSpace::Kept => {
                let kept = text.replace(TAB, TAB_SPACES).replace(CARRIAGE_RETURN, "");
                for (index, line) in kept.split(LINE_BREAK).enumerate() {
                    if index > 0 {
                        self.visit_line_break();
                    }
                    self.push_added_text(line, style);
                }
            }
            cascade::WhiteSpace::Collapsed => {
                let collapsed = self.collapsed(text);
                self.push_added_text(&collapsed, style);
            }
            cascade::WhiteSpace::LineBreaksKept => {
                for (index, line) in text.split(LINE_BREAK).enumerate() {
                    if index > 0 {
                        self.visit_line_break();
                    }
                    let collapsed = self.collapsed(line);
                    self.push_added_text(&collapsed, style);
                }
            }
        }
    }

    fn push_added_text(&mut self, text: &str, style: &Style) {
        if text.is_empty() {
            return;
        }
        self.push_letters(text, style, None, Inline::AddedText);
    }

    fn enter_counter_scope(&mut self, id: NodeId, style: &Style) -> usize {
        let owner = self.tree.node(id).parent.unwrap_or(id);
        self.apply_counter_changes(owner, style);
        self.counters.len()
    }

    fn apply_counter_changes(&mut self, owner: NodeId, style: &Style) {
        for reset in &style.counter_reset {
            self.reset_counter(owner, &reset.name, reset.value);
        }
        for increment in &style.counter_increment {
            let innermost = self
                .counters
                .iter_mut()
                .rev()
                .find(|counter| counter.name == increment.name);
            match innermost {
                Some(counter) => counter.value = counter.value.saturating_add(increment.value),
                None => self.reset_counter(
                    owner,
                    &increment.name,
                    COUNTER_VALUE_WITHOUT_RESET.saturating_add(increment.value),
                ),
            }
        }
    }

    fn reset_counter(&mut self, owner: NodeId, name: &str, value: i64) {
        let same_owner_counter = self
            .counters
            .iter_mut()
            .rev()
            .take_while(|counter| counter.owner == owner)
            .find(|counter| counter.name == name);
        match same_owner_counter {
            Some(counter) => counter.value = value,
            None => self.counters.push(Counter {
                name: name.to_string(),
                value,
                owner,
            }),
        }
    }

    fn counter_value(&mut self, owner: NodeId, name: &str) -> i64 {
        let innermost = self
            .counters
            .iter()
            .rev()
            .find(|counter| counter.name == name);
        match innermost {
            Some(counter) => counter.value,
            None => {
                self.reset_counter(owner, name, COUNTER_VALUE_WITHOUT_RESET);
                COUNTER_VALUE_WITHOUT_RESET
            }
        }
    }

    fn open_block(&mut self) -> &mut OpenBlock {
        self.open_blocks.last_mut().unwrap_or(&mut self.chapter)
    }

    fn new_block(&mut self, style: &Style, name: &str) -> OpenBlock {
        let decoration = self.decoration_of(style);
        let font = self.font_of(style);
        let block_style = block_style_of(
            style,
            font,
            decoration,
            name,
            self.open_block().inline_block_width,
        );
        let is_narrowed_frame = block_style.decoration.is_visible()
            && (block_style.width != Length::Auto || block_style.max_width.is_some());
        let block_style = match is_narrowed_frame {
            true => self.style_beside_free_room(style, name),
            false => block_style,
        };
        OpenBlock {
            open_runs: block_line_runs(style),
            ..OpenBlock::with(block_style, lines_style_of(style, font))
        }
    }

    fn style_beside_free_room(&mut self, style: &Style, name: &str) -> BlockStyle {
        let decoration = self.decoration_of(style);
        let font = self.font_of(style);
        let open = self.open_block();
        let containing_direction = open.style.text_direction;
        let mut block_style =
            block_style_of(style, font, decoration, name, open.inline_block_width);
        let margin = &mut block_style.margin;
        let has_auto_side = margin.left == Length::Auto || margin.right == Length::Auto;
        if containing_direction == TextDirection::RightToLeft && !has_auto_side {
            margin.left = Length::Auto;
        }
        block_style
    }

    fn add_block(&mut self, block: Block) {
        self.close_lines();
        self.open_block().blocks.push(block);
    }

    fn close_lines(&mut self) {
        let inlines = self.trimmed_open_inlines();
        if inlines.is_empty() {
            return;
        }
        let open = self.open_block();
        open.blocks.push(Block {
            style: open.lines_style,
            inside: Inside::Lines(inlines),
        });
        let cut_run = open.decorated_run.take();
        self.go_on_after_block(cut_run);
    }

    fn trimmed_open_inlines(&mut self) -> Vec<Inline> {
        self.open_block().end_runs_down_to(0);
        self.trim_spaces_at_end();
        let mut inlines = std::mem::take(&mut self.open_block().inlines);
        inlines.shrink_to_fit();
        inlines
    }

    fn trim_spaces_at_end(&mut self) {
        let open = self.open_block();
        if open.lines_style.white_space == WhiteSpace::Collapsed {
            let trimmed = trim_spaces_at_end_of(&mut open.inlines);
            self.characters.0 -= trimmed.0;
        }
    }

    fn closed_open_block(&mut self) -> OpenBlock {
        let inlines = self.trimmed_open_inlines();
        let mut open = match self.open_blocks.pop() {
            Some(open) => open,
            None => std::mem::replace(
                &mut self.chapter,
                OpenBlock::with(BlockStyle::default(), BlockStyle::default()),
            ),
        };
        open.inlines = inlines;
        open
    }

    fn visited_block(&mut self, id: NodeId, style: &Style, name: &str) -> OpenBlock {
        self.close_lines();
        let mut open = self.new_block(style, name);
        open.drops_first_line_break = ELEMENTS_THAT_DROP_FIRST_LINE_BREAK.contains(&name);
        self.open_blocks.push(open);
        self.visit_in_box(id, style);
        self.closed_open_block()
    }

    fn visit_block(&mut self, id: NodeId, style: &Style, name: &str) {
        let visited = self.visited_block(id, style, name);
        let is_only_column = ELEMENTS_WHOSE_SPACE_COLUMN_TAKES.contains(&name)
            && !visited.style.decoration.is_visible()
            && visited.style.height == Length::Auto;
        if is_only_column {
            for block in visited.into_blocks() {
                self.add_block(block);
            }
            return;
        }
        let block = Block {
            style: visited.style,
            inside: visited.into_inside(),
        };
        self.add_block(block);
    }

    fn visit_line_break(&mut self) {
        self.elements_waiting_for_first_letter.clear();
        self.trim_spaces_at_end();
        self.open_block().push(Inline::LineBreak);
    }

    fn visit_list_item(&mut self, id: NodeId, style: &Style, name: &str) {
        let number = self.ordinal_value_of(id, name);
        let marker = self.marker_of(style, number);
        let (outside_marker, inside_marker) = match style.list_style_position {
            ListStylePosition::Outside => (marker, None),
            ListStylePosition::Inside => (None, marker),
        };
        self.close_lines();
        let open = self.new_block(style, name);
        self.open_blocks.push(open);
        if let Some(marker) = inside_marker {
            let run = DirectedRun::Isolated(text_direction_from(style.direction));
            self.visit_in(vec![run], |builder| {
                builder.open_block().push(Inline::Marker(marker))
            });
        }
        self.visit_in_box(id, style);
        let visited = self.closed_open_block();
        let block = Block {
            style: visited.style,
            inside: Inside::ListItem(ListItem {
                outside_marker,
                blocks: visited.into_blocks(),
            }),
        };
        self.add_block(block);
    }

    fn ordinal_value_of(&mut self, item: NodeId, name: &str) -> i64 {
        let owner = self.list_owner_of(item);
        if !self.list_numberings.contains_key(&owner) {
            let numbering = self.numbering_of(owner);
            self.list_numberings.insert(owner, numbering);
        }
        let value = match name {
            LIST_ITEM => self
                .tree
                .attribute(item, VALUE_ATTRIBUTE)
                .and_then(integer_in),
            _ => None,
        };
        let Some(numbering) = self.list_numberings.get_mut(&owner) else {
            return FIRST_NUMBER;
        };
        let number = value.unwrap_or(numbering.next);
        numbering.next = number.saturating_add(numbering.step);
        number
    }

    fn list_owner_of(&self, item: NodeId) -> NodeId {
        let tree = self.tree;
        let parent = tree.node(item).parent;
        let mut ancestor = parent;
        while let Some(id) = ancestor {
            if tree
                .name(id)
                .is_some_and(|name| LIST_OWNERS.contains(&name))
            {
                return id;
            }
            ancestor = tree.node(id).parent;
        }
        parent.unwrap_or(item)
    }

    fn numbering_of(&mut self, owner: NodeId) -> ListNumbering {
        let tree = self.tree;
        if tree.name(owner) != Some(NUMBERED_LIST) {
            return ListNumbering {
                next: FIRST_NUMBER,
                step: COUNTING_UP,
            };
        }
        let start = tree.attribute(owner, START_ATTRIBUTE).and_then(integer_in);
        let is_reversed = tree.attribute(owner, REVERSED_ATTRIBUTE).is_some();
        let next = match (start, is_reversed) {
            (Some(start), _) => start,
            (None, true) => self.owned_item_count(owner),
            (None, false) => FIRST_NUMBER,
        };
        ListNumbering {
            next,
            step: if is_reversed {
                COUNTING_DOWN
            } else {
                COUNTING_UP
            },
        }
    }

    fn owned_item_count(&mut self, owner: NodeId) -> i64 {
        let tree = self.tree;
        let mut count = 0;
        let mut waiting = tree.node(owner).children.clone();
        while let Some(id) = waiting.pop() {
            let Some(name) = tree.name(id) else {
                continue;
            };
            if ELEMENTS_WITH_NO_CONTENT.contains(&name) {
                continue;
            }
            let style = self.style_of(id);
            if !style.is_displayed {
                continue;
            }
            if style.display == Display::ListItem {
                count += 1;
            }
            if !LIST_OWNERS.contains(&name) {
                waiting.extend(tree.node(id).children.iter().copied());
            }
        }
        count
    }

    fn marker_of(&mut self, style: &Style, number: i64) -> Option<Marker> {
        if !style.is_visible {
            return None;
        }
        let picture = style
            .list_style_image
            .as_ref()
            .and_then(|url| self.picture_at(url));
        if let Some(file) = picture {
            return Some(Marker::Picture(file));
        }
        let counter_style = style.list_style_type?;
        Some(Marker::Text(span_in(
            style,
            self.font_of(style),
            counter_style.marker_text(number, style.direction),
            None,
        )))
    }

    fn visit_table(&mut self, id: NodeId, style: &Style, name: &str) {
        self.elements_waiting_for_first_letter.clear();
        self.close_lines();
        self.add_waiting_anchors_at(self.characters);
        let table_start = self.characters;
        let mut parts = TableParts {
            head: self.first_child_displayed_as(Display::TableHeaderGroup, id),
            foot: self.first_child_displayed_as(Display::TableFooterGroup, id),
            captions: Vec::new(),
            column_groups: vec![ColumnGroup::default()],
            row_groups: vec![VisitedRowGroup::default()],
        };
        self.collect_table_parts(id, &mut parts);
        parts.sort_row_groups_as_shown();
        self.move_anchors_with(parts.texts(), table_start);
        let table = parts.into_table(border_model_of(style));
        if table.cells().next().is_some() {
            let style = self.style_beside_free_room(style, name);
            self.add_block(Block {
                style,
                inside: Inside::Table(table),
            });
        }
    }

    fn first_child_displayed_as(&mut self, display: Display, id: NodeId) -> Option<NodeId> {
        let tree = self.tree;
        tree.node(id).children.iter().copied().find(|child| {
            tree.name(*child).is_some() && {
                let style = self.style_of(*child);
                style.is_displayed && style.display == display
            }
        })
    }

    fn move_anchors_with<'a>(
        &mut self,
        texts: impl Iterator<Item = &'a VisitedText>,
        start: CharacterCount,
    ) {
        let mut shown_start = start;
        for text in texts {
            for anchor in &mut self.anchors[text.anchors.clone()] {
                let distance_in_text =
                    anchor.distance_from_chapter_start.0 - text.characters.start.0;
                anchor.distance_from_chapter_start = shown_start + CharacterCount(distance_in_text);
            }
            shown_start += CharacterCount(text.characters.end.0 - text.characters.start.0);
        }
    }

    fn visit_text_with<Visited>(
        &mut self,
        visit: impl FnOnce(&mut Self) -> Visited,
    ) -> (Visited, VisitedText) {
        let first_character = self.characters;
        let first_anchor = self.anchors.len();
        let visited = visit(self);
        self.add_waiting_anchors_at(self.characters);
        let text = VisitedText {
            characters: first_character..self.characters,
            anchors: first_anchor..self.anchors.len(),
        };
        (visited, text)
    }

    fn collect_table_parts(&mut self, id: NodeId, parts: &mut TableParts) {
        for child in &self.tree.node(id).children {
            let Some(name) = self.tree.name(*child) else {
                continue;
            };
            if name == "caption" {
                let ((), text) = self.visit_text_with(|builder| {
                    builder.visit(*child);
                    builder.close_lines();
                });
                parts.captions.push(text);
                continue;
            }
            self.note_anchors_of(*child, name);
            let style = self.style_of(*child);
            if !style.is_displayed {
                continue;
            }
            let counters_outside = self.enter_counter_scope(*child, &style);
            let decoration = self.decoration_of(&style);
            let kind = parts.kind_of(*child);
            let is_row_group = ROW_GROUP_ELEMENTS.contains(&name) || kind != RowGroupKind::Body;
            if is_row_group {
                parts.row_groups.push(VisitedRowGroup {
                    kind,
                    group: RowGroup {
                        decoration: match name {
                            "tr" => Decoration::default(),
                            _ => decoration,
                        },
                        rows: Vec::new(),
                    },
                    texts: Vec::new(),
                });
            }
            match name {
                "tr" => {
                    let (cells, text) =
                        self.visit_text_with(|builder| builder.visited_cells(*child));
                    if let Some(visited) = parts.row_groups.last_mut() {
                        visited.group.rows.push(TableRow {
                            decoration,
                            break_inside: break_inside_from(style.break_inside),
                            cells,
                        });
                        visited.texts.push(text);
                    }
                }
                "col" => {
                    let columns = self.columns_with(decoration, *child);
                    if let Some(group) = parts.column_groups.last_mut() {
                        group.columns.extend(columns);
                    }
                }
                "colgroup" => {
                    parts.column_groups.push(ColumnGroup {
                        decoration,
                        columns: Vec::new(),
                    });
                    self.collect_table_parts(*child, parts);
                    if let Some(group) = parts.column_groups.last_mut()
                        && group.columns.is_empty()
                    {
                        group.columns = self.columns_with(Decoration::default(), *child);
                    }
                    parts.column_groups.push(ColumnGroup::default());
                }
                _ => self.collect_table_parts(*child, parts),
            }
            if is_row_group {
                parts.row_groups.push(VisitedRowGroup::default());
            }
            self.counters.truncate(counters_outside);
        }
    }

    fn columns_with(&self, decoration: Decoration, id: NodeId) -> Vec<Decoration> {
        vec![decoration; self.column_count_in(id, COLUMN_COUNT_ATTRIBUTE).get()]
    }

    fn column_count_in(&self, id: NodeId, attribute: &str) -> NonZeroUsize {
        self.count_in(id, attribute, MOST_COLUMNS)
            .and_then(NonZeroUsize::new)
            .unwrap_or(NonZeroUsize::MIN)
    }

    fn row_span_of(&self, cell: NodeId) -> RowSpan {
        self.count_in(cell, ROW_SPAN_ATTRIBUTE, MOST_SPANNED_ROWS)
            .map_or(RowSpan::default(), |count| {
                NonZeroUsize::new(count).map_or(RowSpan::ToGroupEnd, RowSpan::Rows)
            })
    }

    fn count_in(&self, id: NodeId, attribute: &str, most: usize) -> Option<usize> {
        let count = self.tree.attribute(id, attribute).and_then(integer_in)?;
        usize::try_from(count).ok().map(|count| count.min(most))
    }

    fn visited_cells(&mut self, row: NodeId) -> Vec<TableCell> {
        let mut cells = Vec::new();
        for child in &self.tree.node(row).children {
            let Some(name) = self.tree.name(*child) else {
                continue;
            };
            if !TABLE_CELL_ELEMENTS.contains(&name) {
                continue;
            }
            self.note_anchors_of(*child, name);
            let style = self.style_of(*child);
            if !style.is_displayed {
                continue;
            }
            let counters_outside = self.enter_counter_scope(*child, &style);
            let visited = self.visited_block(*child, &style, name);
            self.counters.truncate(counters_outside);
            cells.push(TableCell {
                column_span: ColumnSpan(self.column_count_in(*child, COLUMN_SPAN_ATTRIBUTE)),
                row_span: self.row_span_of(*child),
                decoration: visited.style.decoration,
                padding: visited.style.padding,
                vertical_align: cell_vertical_align_of(&style),
                break_inside: visited.style.break_inside,
                blocks: visited.into_blocks(),
            });
        }
        cells
    }

    fn text_style(&mut self, text_id: NodeId) -> Rc<Style> {
        match self.tree.node(text_id).parent {
            Some(parent) if parent != self.tree.root() => self.style_of(parent),
            _ => Rc::new(Style::default()),
        }
    }

    fn visit_picture(&mut self, id: NodeId, attribute_with_href: &str, style: &Style, name: &str) {
        if !style.is_visible {
            return;
        }
        self.elements_waiting_for_first_letter.clear();
        let file = self
            .tree
            .attribute(id, attribute_with_href)
            .and_then(|href| self.files.picture(self.files.chapter_href(), href));
        let description = match self.tree.attribute(id, DESCRIPTION_ATTRIBUTE) {
            None => Description::Absent,
            Some(description) => {
                let words = with_single_spaces(description);
                match words.is_empty() {
                    true => Description::Empty,
                    false => Description::Words(words),
                }
            }
        };
        let element = TreeElement {
            tree: self.tree,
            id,
        };
        let direction = attribute_text_direction(
            &element,
            description.words().unwrap_or_default(),
            style.direction,
        );
        let decoration = self.decoration_of(style);
        let font = self.font_of(style);
        let picture = Picture {
            file,
            description,
            style: PictureStyle {
                text_direction: text_direction_from(direction),
                ..picture_style_of(
                    style,
                    font,
                    decoration,
                    self.open_block().inline_block_width,
                )
            },
            link: self.open_link,
            decorated_run: self.open_block().decorated_run,
        };
        let is_block = picture.style.display == PictureDisplay::Block;
        if is_block {
            self.close_lines();
        }
        self.add_waiting_anchors_at(self.characters);
        self.characters += picture.length();
        if is_block {
            let style = BlockStyle {
                width: Length::Auto,
                min_width: Length::ZERO,
                max_width: None,
                height: Length::Auto,
                ..self.style_beside_free_room(style, name)
            };
            self.open_block().blocks.push(Block {
                style,
                inside: Inside::Picture(picture),
            });
        } else {
            let runs = match style.display {
                Display::Inline => inline_runs(style, direction),
                _ => Vec::new(),
            };
            self.visit_in(runs, |builder| {
                builder
                    .open_block()
                    .push(Inline::Picture(Box::new(picture)))
            });
        }
    }

    fn push_text(&mut self, id: NodeId, text: &str) {
        if self.tree.node(id).parent.is_none() {
            return;
        }
        let style = self.text_style(id);
        if !style.is_visible {
            return;
        }
        let open = self.open_block();
        let text = match std::mem::take(&mut open.drops_first_line_break) {
            true => text.strip_prefix(LINE_BREAK).unwrap_or(text),
            false => text,
        };
        match style.white_space {
            cascade::WhiteSpace::Kept => {
                let kept = text.replace(TAB, TAB_SPACES).replace(CARRIAGE_RETURN, "");
                self.push_collapsed_text(&kept, &style);
            }
            cascade::WhiteSpace::Collapsed => {
                let collapsed = self.collapsed(text);
                self.push_collapsed_text(&collapsed, &style);
            }
            cascade::WhiteSpace::LineBreaksKept => {
                for (index, line) in text.split(LINE_BREAK).enumerate() {
                    if index > 0 {
                        self.visit_line_break();
                    }
                    let collapsed = self.collapsed(line);
                    self.push_collapsed_text(&collapsed, &style);
                }
            }
        }
    }

    fn collapsed(&mut self, text: &str) -> String {
        let mut follows_space = self.open_block().does_text_end_with_space();
        let mut collapsed = String::with_capacity(text.len());
        for character in text.chars() {
            if character.is_ascii_whitespace() {
                if !follows_space {
                    collapsed.push(SPACE);
                }
                follows_space = true;
            } else {
                collapsed.push(character);
                follows_space = false;
            }
        }
        collapsed
    }

    fn push_collapsed_text(&mut self, text: &str, style: &Style) {
        if text.is_empty() {
            return;
        }
        if text.chars().any(|character| character != SPACE) {
            let spaces_before_text = text.chars().take_while(|character| *character == SPACE);
            let distance = self.characters + CharacterCount(spaces_before_text.count());
            self.add_waiting_anchors_at(distance);
        }
        self.characters += CharacterCount(text.chars().count());
        self.push_letters(text, style, self.open_link, Inline::Text);
    }

    fn push_letters(
        &mut self,
        text: &str,
        style: &Style,
        link: Option<LinkIndex>,
        inline_with: fn(Span) -> Inline,
    ) {
        let push_in = |builder: &mut Self, style: &Style, text: &str| {
            let font = builder.font_of(style);
            if style.font_families.generic == Some(GenericFamily::Monospace) {
                builder.code_letters.add(font.typeface, text);
            }
            let decorated_run = builder.open_block().decorated_run;
            let span = Span {
                decorated_run,
                ..span_in(style, font, text.to_string(), link)
            };
            builder.open_block().push(inline_with(span));
        };
        let push_plain = |builder: &mut Self, text: &str| {
            if !text.is_empty() {
                push_in(builder, style, text);
            }
        };
        let Some((letter, letter_styles)) = self.take_first_letter(text, style) else {
            return push_plain(self, text);
        };
        push_plain(self, &text[..letter.start]);
        let letter_text = &text[letter.clone()];
        let letter_style = letter_styles.last().unwrap_or(style);
        if letter_styles.iter().any(|style| style.float != Float::None) {
            let font = self.font_of(letter_style);
            let span = span_in(letter_style, font, letter_text.to_string(), link);
            self.push_first_letter(inline_with(span), &letter_styles);
        } else {
            self.visit_in_decorated_run(letter_style, |builder| {
                push_in(builder, letter_style, letter_text);
            });
        }
        push_plain(self, &text[letter.end..]);
    }

    fn take_first_letter(
        &mut self,
        text: &str,
        text_style: &Style,
    ) -> Option<(Range<usize>, Vec<Style>)> {
        if self.elements_waiting_for_first_letter.is_empty() {
            return None;
        }
        let letter = first_letter_in(text, self.language.as_ref())?;
        let mut styles: Vec<Style> = Vec::new();
        for id in std::mem::take(&mut self.elements_waiting_for_first_letter) {
            let element = TreeElement {
                tree: self.tree,
                id,
            };
            let style = self.styles.pseudo_element_style_of(
                &element,
                PseudoElement::FirstLetter,
                styles.last().unwrap_or(text_style),
            );
            styles.extend(style);
        }
        (!styles.is_empty()).then_some((letter, styles))
    }

    fn push_first_letter(&mut self, letter: Inline, styles: &[Style]) {
        let width_around = self.open_block().inline_block_width;
        let floated_sides = styles
            .iter()
            .rev()
            .filter_map(|style| Some((style, text_side_from(style.float)?)));
        let letter = floated_sides.fold(letter, |letter, (style, side)| {
            let decoration = self.decoration_of(style);
            let font = self.font_of(style);
            let block = Block {
                style: block_style_of(style, font, decoration, PSEUDO_ELEMENT_NAME, width_around),
                inside: Inside::Lines(vec![letter]),
            };
            floated(block, style, side, width_around)
        });
        self.open_block().push(letter);
    }
}

fn looks_same(span: &Span, other: &Span) -> bool {
    span.font == other.font
        && span.line_height == other.line_height
        && span.link == other.link
        && span.decorated_run == other.decorated_run
}

fn does_end_with_text(block: &Block) -> bool {
    let Inside::Lines(inlines) = &block.inside else {
        return false;
    };
    match inlines.iter().rev().find(|inline| !is_run_edge(inline)) {
        Some(Inline::Text(_)) => true,
        Some(Inline::Floated(block)) => does_end_with_text(block),
        _ => false,
    }
}

fn floated(mut block: Block, style: &Style, side: TextSide, width_around: Length) -> Inline {
    if !matches!(block.inside, Inside::Picture(_)) {
        block.style.width = width_from(style.width, width_around);
    }
    block.style.floated_at = Some(side);
    block.style.break_before = Break::Auto;
    block.style.break_after = Break::Auto;
    Inline::Floated(Box::new(block))
}

fn is_run_edge(inline: &Inline) -> bool {
    matches!(inline, Inline::RunStart(_) | Inline::RunEnd(_))
}

fn trim_spaces_at_end_of(inlines: &mut Vec<Inline>) -> CharacterCount {
    let mut trimmed = CharacterCount(0);
    while let Some(last) = inlines.iter().rposition(|inline| !is_run_edge(inline)) {
        let text = match &mut inlines[last] {
            Inline::Text(span) => {
                trimmed += spaces_at_end_of(&span.text);
                &mut span.text
            }
            Inline::AddedText(span) => &mut span.text,
            _ => break,
        };
        text.truncate(text.trim_end_matches(SPACE).len());
        if !text.is_empty() {
            break;
        }
        inlines.remove(last);
        remove_empty_runs_at(inlines, last);
    }
    trimmed
}

fn spaces_at_end_of(text: &str) -> CharacterCount {
    let spaces = text
        .chars()
        .rev()
        .take_while(|character| *character == SPACE);
    CharacterCount(spaces.count())
}

fn remove_empty_runs_at(inlines: &mut Vec<Inline>, mut position: usize) {
    while let Some(before) = position.checked_sub(1)
        && let Some([Inline::RunStart(_), Inline::RunEnd(_)]) = inlines.get(before..=position)
    {
        inlines.drain(before..=position);
        position = before;
    }
}

fn inline_runs(style: &Style, direction: Direction) -> Vec<DirectedRun> {
    let text_direction = text_direction_from(direction);
    let isolated = DirectedRun::Isolated(text_direction);
    let overridden = DirectedRun::Overridden(text_direction);
    let is_box = style.display == Display::InlineBlock;
    match style.unicode_bidi {
        UnicodeBidi::Normal if !is_box => Vec::new(),
        UnicodeBidi::Embed if !is_box => vec![DirectedRun::Embedded(text_direction)],
        UnicodeBidi::BidiOverride if !is_box => vec![overridden],
        UnicodeBidi::Normal | UnicodeBidi::Embed | UnicodeBidi::Isolate => vec![isolated],
        UnicodeBidi::BidiOverride | UnicodeBidi::IsolateOverride => vec![isolated, overridden],
        UnicodeBidi::Plaintext => vec![DirectedRun::IsolatedByFirstLetter],
    }
}

fn block_line_runs(style: &Style) -> Vec<DirectedRun> {
    match style.unicode_bidi {
        UnicodeBidi::BidiOverride | UnicodeBidi::IsolateOverride => {
            vec![DirectedRun::Overridden(text_direction_from(
                style.direction,
            ))]
        }
        UnicodeBidi::Normal
        | UnicodeBidi::Embed
        | UnicodeBidi::Isolate
        | UnicodeBidi::Plaintext => Vec::new(),
    }
}

fn span_in(style: &Style, font: Font, text: String, link: Option<LinkIndex>) -> Span {
    Span {
        text,
        font,
        line_height: line_height_from(style.line_height),
        link,
        decorated_run: None,
    }
}

fn decorated_run_of(
    style: &Style,
    font: Font,
    decoration: Decoration,
    outer: Option<DecoratedRunIndex>,
) -> Option<DecoratedRun> {
    let run = DecoratedRun {
        decoration,
        margin: lengths_from(style.margin),
        padding: lengths_from(style.padding),
        text_direction: text_direction_from(style.direction),
        font,
        outer,
    };
    let sides = [
        run.margin.left,
        run.margin.right,
        run.padding.left,
        run.padding.right,
    ];
    let takes_room = |side: &Length| !matches!(side, Length::Auto) && *side != Length::ZERO;
    (run.decoration.is_visible() || sides.iter().any(takes_room)).then_some(run)
}

fn representation_in(
    counter_style: Option<CounterStyle>,
    value: i64,
    direction: Direction,
) -> String {
    counter_style
        .map(|counter_style| counter_style.representation(value, direction))
        .unwrap_or_default()
}

fn quote_pair_at(quotes: &[QuotePair], depth: usize) -> Option<&QuotePair> {
    quotes.get(depth).or_else(|| quotes.last())
}

fn block_style_of(
    style: &Style,
    font: Font,
    decoration: Decoration,
    element_name: &str,
    inline_block_width: Length,
) -> BlockStyle {
    let column_takes_space = ELEMENTS_WHOSE_SPACE_COLUMN_TAKES.contains(&element_name);
    let lengths = |sides: cascade::Sides<cascade::Length>| match column_takes_space {
        true => Sides::all(Length::ZERO),
        false => lengths_from(sides),
    };
    BlockStyle {
        margin: lengths(style.margin),
        padding: lengths(style.padding),
        decoration: match column_takes_space {
            true => Decoration {
                has_ground: false,
                ..decoration
            },
            false => decoration,
        },
        width: match column_takes_space {
            true => Length::Auto,
            false => block_width_from(style.width, inline_block_width),
        },
        min_width: width_from(style.min_width, inline_block_width),
        max_width: style
            .max_width
            .map(|width| width_from(width, inline_block_width)),
        height: height_from(style.height, Length::Auto),
        clear: clear_from(style.clear),
        break_before: break_from(style.break_before),
        break_after: break_from(style.break_after),
        break_inside: break_inside_from(style.break_inside),
        ..lines_style_of(style, font)
    }
}

fn border_of(style: &Style) -> Sides<Border> {
    Sides {
        top: border_from(style.border.top),
        right: border_from(style.border.right),
        bottom: border_from(style.border.bottom),
        left: border_from(style.border.left),
    }
}

fn is_decorated(style: &Style) -> bool {
    let borders_and_ground = Decoration {
        border: border_of(style),
        has_ground: style.has_background_colour,
        painted_pictures: None,
    };
    style.is_visible && (borders_and_ground.is_visible() || !style.painted_pictures().is_empty())
}

fn adds_nothing(style: &Style) -> bool {
    let is_text_empty = style.content.iter().flatten().all(|item| match item {
        ContentItem::Text(text) => text.is_empty(),
        _ => false,
    });
    is_text_empty && !is_decorated(style)
}

fn spans_in(block: &Block) -> Vec<&Span> {
    match &block.inside {
        Inside::Lines(inlines) => inlines
            .iter()
            .filter_map(|inline| match inline {
                Inline::Text(span) => Some(span),
                _ => None,
            })
            .collect(),
        Inside::Blocks(blocks) => blocks.iter().flat_map(spans_in).collect(),
        Inside::ListItem(_) | Inside::Table(_) | Inside::Picture(_) => Vec::new(),
    }
}

fn painted_picture_from(picture: &css::PaintedPicture, file: PictureFile) -> PaintedPicture {
    let offset_from = |offset: css::Offset<cascade::Length>| Offset {
        share_of_free_room: offset.percent / PERCENT,
        distance: length_from(offset.distance),
    };
    PaintedPicture {
        file,
        size: match picture.size {
            css::PaintedSize::Contain => PaintedSize::Contain,
            css::PaintedSize::Cover => PaintedSize::Cover,
            css::PaintedSize::Given { width, height } => PaintedSize::Given {
                width: length_from(width),
                height: length_from(height),
            },
        },
        position: PaintedPosition {
            horizontal: offset_from(picture.position.horizontal),
            vertical: offset_from(picture.position.vertical),
        },
        repeat: Repeats {
            horizontal: repeat_from(picture.repeat.horizontal),
            vertical: repeat_from(picture.repeat.vertical),
        },
        origin: box_area_from(picture.origin),
        clip: box_area_from(picture.clip),
    }
}

fn repeat_from(repeat: css::Repeat) -> Repeat {
    match repeat {
        css::Repeat::Repeat => Repeat::Repeat,
        css::Repeat::Space => Repeat::Space,
        css::Repeat::Round => Repeat::Round,
        css::Repeat::Once => Repeat::Once,
    }
}

fn box_area_from(area: css::BoxArea) -> BoxArea {
    match area {
        css::BoxArea::Border => BoxArea::Border,
        css::BoxArea::Padding => BoxArea::Padding,
        css::BoxArea::Content => BoxArea::Content,
    }
}

fn border_model_of(table_style: &Style) -> BorderModel {
    match table_style.borders_collapse {
        true => BorderModel::Collapsing,
        false => BorderModel::Separated {
            space_between_columns: size_from(table_style.border_spacing.horizontal),
            space_between_rows: size_from(table_style.border_spacing.vertical),
        },
    }
}

fn break_from(page_break: PageBreak) -> Break {
    match page_break {
        PageBreak::Auto => Break::Auto,
        PageBreak::Avoid => Break::Avoid,
        PageBreak::Always => Break::Page,
    }
}

fn break_inside_from(page_break: PageBreak) -> BreakInside {
    match page_break {
        PageBreak::Avoid => BreakInside::Avoid,
        PageBreak::Auto | PageBreak::Always => BreakInside::Auto,
    }
}

fn lines_style_of(style: &Style, font: Font) -> BlockStyle {
    BlockStyle {
        text_direction: text_direction_from(style.direction),
        text_direction_source: match style.unicode_bidi {
            UnicodeBidi::Plaintext => TextDirectionSource::FirstLetter,
            _ => TextDirectionSource::Block,
        },
        text_indent: length_from(style.text_indent),
        alignment: alignment_from(style.text_align),
        is_paragraph: style.is_paragraph(),
        font,
        line_height: line_height_from(style.line_height),
        white_space: match style.white_space {
            cascade::WhiteSpace::Kept => WhiteSpace::Kept,
            cascade::WhiteSpace::Collapsed | cascade::WhiteSpace::LineBreaksKept => {
                WhiteSpace::Collapsed
            }
        },
        least_lines: LeastLines {
            before_page_end: style.orphans,
            after_page_end: style.widows,
        },
        ..BlockStyle::default()
    }
}

fn picture_style_of(
    style: &Style,
    font: Font,
    decoration: Decoration,
    inline_block_width: Length,
) -> PictureStyle {
    let display = match style.display {
        Display::Block
        | Display::ListItem
        | Display::TableHeaderGroup
        | Display::TableFooterGroup => PictureDisplay::Block,
        Display::InlineBlock => PictureDisplay::InlineBlock,
        Display::Inline | Display::Contents => PictureDisplay::Inline,
    };
    let in_line = match display {
        PictureDisplay::Block => PictureStyle::default(),
        PictureDisplay::Inline | PictureDisplay::InlineBlock => PictureStyle {
            margin: lengths_from(style.margin),
            padding: lengths_from(style.padding),
            decoration,
            ..PictureStyle::default()
        },
    };
    PictureStyle {
        width: width_from(style.width, inline_block_width),
        height: height_from(style.height, Length::Auto),
        min_width: width_from(style.min_width, inline_block_width),
        min_height: height_from(style.min_height, Length::ZERO),
        max_width: style
            .max_width
            .map(|width| width_from(width, inline_block_width)),
        max_height: style
            .max_height
            .map(length_from)
            .filter(|height| !matches!(height, Length::Percent(_))),
        vertical_align: match style.vertical_align {
            cascade::VerticalAlign::Baseline => VerticalAlign::Baseline,
            cascade::VerticalAlign::Sub => VerticalAlign::Sub,
            cascade::VerticalAlign::Super => VerticalAlign::Super,
            cascade::VerticalAlign::TextTop => VerticalAlign::TextTop,
            cascade::VerticalAlign::TextBottom => VerticalAlign::TextBottom,
            cascade::VerticalAlign::Middle => VerticalAlign::Middle,
            cascade::VerticalAlign::Top => VerticalAlign::Top,
            cascade::VerticalAlign::Bottom => VerticalAlign::Bottom,
            cascade::VerticalAlign::Raised(length) => VerticalAlign::Raised(length_from(length)),
        },
        font,
        line_height: line_height_from(style.line_height),
        display,
        ..in_line
    }
}

fn cell_vertical_align_of(style: &Style) -> CellVerticalAlign {
    match style.vertical_align {
        cascade::VerticalAlign::Top => CellVerticalAlign::Top,
        cascade::VerticalAlign::Middle => CellVerticalAlign::Middle,
        cascade::VerticalAlign::Bottom => CellVerticalAlign::Bottom,
        cascade::VerticalAlign::Baseline
        | cascade::VerticalAlign::Sub
        | cascade::VerticalAlign::Super
        | cascade::VerticalAlign::TextTop
        | cascade::VerticalAlign::TextBottom
        | cascade::VerticalAlign::Raised(_) => CellVerticalAlign::Baseline,
    }
}

fn block_width_from(width: cascade::Length, width_around: Length) -> Length {
    match width_from(width, width_around) {
        Length::Auto => width_around,
        width => width,
    }
}

fn width_from(width: cascade::Length, width_around: Length) -> Length {
    match (length_from(width), width_around) {
        (Length::Percent(share), Length::Pixels(around)) => Length::Pixels(around * share),
        (Length::Percent(share), Length::TextSizes(TextSizes(around))) => {
            Length::TextSizes(TextSizes(around * share))
        }
        (Length::Percent(share), Length::Percent(around)) => Length::Percent(around * share),
        (width, _) => width,
    }
}

fn height_from(height: cascade::Length, height_for_percent: Length) -> Length {
    match length_from(height) {
        Length::Percent(_) => height_for_percent,
        height => height,
    }
}

fn line_height_from(line_height: cascade::LineHeight) -> LineHeight {
    match line_height {
        cascade::LineHeight::Normal => LineHeight::Normal,
        cascade::LineHeight::Factor(factor) => LineHeight::Factor(factor),
        cascade::LineHeight::Size(size) => LineHeight::Size(size_from(size)),
    }
}

fn border_from(border: cascade::Border) -> Border {
    Border {
        width: size_from(border.width),
        style: match border.style {
            cascade::BorderStyle::None => BorderStyle::None,
            cascade::BorderStyle::Hidden => BorderStyle::Hidden,
            cascade::BorderStyle::Dotted => BorderStyle::Dotted,
            cascade::BorderStyle::Dashed => BorderStyle::Dashed,
            cascade::BorderStyle::Solid => BorderStyle::Solid,
            cascade::BorderStyle::Double => BorderStyle::Double,
            cascade::BorderStyle::Groove => BorderStyle::Groove,
            cascade::BorderStyle::Ridge => BorderStyle::Ridge,
            cascade::BorderStyle::Inset => BorderStyle::Inset,
            cascade::BorderStyle::Outset => BorderStyle::Outset,
        },
    }
}

fn size_from(size: cascade::Size) -> Size {
    match size {
        cascade::Size::Pixels(pixels) => Size::Pixels(Pixels(pixels)),
        cascade::Size::TextSizes(text_sizes) => Size::TextSizes(TextSizes(text_sizes)),
    }
}

fn lengths_from(sides: cascade::Sides<cascade::Length>) -> Sides<Length> {
    Sides {
        top: length_from(sides.top),
        right: length_from(sides.right),
        bottom: length_from(sides.bottom),
        left: length_from(sides.left),
    }
}

fn length_from(length: cascade::Length) -> Length {
    match length {
        cascade::Length::Pixels(pixels) => Length::Pixels(Pixels(pixels)),
        cascade::Length::TextSizes(text_sizes) => Length::TextSizes(TextSizes(text_sizes)),
        cascade::Length::Percent(percent) => Length::Percent(percent / PERCENT),
        cascade::Length::Auto => Length::Auto,
    }
}

fn floated_side_of(style: &Style, element_name: &str) -> Option<TextSide> {
    let can_float = style.display != Display::Contents
        && element_name != LINE_BREAK_ELEMENT
        && !ELEMENTS_WHOSE_SPACE_COLUMN_TAKES.contains(&element_name);
    match can_float {
        true => text_side_from(style.float),
        false => None,
    }
}

fn text_side_from(float: Float) -> Option<TextSide> {
    match float {
        Float::None => None,
        Float::Left => Some(TextSide::Left),
        Float::Right => Some(TextSide::Right),
    }
}

fn clear_from(clear: cascade::Clear) -> Clear {
    match clear {
        cascade::Clear::None => Clear::None,
        cascade::Clear::Left => Clear::Left,
        cascade::Clear::Right => Clear::Right,
        cascade::Clear::Both => Clear::Both,
    }
}

fn alignment_from(text_align: TextAlign) -> Alignment {
    match text_align {
        TextAlign::Start => Alignment::Start,
        TextAlign::End => Alignment::End,
        TextAlign::Left => Alignment::Left,
        TextAlign::Right => Alignment::Right,
        TextAlign::Centre => Alignment::Centred,
        TextAlign::Justify => Alignment::Justified,
    }
}

fn integer_in(text: &str) -> Option<i64> {
    let text = text.trim_start_matches(|character: char| character.is_ascii_whitespace());
    let (sign, digits) = match text.strip_prefix('-') {
        Some(rest) => (-1, rest),
        None => (1, text.strip_prefix('+').unwrap_or(text)),
    };
    let digit_count = digits
        .find(|character: char| !character.is_ascii_digit())
        .unwrap_or(digits.len());
    if digit_count == 0 {
        return None;
    }
    digits[..digit_count]
        .chars()
        .try_fold(0_i64, |number, digit| {
            number
                .checked_mul(i64::from(DECIMAL_RADIX))?
                .checked_add(i64::from(digit.to_digit(DECIMAL_RADIX)?))
        })
        .map(|number| number * sign)
}

#[cfg(test)]
mod tests;
