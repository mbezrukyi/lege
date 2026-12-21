use std::ops::Range;

use content::{
    Alignment, Block, Chapter, CharacterCount, CodeBlock, HeadingLevel, Inline, LanguageTag,
    ListItem, ListKind, PictureHref, Span, Table, length_of,
};

use crate::code::wrapped_lines;
use crate::direction::{Direction, block_direction, word_direction};
use crate::hyphenation::Hyphenator;
use crate::justification::{LineAlignment, LineFrame, position_words};
use crate::line_breaking::{BrokenLine, LineBreaker, LineWidths, PictureRoom};
use crate::links::{Link, add_links_of, put_links_on_their_pages};
use crate::table::column_widths;
use crate::{CharacterWidths, LineHeights, Measurer, Pixels, TextSizes, TextStyle, Tone, Typeface};

const LOWERCASE_ALPHABET: &str = "abcdefghijklmnopqrstuvwxyz";
const LEAST_SIDE_MARGIN: CharacterWidths = CharacterWidths(2);
const FIRST_LINE_INDENT: TextSizes = TextSizes(1.2);
const BLOCK_QUOTE_INSET: TextSizes = TextSizes(1.5);
const LIST_INSET: TextSizes = TextSizes(2.0);
const GAP_AFTER_MARKER: TextSizes = TextSizes(0.4);
const LARGEST_INSET_FRAME_SHARE: f32 = 0.125;
const BULLET: &str = "\u{2022}";
const CODE_SIZE: TextSizes = TextSizes(0.9);
const CHARACTER_THAT_MEASURES_CODE: &str = "m";
const GAP_BETWEEN_COLUMNS: TextSizes = TextSizes(1.0);
const HORIZONTAL_RULE_COLUMN_SHARE: f32 = 0.25;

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

enum Row {
    Gap,
    PageBreak,
    HorizontalRule {
        start: CharacterCount,
        left: Pixels,
        width: Pixels,
    },
    Text {
        height: Height,
        text_top: Pixels,
        text_height: Pixels,
        start: CharacterCount,
        starts_block: bool,
        words: Vec<Word>,
        pictures: Vec<Picture>,
    },
    Picture {
        row_count: usize,
        start: CharacterCount,
        picture: Picture,
    },
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct Height {
    rows: usize,
    rest: Pixels,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum LineHeight {
    WholeRows,
    Exact,
}

struct Geometry {
    column_left: Pixels,
    column_width: Pixels,
    text_size: Pixels,
    row_height: Pixels,
    rows_on_page: usize,
    first_row_top: Pixels,
}

pub fn lay_out(
    chapter: &Chapter,
    column: Column,
    dimensions: &Dimensions,
    measurer: &dyn Measurer,
) -> Vec<Page> {
    let geometry = Geometry::new(column, dimensions);
    let mut flow = Flow::new(dimensions, &geometry, measurer, chapter.language.as_ref());
    flow.add_blocks(&chapter.blocks, geometry.column(), FirstParagraph::Indented);
    flow.drop_horizontal_rule_at_end();
    let mut pages = pages_of(flow.rows, &geometry);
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
    flow.add_grey_centred_text(notice, geometry.column());
    let rows_above = geometry.rows_on_page.saturating_sub(flow.rows.len()) / 2;
    let mut pages = pages_of(flow.rows, &geometry);
    pages.truncate(1);
    for line in pages.iter_mut().flat_map(|page| &mut page.lines) {
        let shift = geometry.row_height * rows_above as f32;
        line.top += shift;
        line.text_top += shift;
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
        }
    }

    fn page_height(&self) -> Pixels {
        self.row_height * self.rows_on_page as f32
    }
}

fn heading_size(level: HeadingLevel) -> TextSizes {
    TextSizes(match level {
        HeadingLevel::One => 1.6,
        HeadingLevel::Two => 1.35,
        HeadingLevel::Three => 1.15,
        HeadingLevel::Four | HeadingLevel::Five | HeadingLevel::Six => 1.0,
    })
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct Frame {
    left: Pixels,
    width: Pixels,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum FirstParagraph {
    Indented,
    BesideMarker,
}

struct TextBlock<'a> {
    inlines: &'a [Inline],
    size: Pixels,
    is_bold: bool,
    tone: Tone,
    alignment: LineAlignment,
    line_height: LineHeight,
    first_line_indent: Pixels,
}

impl Height {
    fn of_rows(rows: usize) -> Height {
        Height {
            rows,
            rest: Pixels::ZERO,
        }
    }
}

struct Flow<'a> {
    dimensions: &'a Dimensions,
    geometry: &'a Geometry,
    line_breaker: LineBreaker<'a>,
    rows: Vec<Row>,
    links: Vec<Link>,
    characters: CharacterCount,
    open_lists: usize,
    row_count_after_last_heading: Option<usize>,
}

impl Frame {
    fn inset_by(self, left: Pixels, right: Pixels) -> Frame {
        Frame {
            left: self.left + left,
            width: self.width - left - right,
        }
    }
}

impl<'a> Flow<'a> {
    fn new(
        dimensions: &'a Dimensions,
        geometry: &'a Geometry,
        measurer: &'a dyn Measurer,
        language: Option<&LanguageTag>,
    ) -> Flow<'a> {
        Flow {
            dimensions,
            geometry,
            line_breaker: LineBreaker {
                measurer,
                hyphenator: Hyphenator::for_language(language),
            },
            rows: Vec::new(),
            links: Vec::new(),
            characters: CharacterCount(0),
            open_lists: 0,
            row_count_after_last_heading: None,
        }
    }

    fn add_blocks(&mut self, blocks: &[Block], frame: Frame, first_paragraph: FirstParagraph) {
        let first_block_with_content = blocks
            .iter()
            .position(|block| !matches!(block, Block::BlankLine | Block::PageBreak));
        for (index, block) in blocks.iter().enumerate() {
            match block {
                Block::Heading(heading) => {
                    self.drop_horizontal_rule_at_end();
                    self.add_gap();
                    self.add_text(
                        TextBlock {
                            inlines: &heading.inlines,
                            size: self.geometry.text_size * heading_size(heading.level),
                            is_bold: true,
                            tone: Tone::Text,
                            alignment: match heading.alignment {
                                Alignment::Start => LineAlignment::Start,
                                Alignment::Centred => LineAlignment::Centred,
                                Alignment::End => LineAlignment::End,
                            },
                            line_height: LineHeight::WholeRows,
                            first_line_indent: Pixels::ZERO,
                        },
                        frame,
                    );
                    self.row_count_after_last_heading = Some(self.rows.len());
                    self.add_gap();
                }
                Block::Paragraph(paragraph) => {
                    let sits_beside_marker = Some(index) == first_block_with_content
                        && first_paragraph == FirstParagraph::BesideMarker;
                    let is_indented =
                        paragraph.alignment == Alignment::Start && !sits_beside_marker;
                    self.add_text(
                        TextBlock {
                            inlines: &paragraph.inlines,
                            size: self.geometry.text_size,
                            is_bold: false,
                            tone: Tone::Text,
                            alignment: match paragraph.alignment {
                                Alignment::Start => LineAlignment::Justified,
                                Alignment::Centred => LineAlignment::Centred,
                                Alignment::End => LineAlignment::End,
                            },
                            line_height: LineHeight::Exact,
                            first_line_indent: if is_indented {
                                self.geometry.text_size * FIRST_LINE_INDENT
                            } else {
                                Pixels::ZERO
                            },
                        },
                        frame,
                    );
                }
                Block::BlockQuote(quote) => {
                    let inset = self.inset_of(frame, BLOCK_QUOTE_INSET);
                    self.add_gap();
                    self.add_blocks(
                        &quote.blocks,
                        frame.inset_by(inset, inset),
                        FirstParagraph::Indented,
                    );
                    self.add_gap();
                }
                Block::List(list) => {
                    let is_outermost = self.open_lists == 0;
                    if is_outermost {
                        self.add_gap();
                    }
                    self.open_lists += 1;
                    for (index, item) in list.items.iter().enumerate() {
                        let marker = match list.kind {
                            ListKind::Bulleted => BULLET.to_string(),
                            ListKind::Numbered => format!("{}.", index + 1),
                        };
                        self.add_list_item(item, &marker, frame);
                    }
                    self.open_lists -= 1;
                    if is_outermost {
                        self.add_gap();
                    }
                }
                Block::CodeBlock(code) => self.add_code(code, frame),
                Block::Table(table) => self.add_table(table, frame),
                Block::Picture(picture) => self.add_picture(picture, frame),
                Block::BlankLine => self.add_gap(),
                Block::HorizontalRule => self.add_horizontal_rule(frame),
                Block::PageBreak => {
                    self.drop_horizontal_rule_at_end();
                    self.rows.push(Row::PageBreak);
                }
            }
        }
    }

    fn add_horizontal_rule(&mut self, frame: Frame) {
        let row_count_before_gap = match self.rows.last() {
            Some(Row::Gap) => self.rows.len() - 1,
            _ => self.rows.len(),
        };
        let follows_heading = self.row_count_after_last_heading == Some(row_count_before_gap);
        let follows_what_takes_it_in = matches!(
            self.rows[..row_count_before_gap].last(),
            None | Some(Row::PageBreak | Row::HorizontalRule { .. })
        );
        if follows_heading || follows_what_takes_it_in {
            return;
        }
        self.rows.truncate(row_count_before_gap);
        let width = (self.geometry.column_width * HORIZONTAL_RULE_COLUMN_SHARE).min(frame.width);
        self.rows.push(Row::HorizontalRule {
            start: self.characters,
            left: frame.left + (frame.width - width) / 2.0,
            width,
        });
    }

    fn drop_horizontal_rule_at_end(&mut self) {
        if matches!(self.rows.last(), Some(Row::HorizontalRule { .. })) {
            self.rows.pop();
        }
    }

    fn add_code(&mut self, code: &CodeBlock, frame: Frame) {
        let style = TextStyle {
            typeface: Typeface::Code,
            ..TextStyle::reading(self.geometry.text_size * CODE_SIZE)
        };
        let measurer = self.line_breaker.measurer;
        let character_width = measurer.width_of(CHARACTER_THAT_MEASURES_CODE, style);
        let characters_per_line = (frame.width / character_width).floor() as usize;
        self.add_gap();
        for (index, line) in wrapped_lines(&code.text, characters_per_line)
            .into_iter()
            .enumerate()
        {
            let start = CharacterCount(self.characters.0 + line.characters_before);
            let words = if line.text.is_empty() {
                Vec::new()
            } else {
                vec![Word {
                    left: frame.left,
                    width: measurer.width_of(&line.text, style),
                    characters_in_chapter: Some(
                        start..CharacterCount(start.0 + line.text.chars().count()),
                    ),
                    text: line.text,
                    style,
                }]
            };
            self.rows.push(Row::Text {
                height: Height::of_rows(1),
                text_top: Pixels::ZERO,
                text_height: self.geometry.row_height,
                start,
                starts_block: index == 0,
                words,
                pictures: Vec::new(),
            });
        }
        self.add_gap();
        self.characters += code.length();
    }

    fn add_table(&mut self, table: &Table, frame: Frame) {
        let style = TextStyle::reading(self.geometry.text_size);
        let space_width = self.line_breaker.measurer.width_of(" ", style);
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
            height: self.geometry.page_height(),
        };
        let mut natural_widths = vec![Pixels::ZERO; column_count];
        let mut narrowest_widths = vec![Pixels::ZERO; column_count];
        let mut row_words = Vec::new();
        for row in &table.rows {
            let mut cell_words = Vec::new();
            for (column, cell) in row.cells.iter().enumerate() {
                let inlines: Vec<Inline> = cell.spans.iter().cloned().map(Inline::Text).collect();
                let words =
                    self.line_breaker
                        .words_of(&inlines, style, self.characters, picture_room);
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
        self.add_gap();
        for (row, cell_words) in table.rows.iter().zip(row_words) {
            let mut row_lines: Vec<(CharacterCount, Vec<Word>)> = Vec::new();
            let mut left = frame.left;
            for ((cell, words), width) in row.cells.iter().zip(cell_words).zip(&widths) {
                let direction = block_direction(cell.spans.iter().map(|span| span.text.as_str()));
                let line_widths = LineWidths {
                    first: *width,
                    rest: *width,
                };
                let lines = self
                    .line_breaker
                    .break_into_lines(words, line_widths, space_width);
                for (index, line) in lines.into_iter().enumerate() {
                    let Some(start) = line.words.first().map(|word| word.start) else {
                        continue;
                    };
                    let line_frame = LineFrame {
                        left,
                        width: *width,
                    };
                    let alignment = match cell.alignment {
                        Alignment::Start => LineAlignment::Start,
                        Alignment::Centred => LineAlignment::Centred,
                        Alignment::End => LineAlignment::End,
                    };
                    let words =
                        position_words(line, line_frame, alignment, space_width, direction).words;
                    match row_lines.get_mut(index) {
                        Some((_, line_words)) => line_words.extend(words),
                        None => row_lines.push((start, words)),
                    }
                }
                left += *width + gap_between_columns;
            }
            for (index, (start, words)) in row_lines.into_iter().enumerate() {
                self.rows.push(Row::Text {
                    height: Height::of_rows(1),
                    text_top: Pixels::ZERO,
                    text_height: self.geometry.row_height,
                    start,
                    starts_block: index == 0,
                    words,
                    pictures: Vec::new(),
                });
            }
        }
        self.add_gap();
    }

    fn add_picture(&mut self, picture: &content::Picture, frame: Frame) {
        let start = self.characters;
        match (&picture.file, &picture.description) {
            (Some(file), _) => {
                let own_width = Pixels(file.size.width.max(1) as f32);
                let own_height = Pixels(file.size.height.max(1) as f32);
                let scale = (frame.width / own_width)
                    .min(self.geometry.page_height() / own_height)
                    .min(1.0);
                let width = own_width * scale;
                let height = own_height * scale;
                let row_count = ((height / self.geometry.row_height).ceil() as usize)
                    .clamp(1, self.geometry.rows_on_page);
                let description_if_it_cannot_be_shown = picture
                    .description
                    .as_deref()
                    .map(|description| self.one_grey_centred_line(description, frame, start));
                self.add_gap();
                self.rows.push(Row::Picture {
                    row_count,
                    start,
                    picture: Picture {
                        left: frame.left + (frame.width - width) / 2.0,
                        top: Pixels::ZERO,
                        width,
                        height,
                        href: file.href.clone(),
                        description_if_it_cannot_be_shown,
                    },
                });
                self.add_gap();
            }
            (None, Some(description)) => {
                let row_count_before = self.rows.len();
                self.add_gap();
                self.add_grey_centred_text(description, frame);
                self.add_gap();
                for row in &mut self.rows[row_count_before..] {
                    if let Row::Text {
                        start: line_start, ..
                    } = row
                    {
                        *line_start = start;
                    }
                }
            }
            (None, None) => return,
        }
        self.characters = start + picture.length();
    }

    fn one_grey_centred_line(&self, text: &str, frame: Frame, start: CharacterCount) -> Line {
        let style = TextStyle {
            tone: Tone::Grey,
            ..TextStyle::reading(self.geometry.text_size)
        };
        let inlines = [Inline::Text(Span {
            text: text.to_string(),
            is_italic: false,
            is_bold: false,
            link: None,
        })];
        let picture_room = PictureRoom {
            widths: LineWidths {
                first: frame.width,
                rest: frame.width,
            },
            height: self.geometry.page_height(),
        };
        let line = BrokenLine {
            words: self
                .line_breaker
                .words_of(&inlines, style, start, picture_room),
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
        Line {
            top: Pixels::ZERO,
            height: self.geometry.row_height,
            text_top: Pixels::ZERO,
            text_height: self.geometry.row_height,
            start,
            starts_block: true,
            words,
        }
    }

    fn add_grey_centred_text(&mut self, text: &str, frame: Frame) {
        let inlines = [Inline::Text(Span {
            text: text.to_string(),
            is_italic: false,
            is_bold: false,
            link: None,
        })];
        let row_count_before = self.rows.len();
        self.add_text(
            TextBlock {
                inlines: &inlines,
                size: self.geometry.text_size,
                is_bold: false,
                tone: Tone::Grey,
                alignment: LineAlignment::Centred,
                line_height: LineHeight::Exact,
                first_line_indent: Pixels::ZERO,
            },
            frame,
        );
        for row in &mut self.rows[row_count_before..] {
            if let Row::Text { words, .. } = row {
                hold_no_chapter_characters(words);
            }
        }
    }

    fn add_list_item(&mut self, item: &ListItem, marker: &str, frame: Frame) {
        let inset = self.inset_of(frame, LIST_INSET);
        let item_frame = frame.inset_by(inset, Pixels::ZERO);
        let row_count_before = self.rows.len();
        self.add_blocks(&item.blocks, item_frame, FirstParagraph::BesideMarker);
        let style = TextStyle::reading(self.geometry.text_size);
        let width = self.line_breaker.measurer.width_of(marker, style);
        let gap_after_marker = self.geometry.text_size * GAP_AFTER_MARKER;
        let item_first_line = self.rows[row_count_before..]
            .iter_mut()
            .find_map(|row| match row {
                Row::Text { words, .. } => Some(words),
                Row::Gap | Row::PageBreak | Row::HorizontalRule { .. } | Row::Picture { .. } => {
                    None
                }
            });
        if let Some(words) = item_first_line {
            words.insert(
                0,
                Word {
                    left: item_frame.left - gap_after_marker - width,
                    width,
                    text: marker.to_string(),
                    style,
                    characters_in_chapter: None,
                },
            );
        }
    }

    fn inset_of(&self, frame: Frame, inset: TextSizes) -> Pixels {
        (self.geometry.text_size * inset).min(frame.width * LARGEST_INSET_FRAME_SHARE)
    }

    fn add_gap(&mut self) {
        if !matches!(
            self.rows.last(),
            None | Some(Row::Gap | Row::PageBreak | Row::HorizontalRule { .. })
        ) {
            self.rows.push(Row::Gap);
        }
    }

    fn add_text(&mut self, block: TextBlock<'_>, frame: Frame) {
        let style = TextStyle {
            tone: block.tone,
            ..TextStyle::reading(block.size)
        };
        let block_style = TextStyle {
            is_bold: block.is_bold,
            ..style
        };
        let measurer = self.line_breaker.measurer;
        let space_width = measurer.width_of(" ", block_style);
        let direction = block_direction(block.inlines.iter().filter_map(|inline| match inline {
            Inline::Text(span) => Some(span.text.as_str()),
            Inline::Picture(_) => None,
        }));
        let row_height = self.geometry.row_height;
        let line_height = block.size * self.dimensions.line_spacing;
        let row_count = ((line_height / row_height).ceil() as usize).max(1);
        let text_height = line_height
            .max(row_height)
            .min(row_height * row_count as f32);
        let font_metrics = measurer.font_metrics(block_style);
        let below_baseline =
            (text_height - font_metrics.ascent - font_metrics.descent) / 2.0 + font_metrics.descent;
        let above_baseline = text_height - below_baseline;
        let line_widths = LineWidths {
            first: frame.width - block.first_line_indent,
            rest: frame.width,
        };
        let picture_room = PictureRoom {
            widths: line_widths,
            height: (self.geometry.page_height() - below_baseline).max(Pixels::ZERO),
        };
        let words = self
            .line_breaker
            .words_of(block.inlines, style, self.characters, picture_room);
        let lines = self
            .line_breaker
            .break_into_lines(words, line_widths, space_width);
        let mut starts_block = true;
        for (index, line) in lines.into_iter().enumerate() {
            let indent = if index == 0 {
                block.first_line_indent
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
                position_words(line, line_frame, block.alignment, space_width, direction);
            let rise = positioned
                .pictures
                .iter()
                .map(|picture| picture.height - above_baseline)
                .fold(Pixels::ZERO, Pixels::max);
            let (height, text_top) = match block.line_height {
                LineHeight::WholeRows => {
                    let line_box_height = text_height + rise;
                    let rows = ((line_box_height / row_height).ceil() as usize).max(row_count);
                    (
                        Height::of_rows(rows),
                        (row_height * rows as f32 - line_box_height) / 2.0 + rise,
                    )
                }
                LineHeight::Exact => (
                    Height {
                        rows: row_count,
                        rest: rise,
                    },
                    rise + (row_height * row_count as f32 - text_height) / 2.0,
                ),
            };
            let baseline = text_top + above_baseline;
            self.rows.push(Row::Text {
                height,
                text_top,
                text_height,
                start,
                starts_block,
                words: positioned.words,
                pictures: positioned
                    .pictures
                    .into_iter()
                    .map(|picture| Picture {
                        top: baseline - picture.height,
                        ..picture
                    })
                    .collect(),
            });
            starts_block = false;
        }
        add_links_of(block.inlines, self.characters, &mut self.links);
        self.characters += length_of(block.inlines);
    }
}

fn hold_no_chapter_characters(words: &mut [Word]) {
    for word in words {
        word.characters_in_chapter = None;
    }
}

fn pages_of(rows: Vec<Row>, geometry: &Geometry) -> Vec<Page> {
    let mut pages: Vec<Page> = Vec::new();
    let mut open_page: Option<Page> = None;
    let mut used = Height::of_rows(0);
    for row in rows {
        let (row_height, start) = match &row {
            Row::Gap => {
                if open_page.is_some() {
                    used.rows += 1;
                }
                continue;
            }
            Row::PageBreak => {
                pages.extend(open_page.take());
                continue;
            }
            Row::HorizontalRule { start, .. } => (Height::of_rows(1), *start),
            Row::Text { height, start, .. } => (*height, *start),
            Row::Picture {
                row_count, start, ..
            } => (Height::of_rows(*row_count), *start),
        };
        let bottom = geometry.row_height * (used.rows + row_height.rows) as f32
            + used.rest
            + row_height.rest;
        if bottom > geometry.page_height() {
            pages.extend(open_page.take());
        }
        let page = open_page.get_or_insert_with(|| {
            used = Height::of_rows(0);
            Page {
                start,
                ..Page::default()
            }
        });
        let top = geometry.first_row_top + geometry.row_height * used.rows as f32 + used.rest;
        let height = geometry.row_height * row_height.rows as f32 + row_height.rest;
        match row {
            Row::Gap | Row::PageBreak => {}
            Row::HorizontalRule { left, width, .. } => page.horizontal_rules.push(HorizontalRule {
                left,
                vertical_centre: top + height / 2.0,
                width,
            }),
            Row::Text {
                text_top,
                text_height,
                words,
                pictures,
                starts_block,
                ..
            } => {
                page.lines.push(Line {
                    top,
                    height,
                    text_top: top + text_top,
                    text_height,
                    start,
                    starts_block,
                    words,
                });
                page.pictures
                    .extend(pictures.into_iter().map(|picture| Picture {
                        top: top + picture.top,
                        ..picture
                    }));
            }
            Row::Picture { picture, .. } => page.pictures.push(Picture {
                top: top + (height - picture.height) / 2.0,
                description_if_it_cannot_be_shown: picture.description_if_it_cannot_be_shown.map(
                    |description| Line {
                        top: top + (height - description.height) / 2.0,
                        ..description
                    },
                ),
                ..picture
            }),
        }
        used.rows += row_height.rows;
        used.rest += row_height.rest;
    }
    pages.extend(open_page);
    pages
}

#[cfg(test)]
mod tests;
