use std::ops::Range;

use content::{
    Alignment, Block, BlockStyle, Break, Chapter, CharacterCount, Inline, Inside, LanguageTag,
    Length, LineHeight, ListItem, Marker, PictureHref, Sides, Size, Span, Table, WhiteSpace,
    length_of,
};

use crate::direction::{Direction, block_direction, word_direction};
use crate::hyphenation::Hyphenator;
use crate::justification::{LineAlignment, LineFrame, PositionedLine, position_words};
use crate::line_box::{LineBox, Strut};
use crate::line_breaking::{
    BrokenLine, LineBreaker, LineWidths, PictureRoom, Segment, segments_of,
};
use crate::links::{Link, add_links_of, put_links_on_their_pages};
use crate::picture_size::{self, Lengths};
use crate::table::column_widths;
use crate::{CharacterWidths, LineHeights, Measurer, Pixels, TextSizes, TextStyle, Tone};

const LOWERCASE_ALPHABET: &str = "abcdefghijklmnopqrstuvwxyz";
const LEAST_SIDE_MARGIN: CharacterWidths = CharacterWidths(2);
const GAP_AFTER_MARKER: TextSizes = TextSizes(0.4);
const BULLET: &str = "\u{2022}";
const GAP_BETWEEN_COLUMNS: TextSizes = TextSizes(1.0);

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Column {
    pub width: Pixels,
    pub text_size: Pixels,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Dimensions {
    pub window_width: Pixels,
    pub window_height: Pixels,
    pub line_spacing: f32,
    pub vertical_margin: LineHeights,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Word {
    pub left: Pixels,
    pub width: Pixels,
    pub text: String,
    pub style: TextStyle,
    pub characters_in_chapter: Option<Range<CharacterCount>>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Line {
    pub top: Pixels,
    pub height: Pixels,
    pub baseline: Pixels,
    pub text_top: Pixels,
    pub text_height: Pixels,
    pub start: CharacterCount,
    pub starts_block: bool,
    pub words: Vec<Word>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Picture {
    pub left: Pixels,
    pub top: Pixels,
    pub width: Pixels,
    pub height: Pixels,
    pub href: PictureHref,
    pub description_if_it_cannot_be_shown: Option<Line>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HorizontalRule {
    pub left: Pixels,
    pub vertical_centre: Pixels,
    pub width: Pixels,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Page {
    pub start: CharacterCount,
    pub lines: Vec<Line>,
    pub pictures: Vec<Picture>,
    pub horizontal_rules: Vec<HorizontalRule>,
    pub links: Vec<Link>,
}

enum Item {
    Space(Pixels),
    PageBreak,
    Line {
        line: Line,
        pictures: Vec<Picture>,
    },
    Picture {
        start: CharacterCount,
        picture: Picture,
    },
    Rule {
        start: CharacterCount,
        left: Pixels,
        width: Pixels,
        height: Pixels,
    },
}

struct Geometry {
    column_left: Pixels,
    column_width: Pixels,
    text_size: Pixels,
    row_height: Pixels,
    rows_on_page: usize,
    first_row_top: Pixels,
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct Frame {
    left: Pixels,
    width: Pixels,
    percent_base: Pixels,
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
struct CollapsingMargin {
    largest: Pixels,
    most_negative: Pixels,
}

struct LinesStyle {
    text_style: TextStyle,
    line_height: LineHeight,
    alignment: LineAlignment,
    white_space: WhiteSpace,
    first_line_indent: Pixels,
}

struct Flow<'a> {
    geometry: &'a Geometry,
    line_breaker: LineBreaker<'a>,
    items: Vec<Item>,
    links: Vec<Link>,
    characters: CharacterCount,
    margin: CollapsingMargin,
    stacked_height: Pixels,
}

pub fn lay_out(
    chapter: &Chapter,
    column: Column,
    dimensions: &Dimensions,
    measurer: &dyn Measurer,
) -> Vec<Page> {
    let geometry = Geometry::new(column, dimensions);
    let mut flow = Flow::new(dimensions, &geometry, measurer, chapter.language.as_ref());
    for block in &chapter.blocks {
        flow.add_block(block, geometry.column());
    }
    let mut pages = pages_of(flow.items, &geometry);
    put_links_on_their_pages(&mut pages, &flow.links);
    pages
}

pub fn window_column(
    window_width: Pixels,
    text_size: Pixels,
    width: CharacterWidths,
    measurer: &dyn Measurer,
) -> Column {
    let character_width = measurer.width_of(LOWERCASE_ALPHABET, TextStyle::reading(text_size))
        / LOWERCASE_ALPHABET.len() as f32;
    let widest_column = window_width - character_width * LEAST_SIDE_MARGIN * 2.0;
    Column {
        width: (character_width * width)
            .min(widest_column)
            .max(character_width),
        text_size,
    }
}

pub fn lay_out_notice(
    notice: &str,
    column: Column,
    dimensions: &Dimensions,
    measurer: &dyn Measurer,
) -> Vec<Page> {
    let geometry = Geometry::new(column, dimensions);
    let mut flow = Flow::new(dimensions, &geometry, measurer, None);
    flow.add_grey_centred_text(notice, geometry.column(), CharacterCount(0));
    let notice_height = flow.stacked_height.min(geometry.page_height());
    let mut pages = pages_of(flow.items, &geometry);
    pages.truncate(1);
    let shift = ((geometry.page_height() - notice_height) / 2.0).max(Pixels::ZERO);
    for line in pages.iter_mut().flat_map(|page| &mut page.lines) {
        line.top += shift;
        line.text_top += shift;
        line.baseline += shift;
    }
    if pages.is_empty() {
        pages.push(Page::default());
    }
    pages
}

pub fn rows_on_page(text_size: Pixels, dimensions: &Dimensions) -> usize {
    let row_height = text_size * dimensions.line_spacing;
    let margin = row_height * dimensions.vertical_margin;
    (((dimensions.window_height - margin * 2.0) / row_height).floor() as usize).max(1)
}

pub fn page_holding(pages: &[Page], distance_from_chapter_start: CharacterCount) -> usize {
    pages
        .iter()
        .rposition(|page| page.start <= distance_from_chapter_start)
        .unwrap_or(0)
}

impl Page {
    pub fn word_at(&self, left: Pixels, top: Pixels) -> Option<&Word> {
        let line = self
            .lines
            .iter()
            .find(|line| line.top <= top && top < line.top + line.height)?;
        line.chapter_words()
            .find(|word| word.left <= left && left < word.left + word.width)
    }

    pub fn word_nearest_to(&self, left: Pixels, top: Pixels) -> Option<&Word> {
        let line = self
            .lines
            .iter()
            .filter(|line| line.chapter_words().next().is_some())
            .min_by(|one, other| {
                distance_to(top, one.top, one.height).total_cmp(&distance_to(
                    top,
                    other.top,
                    other.height,
                ))
            })?;
        line.chapter_words().min_by(|one, other| {
            distance_to(left, one.left, one.width).total_cmp(&distance_to(
                left,
                other.left,
                other.width,
            ))
        })
    }
}

impl Line {
    fn chapter_words(&self) -> impl Iterator<Item = &Word> {
        self.words.iter().filter(|word| {
            word.characters_in_chapter
                .as_ref()
                .is_some_and(|characters| characters.start < characters.end)
        })
    }
}

impl Word {
    pub fn character_at(&self, left: Pixels, measurer: &dyn Measurer) -> Option<CharacterCount> {
        let characters = self.characters_in_chapter.as_ref()?;
        let last = CharacterCount(characters.end.0.checked_sub(1)?);
        let character_count = characters.end.0.saturating_sub(characters.start.0);
        let distance_from_start = if self.is_right_to_left() {
            self.left + self.width - left
        } else {
            left - self.left
        };
        for index in 0..character_count {
            let edges = measurer.character_edges(&self.text, self.style, index..index + 1);
            if distance_from_start < edges.end {
                return Some(CharacterCount(characters.start.0 + index));
            }
        }
        Some(last.max(characters.start))
    }

    pub(crate) fn chapter_characters(&self) -> impl Iterator<Item = (CharacterCount, char)> + '_ {
        self.characters_in_chapter
            .iter()
            .flat_map(|characters| (characters.start.0..characters.end.0).map(CharacterCount))
            .zip(self.text.chars())
    }

    pub(crate) fn edges_of(&self, distances_from_start: Range<Pixels>) -> Range<Pixels> {
        if self.is_right_to_left() {
            let right = self.left + self.width;
            right - distances_from_start.end..right - distances_from_start.start
        } else {
            self.left + distances_from_start.start..self.left + distances_from_start.end
        }
    }

    fn is_right_to_left(&self) -> bool {
        word_direction(&self.text) == Some(Direction::RightToLeft)
    }
}

fn distance_to(position: Pixels, start: Pixels, length: Pixels) -> f32 {
    if position < start {
        (start - position).0
    } else if position > start + length {
        (position - start - length).0
    } else {
        0.0
    }
}

impl Geometry {
    fn new(column: Column, dimensions: &Dimensions) -> Geometry {
        let row_height = column.text_size * dimensions.line_spacing;
        let rows_on_page = rows_on_page(column.text_size, dimensions);
        Geometry {
            column_left: (dimensions.window_width - column.width) / 2.0,
            column_width: column.width,
            text_size: column.text_size,
            row_height,
            rows_on_page,
            first_row_top: (dimensions.window_height - row_height * rows_on_page as f32) / 2.0,
        }
    }

    fn column(&self) -> Frame {
        Frame {
            left: self.column_left,
            width: self.column_width,
            percent_base: self.column_width,
        }
    }

    fn page_height(&self) -> Pixels {
        self.row_height * self.rows_on_page as f32
    }

    fn pixels_of(&self, size: Size) -> Pixels {
        match size {
            Size::Pixels(pixels) => pixels,
            Size::TextSizes(text_sizes) => self.text_size * text_sizes,
        }
    }

    fn resolved(&self, length: Length, containing_width: Pixels) -> Pixels {
        match length {
            Length::Pixels(pixels) => pixels,
            Length::TextSizes(text_sizes) => self.text_size * text_sizes,
            Length::Percent(share) => containing_width * share,
            Length::Auto => Pixels::ZERO,
        }
    }
}

impl Frame {
    fn inset_by(self, left: Pixels, right: Pixels) -> Frame {
        Frame {
            left: self.left + left,
            width: (self.width - left - right).max(Pixels::ZERO),
            percent_base: (self.percent_base - left - right).max(Pixels::ZERO),
        }
    }
}

impl CollapsingMargin {
    fn add(&mut self, margin: Pixels) {
        if margin > Pixels::ZERO {
            self.largest = self.largest.max(margin);
        } else {
            self.most_negative = self.most_negative.min(margin);
        }
    }

    fn take(&mut self) -> Pixels {
        let margin = self.largest + self.most_negative;
        *self = CollapsingMargin::default();
        margin
    }
}

impl Item {
    fn height(&self) -> Pixels {
        match self {
            Item::Space(height) | Item::Rule { height, .. } => *height,
            Item::PageBreak => Pixels::ZERO,
            Item::Line { line, .. } => line.height,
            Item::Picture { picture, .. } => picture.height,
        }
    }
}

fn holds_nothing(inside: &Inside) -> bool {
    match inside {
        Inside::Blocks(blocks) => blocks.is_empty(),
        Inside::Lines(inlines) => inlines.is_empty(),
        Inside::ListItem(_) | Inside::Table(_) | Inside::Picture(_) => false,
    }
}

fn line_alignment(alignment: Alignment) -> LineAlignment {
    match alignment {
        Alignment::Start => LineAlignment::Start,
        Alignment::End => LineAlignment::End,
        Alignment::Left => LineAlignment::Left,
        Alignment::Right => LineAlignment::Right,
        Alignment::Centred => LineAlignment::Centred,
        Alignment::Justified => LineAlignment::Justified,
    }
}

fn texts_of(inlines: &[Inline]) -> impl Iterator<Item = &str> {
    inlines.iter().filter_map(|inline| match inline {
        Inline::Text(span) => Some(span.text.as_str()),
        Inline::Picture(_) | Inline::LineBreak => None,
    })
}

impl<'a> Flow<'a> {
    fn new(
        dimensions: &Dimensions,
        geometry: &'a Geometry,
        measurer: &'a dyn Measurer,
        language: Option<&LanguageTag>,
    ) -> Flow<'a> {
        Flow {
            geometry,
            line_breaker: LineBreaker {
                measurer,
                hyphenator: Hyphenator::for_language(language),
                text_size: geometry.text_size,
                line_spacing: dimensions.line_spacing,
            },
            items: Vec::new(),
            links: Vec::new(),
            characters: CharacterCount(0),
            margin: CollapsingMargin::default(),
            stacked_height: Pixels::ZERO,
        }
    }

    fn push(&mut self, item: Item) {
        if !matches!(item, Item::Space(_)) {
            self.commit_margin();
        }
        self.stacked_height += item.height();
        self.items.push(item);
    }

    fn push_space(&mut self, height: Pixels) {
        if height != Pixels::ZERO {
            self.push(Item::Space(height));
        }
    }

    fn commit_margin(&mut self) {
        let margin = self.margin.take();
        if margin != Pixels::ZERO {
            self.stacked_height += margin;
            self.items.push(Item::Space(margin));
        }
    }

    fn break_page(&mut self) {
        self.margin = CollapsingMargin::default();
        self.items.push(Item::PageBreak);
    }

    fn sides_of(&self, sides: Sides<Length>, containing_width: Pixels) -> Sides<Pixels> {
        Sides {
            top: self.geometry.resolved(sides.top, containing_width),
            right: self.geometry.resolved(sides.right, containing_width),
            bottom: self.geometry.resolved(sides.bottom, containing_width),
            left: self.geometry.resolved(sides.left, containing_width),
        }
    }

    fn add_block(&mut self, block: &Block, containing: Frame) {
        let style = &block.style;
        if style.break_before == Break::Page {
            self.break_page();
        }
        let margin = self.sides_of(style.margin, containing.width);
        let padding = self.sides_of(style.padding, containing.width);
        let border = Sides {
            top: self.geometry.pixels_of(style.border.top),
            right: self.geometry.pixels_of(style.border.right),
            bottom: self.geometry.pixels_of(style.border.bottom),
            left: self.geometry.pixels_of(style.border.left),
        };
        let height = match style.height {
            Length::Auto | Length::Percent(_) => None,
            height => Some(self.geometry.resolved(height, containing.width)),
        };
        let space_above = border.top + padding.top;
        let space_below = padding.bottom + border.bottom;
        self.margin.add(margin.top);
        if holds_nothing(&block.inside) {
            let box_height = space_above + height.unwrap_or(Pixels::ZERO) + space_below;
            if border.top > Pixels::ZERO || border.bottom > Pixels::ZERO {
                self.push(Item::Rule {
                    start: self.characters,
                    left: containing.left + margin.left,
                    width: (containing.width - margin.left - margin.right).max(Pixels::ZERO),
                    height: box_height,
                });
            } else if box_height > Pixels::ZERO {
                self.commit_margin();
                self.push_space(box_height);
            }
        } else {
            let mut frame = containing.inset_by(
                margin.left + border.left + padding.left,
                margin.right + border.right + padding.right,
            );
            if style.width != Length::Auto {
                frame.percent_base = self.geometry.resolved(style.width, containing.percent_base);
            }
            if space_above > Pixels::ZERO {
                self.commit_margin();
                self.push_space(space_above);
            }
            let height_before_content = self.stacked_height;
            match &block.inside {
                Inside::Blocks(blocks) => {
                    for inner in blocks {
                        self.add_block(inner, frame);
                    }
                }
                Inside::Lines(inlines) => self.add_lines(inlines, style, frame),
                Inside::ListItem(item) => self.add_list_item(item, style, frame),
                Inside::Table(table) => self.add_table(table, style, frame),
                Inside::Picture(picture) => {
                    let percent_base = containing.percent_base;
                    self.add_block_picture(
                        picture,
                        style,
                        Frame {
                            percent_base,
                            ..frame
                        },
                    );
                }
            }
            if let Some(height) = height {
                let content_height = self.stacked_height - height_before_content;
                if content_height < height {
                    self.commit_margin();
                    self.push_space(height - content_height);
                }
            }
            if space_below > Pixels::ZERO {
                self.commit_margin();
                self.push_space(space_below);
            }
        }
        self.margin.add(margin.bottom);
        if style.break_after == Break::Page {
            self.break_page();
        }
    }

    fn lines_style_of(&self, style: &BlockStyle, frame: Frame) -> LinesStyle {
        LinesStyle {
            text_style: TextStyle::reading(self.geometry.pixels_of(style.font_size)),
            line_height: style.line_height,
            alignment: line_alignment(style.alignment),
            white_space: style.white_space,
            first_line_indent: self.geometry.resolved(style.text_indent, frame.width),
        }
    }

    fn strut_of(&self, style: TextStyle, line_height: LineHeight) -> Strut {
        let metrics = self.line_breaker.measurer.font_metrics(style);
        let height = self.line_breaker.line_height_of(style.size, line_height);
        let half_leading = (height - metrics.ascent - metrics.descent) / 2.0;
        Strut {
            above_baseline: metrics.ascent + half_leading,
            below_baseline: metrics.descent + half_leading,
        }
    }

    fn add_lines(&mut self, inlines: &[Inline], style: &BlockStyle, frame: Frame) {
        let lines_style = self.lines_style_of(style, frame);
        let mut starts_block = true;
        for (index, segment) in segments_of(inlines, self.characters).iter().enumerate() {
            let indent = if index == 0 {
                lines_style.first_line_indent
            } else {
                Pixels::ZERO
            };
            self.add_segment(segment, &lines_style, frame, indent, &mut starts_block);
        }
        add_links_of(inlines, self.characters, &mut self.links);
        self.characters += length_of(inlines);
    }

    fn add_segment(
        &mut self,
        segment: &Segment,
        style: &LinesStyle,
        frame: Frame,
        first_line_indent: Pixels,
        starts_block: &mut bool,
    ) {
        let measurer = self.line_breaker.measurer;
        let space_width = measurer.width_of(" ", style.text_style);
        let direction = block_direction(texts_of(&segment.inlines));
        let strut = self.strut_of(style.text_style, style.line_height);
        let line_widths = LineWidths {
            first: frame.width - first_line_indent,
            rest: frame.width,
        };
        let picture_room = PictureRoom {
            widths: line_widths,
            page_height: self.geometry.page_height(),
            strut,
            percent_base: frame.percent_base,
        };
        let words = self.line_breaker.words_of(
            &segment.inlines,
            style.text_style,
            segment.start,
            picture_room,
            style.white_space,
        );
        if words.is_empty() {
            if segment.ends_in_line_break {
                self.push_line(
                    PositionedLine::default(),
                    strut,
                    style.line_height,
                    segment.start,
                    std::mem::take(starts_block),
                );
            }
            return;
        }
        let lines =
            self.line_breaker
                .break_into_lines(words, line_widths, space_width, style.white_space);
        for (index, line) in lines.into_iter().enumerate() {
            let indent = if index == 0 {
                first_line_indent
            } else {
                Pixels::ZERO
            };
            let Some(start) = line.words.first().map(|word| word.start) else {
                continue;
            };
            let line_frame = LineFrame {
                left: match direction {
                    Direction::LeftToRight => frame.left + indent,
                    Direction::RightToLeft => frame.left,
                },
                width: frame.width - indent,
            };
            let positioned =
                position_words(line, line_frame, style.alignment, space_width, direction);
            self.push_line(
                positioned,
                strut,
                style.line_height,
                start,
                std::mem::take(starts_block),
            );
        }
    }

    fn push_line(
        &mut self,
        positioned: PositionedLine,
        strut: Strut,
        line_height: LineHeight,
        start: CharacterCount,
        starts_block: bool,
    ) {
        let mut line_box = LineBox::of(strut);
        let mut style_measured: Option<TextStyle> = None;
        for word in &positioned.words {
            if style_measured == Some(word.style) {
                continue;
            }
            style_measured = Some(word.style);
            line_box.hold_letters(self.strut_of(word.style, line_height));
        }
        let placed_pictures: Vec<_> = positioned
            .pictures
            .iter()
            .map(|picture| picture.placed())
            .collect();
        line_box.hold_pictures(&placed_pictures);
        let baseline = line_box.above_baseline;
        self.push(Item::Line {
            line: Line {
                top: Pixels::ZERO,
                height: line_box.height(),
                baseline,
                text_top: baseline - strut.above_baseline,
                text_height: strut.line_height(),
                start,
                starts_block,
                words: positioned.words,
            },
            pictures: positioned
                .pictures
                .into_iter()
                .map(|line_picture| Picture {
                    top: line_box.top_of(line_picture.placed()),
                    ..line_picture.picture
                })
                .collect(),
        });
    }

    fn add_list_item(&mut self, item: &ListItem, style: &BlockStyle, frame: Frame) {
        let item_count_before = self.items.len();
        for block in &item.blocks {
            self.add_block(block, frame);
        }
        let marker = match item.marker {
            Marker::Bullet => BULLET.to_string(),
            Marker::Number(number) => format!("{number}."),
        };
        let font_size = self.geometry.pixels_of(style.font_size);
        let marker_style = TextStyle::reading(font_size);
        let width = self.line_breaker.measurer.width_of(&marker, marker_style);
        let gap_after_marker = font_size * GAP_AFTER_MARKER;
        let item_first_line =
            self.items[item_count_before..]
                .iter_mut()
                .find_map(|item| match item {
                    Item::Line { line, .. } => Some(line),
                    Item::Space(_) | Item::PageBreak | Item::Picture { .. } | Item::Rule { .. } => {
                        None
                    }
                });
        if let Some(line) = item_first_line {
            line.words.insert(
                0,
                Word {
                    left: frame.left - gap_after_marker - width,
                    width,
                    text: marker,
                    style: marker_style,
                    characters_in_chapter: None,
                },
            );
        }
    }

    fn add_table(&mut self, table: &Table, style: &BlockStyle, frame: Frame) {
        let lines_style = self.lines_style_of(style, frame);
        let text_style = lines_style.text_style;
        let space_width = self.line_breaker.measurer.width_of(" ", text_style);
        let strut = self.strut_of(text_style, lines_style.line_height);
        let column_count = table
            .rows
            .iter()
            .map(|row| row.cells.len())
            .max()
            .unwrap_or(0);
        let picture_room = PictureRoom {
            widths: LineWidths {
                first: frame.width,
                rest: frame.width,
            },
            page_height: self.geometry.page_height(),
            strut,
            percent_base: frame.percent_base,
        };
        let mut natural_widths = vec![Pixels::ZERO; column_count];
        let mut narrowest_widths = vec![Pixels::ZERO; column_count];
        let mut row_words = Vec::new();
        for row in &table.rows {
            let mut cell_words = Vec::new();
            for (column, cell) in row.cells.iter().enumerate() {
                let inlines: Vec<Inline> = cell.spans.iter().cloned().map(Inline::Text).collect();
                let words = self.line_breaker.words_of(
                    &inlines,
                    text_style,
                    self.characters,
                    picture_room,
                    WhiteSpace::Collapsed,
                );
                add_links_of(&inlines, self.characters, &mut self.links);
                self.characters += cell.length();
                let mut natural_width = space_width * words.len().saturating_sub(1) as f32;
                for word in &words {
                    natural_width += word.width();
                    narrowest_widths[column] = narrowest_widths[column].max(word.width());
                }
                natural_widths[column] = natural_widths[column].max(natural_width);
                cell_words.push(words);
            }
            row_words.push(cell_words);
        }
        let gap_between_columns = self.geometry.text_size * GAP_BETWEEN_COLUMNS;
        let room = frame.width - gap_between_columns * column_count.saturating_sub(1) as f32;
        let widths = column_widths(&natural_widths, &narrowest_widths, room);
        for (row, cell_words) in table.rows.iter().zip(row_words) {
            let mut row_lines: Vec<(CharacterCount, PositionedLine)> = Vec::new();
            let mut left = frame.left;
            for ((cell, words), width) in row.cells.iter().zip(cell_words).zip(&widths) {
                let direction = block_direction(cell.spans.iter().map(|span| span.text.as_str()));
                let line_widths = LineWidths {
                    first: *width,
                    rest: *width,
                };
                let lines = self.line_breaker.break_into_lines(
                    words,
                    line_widths,
                    space_width,
                    WhiteSpace::Collapsed,
                );
                for (index, line) in lines.into_iter().enumerate() {
                    let Some(start) = line.words.first().map(|word| word.start) else {
                        continue;
                    };
                    let line_frame = LineFrame {
                        left,
                        width: *width,
                    };
                    let positioned = position_words(
                        line,
                        line_frame,
                        line_alignment(cell.alignment),
                        space_width,
                        direction,
                    );
                    match row_lines.get_mut(index) {
                        Some((_, row_line)) => {
                            row_line.words.extend(positioned.words);
                            row_line.pictures.extend(positioned.pictures);
                        }
                        None => row_lines.push((start, positioned)),
                    }
                }
                left += *width + gap_between_columns;
            }
            for (index, (start, positioned)) in row_lines.into_iter().enumerate() {
                self.push_line(
                    positioned,
                    strut,
                    lines_style.line_height,
                    start,
                    index == 0,
                );
            }
        }
    }

    fn add_block_picture(&mut self, picture: &content::Picture, style: &BlockStyle, frame: Frame) {
        let start = self.characters;
        match (&picture.file, &picture.description) {
            (Some(file), _) => {
                let lengths = Lengths {
                    text_size: self.geometry.text_size,
                    percent_base: frame.percent_base,
                };
                let extent = picture_size::extent_of(file.size, &picture.style, lengths)
                    .shrunk_to(frame.width, self.geometry.page_height());
                let width = extent.width;
                let height = extent.height;
                let room_beside = (frame.width - width).max(Pixels::ZERO);
                let left = frame.left
                    + match (style.margin.left, style.margin.right) {
                        (Length::Auto, Length::Auto) => room_beside / 2.0,
                        (Length::Auto, _) => room_beside,
                        _ => Pixels::ZERO,
                    };
                let description_if_it_cannot_be_shown =
                    picture.description.as_deref().map(|description| {
                        self.one_grey_centred_line(description, frame, start, height)
                    });
                self.push(Item::Picture {
                    start,
                    picture: Picture {
                        left,
                        top: Pixels::ZERO,
                        width,
                        height,
                        href: file.href.clone(),
                        description_if_it_cannot_be_shown,
                    },
                });
            }
            (None, Some(description)) => self.add_grey_centred_text(description, frame, start),
            (None, None) => return,
        }
        self.characters = start + picture.length();
    }

    fn grey_style(&self) -> TextStyle {
        TextStyle {
            tone: Tone::Grey,
            ..TextStyle::reading(self.geometry.text_size)
        }
    }

    fn one_grey_centred_line(
        &self,
        text: &str,
        frame: Frame,
        start: CharacterCount,
        room_height: Pixels,
    ) -> Line {
        let style = self.grey_style();
        let inlines = [grey_text(text, style)];
        let strut = self.strut_of(style, LineHeight::Normal);
        let picture_room = PictureRoom {
            widths: LineWidths {
                first: frame.width,
                rest: frame.width,
            },
            page_height: self.geometry.page_height(),
            strut,
            percent_base: frame.percent_base,
        };
        let line = BrokenLine {
            words: self.line_breaker.words_of(
                &inlines,
                style,
                start,
                picture_room,
                WhiteSpace::Collapsed,
            ),
            is_last_in_block: true,
        };
        let line_frame = LineFrame {
            left: frame.left,
            width: frame.width,
        };
        let space_width = self.line_breaker.measurer.width_of(" ", style);
        let direction = block_direction([text]);
        let mut words = position_words(
            line,
            line_frame,
            LineAlignment::Centred,
            space_width,
            direction,
        )
        .words;
        hold_no_chapter_characters(&mut words);
        let top = (room_height - strut.line_height()) / 2.0;
        Line {
            top,
            height: strut.line_height(),
            baseline: top + strut.above_baseline,
            text_top: top,
            text_height: strut.line_height(),
            start,
            starts_block: true,
            words,
        }
    }

    fn add_grey_centred_text(&mut self, text: &str, frame: Frame, start: CharacterCount) {
        let style = BlockStyle {
            alignment: Alignment::Centred,
            ..BlockStyle::default()
        };
        let lines_style = LinesStyle {
            text_style: self.grey_style(),
            ..self.lines_style_of(&style, frame)
        };
        let inlines = [grey_text(text, lines_style.text_style)];
        let item_count_before = self.items.len();
        let mut starts_block = true;
        for segment in segments_of(&inlines, start) {
            self.add_segment(
                &segment,
                &lines_style,
                frame,
                Pixels::ZERO,
                &mut starts_block,
            );
        }
        for item in &mut self.items[item_count_before..] {
            if let Item::Line { line, .. } = item {
                line.start = start;
                hold_no_chapter_characters(&mut line.words);
                for word in &mut line.words {
                    word.style.tone = Tone::Grey;
                }
            }
        }
    }
}

fn grey_text(text: &str, style: TextStyle) -> Inline {
    Inline::Text(Span {
        text: text.to_string(),
        is_italic: style.is_italic,
        is_bold: style.is_bold,
        is_monospace: false,
        size: Size::Pixels(style.size),
        link: None,
    })
}

fn hold_no_chapter_characters(words: &mut [Word]) {
    for word in words {
        word.characters_in_chapter = None;
    }
}

fn pages_of(items: Vec<Item>, geometry: &Geometry) -> Vec<Page> {
    let page_height = geometry.page_height();
    let mut pages: Vec<Page> = Vec::new();
    let mut open_page: Option<Page> = None;
    let mut used = Pixels::ZERO;
    let mut space_before = Pixels::ZERO;
    let mut keeps_space_at_top = true;
    for item in items {
        let height = item.height();
        let start = match &item {
            Item::Space(space) => {
                space_before += *space;
                continue;
            }
            Item::PageBreak => {
                pages.extend(open_page.take());
                space_before = Pixels::ZERO;
                keeps_space_at_top = true;
                continue;
            }
            Item::Line { line, .. } => line.start,
            Item::Picture { start, .. } | Item::Rule { start, .. } => *start,
        };
        if open_page.is_some() && used + space_before + height > page_height {
            pages.extend(open_page.take());
            keeps_space_at_top = false;
        }
        let page = match &mut open_page {
            Some(page) => page,
            None => {
                used = Pixels::ZERO;
                if !keeps_space_at_top || space_before + height > page_height {
                    space_before = Pixels::ZERO;
                }
                space_before = space_before.max(Pixels::ZERO);
                keeps_space_at_top = false;
                open_page.insert(Page {
                    start,
                    ..Page::default()
                })
            }
        };
        let top = geometry.first_row_top + (used + space_before).max(Pixels::ZERO);
        match item {
            Item::Space(_) | Item::PageBreak => {}
            Item::Rule { left, width, .. } => page.horizontal_rules.push(HorizontalRule {
                left,
                vertical_centre: top + height / 2.0,
                width,
            }),
            Item::Line { line, pictures } => {
                page.lines.push(Line {
                    top,
                    baseline: top + line.baseline,
                    text_top: top + line.text_top,
                    ..line
                });
                page.pictures
                    .extend(pictures.into_iter().map(|picture| Picture {
                        top: top + picture.top,
                        ..picture
                    }));
            }
            Item::Picture { picture, .. } => page.pictures.push(Picture {
                top,
                description_if_it_cannot_be_shown: picture.description_if_it_cannot_be_shown.map(
                    |description| Line {
                        top: top + description.top,
                        baseline: top + description.baseline,
                        text_top: top + description.text_top,
                        ..description
                    },
                ),
                ..picture
            }),
        }
        used = (used + space_before).max(Pixels::ZERO) + height;
        space_before = Pixels::ZERO;
    }
    pages.extend(open_page);
    pages.retain(shows_something);
    pages
}

fn shows_something(page: &Page) -> bool {
    !page.pictures.is_empty()
        || page
            .lines
            .iter()
            .flat_map(|line| &line.words)
            .any(|word| !word.text.chars().all(char::is_whitespace))
}

#[cfg(test)]
mod tests;
