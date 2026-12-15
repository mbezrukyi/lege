use std::ops::Range;

use content::{
    Alignment, Block, Chapter, CharacterCount, CodeBlock, Column, HeadingLevel, LanguageTag,
    ListItem, ListKind, Picture, PictureHref, Span, Table,
};

use crate::code::wrapped_lines;
use crate::direction::{Direction, direction_of_block};
use crate::hyphenation::Hyphenator;
use crate::justification::{LineAlignment, LineFrame, place_words};
use crate::line_breaking::{BrokenLine, LineBreaker, LineWidths};
use crate::links::{LinkOfThePage, add_links_of, put_links_on_their_pages};
use crate::table::column_widths;
use crate::{Measurer, Pixels, TextStyle, Tone, Typeface};

const LOWERCASE_ALPHABET: &str = "abcdefghijklmnopqrstuvwxyz";
const LEAST_SIDE_MARGIN_IN_CHARACTERS: f32 = 2.0;
const FIRST_LINE_INDENT_IN_TEXT_SIZES: f32 = 1.2;
const BLOCK_QUOTE_INSET_IN_TEXT_SIZES: f32 = 1.5;
const LIST_INSET_IN_TEXT_SIZES: f32 = 2.0;
const GAP_AFTER_MARKER_IN_TEXT_SIZES: f32 = 0.4;
const LARGEST_INSET_IN_FRAME_WIDTHS: f32 = 0.125;
const BULLET: &str = "\u{2022}";
const CODE_SIZE_IN_TEXT_SIZES: f32 = 0.9;
const CHARACTER_THAT_MEASURES_CODE: &str = "m";
const GAP_BETWEEN_COLUMNS_IN_TEXT_SIZES: f32 = 1.0;
const CHARACTERS_OF_A_PICTURE: usize = 1;
const HORIZONTAL_RULE_IN_COLUMN_WIDTHS: f32 = 0.25;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PageSettings {
    pub window_width: Pixels,
    pub window_height: Pixels,
    pub line_spacing: f32,
    pub vertical_margin_in_lines: f32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Word {
    pub left: Pixels,
    pub width: Pixels,
    pub text: String,
    pub style: TextStyle,
    pub characters_of_the_chapter: Option<Range<CharacterCount>>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TextOfTheChapter {
    pub start: CharacterCount,
    pub text: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Line {
    pub top: Pixels,
    pub height: Pixels,
    pub start: CharacterCount,
    pub starts_a_block: bool,
    pub height_of_a_mark: Pixels,
    pub words: Vec<Word>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PlacedPicture {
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
    pub pictures: Vec<PlacedPicture>,
    pub horizontal_rules: Vec<HorizontalRule>,
    pub links: Vec<LinkOfThePage>,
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
        height_in_rows: usize,
        start: CharacterCount,
        starts_a_block: bool,
        words: Vec<Word>,
    },
    Picture {
        height_in_rows: usize,
        start: CharacterCount,
        picture: PlacedPicture,
    },
}

struct Geometry {
    column_left: Pixels,
    column_width: Pixels,
    text_size: Pixels,
    row_height: Pixels,
    line_spacing: f32,
    rows_on_a_page: usize,
    first_row_top: Pixels,
}

pub fn lay_out(
    chapter: &Chapter,
    column: Column,
    settings: &PageSettings,
    measurer: &dyn Measurer,
) -> Vec<Page> {
    let geometry = Geometry::new(column, settings);
    let mut flow = Flow::new(settings, &geometry, measurer, chapter.language.as_ref());
    flow.add_blocks(&chapter.blocks, geometry.column(), FirstParagraph::Indented);
    flow.drop_a_horizontal_rule_at_the_end();
    let mut pages = pages_of(flow.rows, &geometry);
    put_links_on_their_pages(&mut pages, &flow.links);
    pages
}

pub fn length_of(chapter: &Chapter) -> CharacterCount {
    CharacterCount(blocks_character_count(&chapter.blocks))
}

pub fn texts_of(chapter: &Chapter) -> Vec<TextOfTheChapter> {
    let mut texts = Vec::new();
    let mut characters = 0;
    add_texts_of_blocks(&chapter.blocks, &mut characters, &mut texts);
    texts
}

fn add_texts_of_blocks(
    blocks: &[Block],
    characters: &mut usize,
    texts: &mut Vec<TextOfTheChapter>,
) {
    for block in blocks {
        match block {
            Block::Heading(heading) => add_text_of_spans(&heading.spans, characters, texts),
            Block::Paragraph(paragraph) => add_text_of_spans(&paragraph.spans, characters, texts),
            Block::BlockQuote(quote) => add_texts_of_blocks(&quote.blocks, characters, texts),
            Block::List(list) => {
                for item in &list.items {
                    add_texts_of_blocks(&item.blocks, characters, texts);
                }
            }
            Block::CodeBlock(code) => {
                texts.push(TextOfTheChapter {
                    start: CharacterCount(*characters),
                    text: code.text.clone(),
                });
                *characters += code_character_count(code);
            }
            Block::Table(table) => {
                for cell in table.rows.iter().flat_map(|row| &row.cells) {
                    add_text_of_spans(&cell.spans, characters, texts);
                }
            }
            Block::Picture(picture) => *characters += picture_character_count(picture),
            Block::BlankLine | Block::HorizontalRule | Block::PageBreak => {}
        }
    }
}

fn add_text_of_spans(spans: &[Span], characters: &mut usize, texts: &mut Vec<TextOfTheChapter>) {
    texts.push(TextOfTheChapter {
        start: CharacterCount(*characters),
        text: spans.iter().map(|span| span.text.as_str()).collect(),
    });
    *characters += character_count_of(spans);
}

fn blocks_character_count(blocks: &[Block]) -> usize {
    blocks.iter().map(block_character_count).sum()
}

fn block_character_count(block: &Block) -> usize {
    match block {
        Block::Heading(heading) => character_count_of(&heading.spans),
        Block::Paragraph(paragraph) => character_count_of(&paragraph.spans),
        Block::BlockQuote(quote) => blocks_character_count(&quote.blocks),
        Block::List(list) => list
            .items
            .iter()
            .map(|item| blocks_character_count(&item.blocks))
            .sum(),
        Block::CodeBlock(code) => code_character_count(code),
        Block::Table(table) => table
            .rows
            .iter()
            .flat_map(|row| &row.cells)
            .map(|cell| character_count_of(&cell.spans))
            .sum(),
        Block::Picture(picture) => picture_character_count(picture),
        Block::BlankLine | Block::HorizontalRule | Block::PageBreak => 0,
    }
}

fn code_character_count(code: &CodeBlock) -> usize {
    code.text.chars().count()
}

fn picture_character_count(picture: &Picture) -> usize {
    if picture.file.is_some() || picture.description.is_some() {
        CHARACTERS_OF_A_PICTURE
    } else {
        0
    }
}

pub fn column_of_window(
    window_width: Pixels,
    text_size: Pixels,
    width_in_characters: usize,
    measurer: &dyn Measurer,
) -> Column {
    let character_width = measurer.width_of(LOWERCASE_ALPHABET, TextStyle::reading(text_size))
        / LOWERCASE_ALPHABET.len() as f32;
    let widest_column = window_width - character_width * (2.0 * LEAST_SIDE_MARGIN_IN_CHARACTERS);
    Column {
        width: (character_width * width_in_characters as f32)
            .min(widest_column)
            .max(character_width),
        text_size,
    }
}

pub fn lay_out_notice(
    notice: &str,
    column: Column,
    settings: &PageSettings,
    measurer: &dyn Measurer,
) -> Vec<Page> {
    let geometry = Geometry::new(column, settings);
    let mut flow = Flow::new(settings, &geometry, measurer, None);
    flow.add_grey_centred_text(notice, geometry.column());
    let rows_above = geometry.rows_on_a_page.saturating_sub(flow.rows.len()) / 2;
    let mut pages = pages_of(flow.rows, &geometry);
    pages.truncate(1);
    for line in pages.iter_mut().flat_map(|page| &mut page.lines) {
        line.top += geometry.row_height * rows_above as f32;
    }
    if pages.is_empty() {
        pages.push(Page::default());
    }
    pages
}

pub fn rows_on_a_page(text_size: Pixels, settings: &PageSettings) -> usize {
    let row_height = text_size * settings.line_spacing;
    let margin = row_height * settings.vertical_margin_in_lines;
    (((settings.window_height - margin * 2.0) / row_height).floor() as usize).max(1)
}

pub fn page_holding(pages: &[Page], characters_from_chapter_start: CharacterCount) -> usize {
    pages
        .iter()
        .rposition(|page| page.start <= characters_from_chapter_start)
        .unwrap_or(0)
}

impl Geometry {
    fn new(column: Column, settings: &PageSettings) -> Geometry {
        let row_height = column.text_size * settings.line_spacing;
        let rows_on_a_page = rows_on_a_page(column.text_size, settings);
        Geometry {
            column_left: (settings.window_width - column.width) / 2.0,
            column_width: column.width,
            text_size: column.text_size,
            row_height,
            line_spacing: settings.line_spacing,
            rows_on_a_page,
            first_row_top: (settings.window_height - row_height * rows_on_a_page as f32) / 2.0,
        }
    }

    fn column(&self) -> Frame {
        Frame {
            left: self.column_left,
            width: self.column_width,
        }
    }

    fn page_height(&self) -> Pixels {
        self.row_height * self.rows_on_a_page as f32
    }
}

fn heading_size_in_text_sizes(level: HeadingLevel) -> f32 {
    match level {
        HeadingLevel::One => 1.6,
        HeadingLevel::Two => 1.35,
        HeadingLevel::Three => 1.15,
        HeadingLevel::Four | HeadingLevel::Five | HeadingLevel::Six => 1.0,
    }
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
    spans: &'a [Span],
    size: Pixels,
    is_bold: bool,
    tone: Tone,
    alignment: LineAlignment,
    first_line_indent: Pixels,
}

struct Flow<'a> {
    settings: &'a PageSettings,
    geometry: &'a Geometry,
    line_breaker: LineBreaker<'a>,
    rows: Vec<Row>,
    links: Vec<LinkOfThePage>,
    characters: CharacterCount,
    open_lists: usize,
    row_count_after_the_last_heading: Option<usize>,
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
        settings: &'a PageSettings,
        geometry: &'a Geometry,
        measurer: &'a dyn Measurer,
        language: Option<&LanguageTag>,
    ) -> Flow<'a> {
        Flow {
            settings,
            geometry,
            line_breaker: LineBreaker {
                measurer,
                hyphenator: Hyphenator::for_language(language),
            },
            rows: Vec::new(),
            links: Vec::new(),
            characters: CharacterCount(0),
            open_lists: 0,
            row_count_after_the_last_heading: None,
        }
    }

    fn add_blocks(&mut self, blocks: &[Block], frame: Frame, first_paragraph: FirstParagraph) {
        let first_block_with_content = blocks
            .iter()
            .position(|block| !matches!(block, Block::BlankLine | Block::PageBreak));
        for (index, block) in blocks.iter().enumerate() {
            match block {
                Block::Heading(heading) => {
                    self.drop_a_horizontal_rule_at_the_end();
                    self.add_gap();
                    self.add_text(
                        TextBlock {
                            spans: &heading.spans,
                            size: self.geometry.text_size
                                * heading_size_in_text_sizes(heading.level),
                            is_bold: true,
                            tone: Tone::Text,
                            alignment: match heading.alignment {
                                Alignment::Start => LineAlignment::Start,
                                Alignment::Centred => LineAlignment::Centred,
                                Alignment::End => LineAlignment::End,
                            },
                            first_line_indent: Pixels::ZERO,
                        },
                        frame,
                    );
                    self.row_count_after_the_last_heading = Some(self.rows.len());
                    self.add_gap();
                }
                Block::Paragraph(paragraph) => {
                    let sits_beside_marker = Some(index) == first_block_with_content
                        && first_paragraph == FirstParagraph::BesideMarker;
                    let is_indented =
                        paragraph.alignment == Alignment::Start && !sits_beside_marker;
                    self.add_text(
                        TextBlock {
                            spans: &paragraph.spans,
                            size: self.geometry.text_size,
                            is_bold: false,
                            tone: Tone::Text,
                            alignment: match paragraph.alignment {
                                Alignment::Start => LineAlignment::Justified,
                                Alignment::Centred => LineAlignment::Centred,
                                Alignment::End => LineAlignment::End,
                            },
                            first_line_indent: if is_indented {
                                self.geometry.text_size * FIRST_LINE_INDENT_IN_TEXT_SIZES
                            } else {
                                Pixels::ZERO
                            },
                        },
                        frame,
                    );
                }
                Block::BlockQuote(quote) => {
                    let inset = self.inset_of(frame, BLOCK_QUOTE_INSET_IN_TEXT_SIZES);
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
                    self.drop_a_horizontal_rule_at_the_end();
                    self.rows.push(Row::PageBreak);
                }
            }
        }
    }

    fn add_horizontal_rule(&mut self, frame: Frame) {
        let row_count_before_a_gap = match self.rows.last() {
            Some(Row::Gap) => self.rows.len() - 1,
            _ => self.rows.len(),
        };
        let follows_a_heading =
            self.row_count_after_the_last_heading == Some(row_count_before_a_gap);
        let follows_what_takes_it_in = matches!(
            self.rows[..row_count_before_a_gap].last(),
            None | Some(Row::PageBreak | Row::HorizontalRule { .. })
        );
        if follows_a_heading || follows_what_takes_it_in {
            return;
        }
        self.rows.truncate(row_count_before_a_gap);
        let width =
            (self.geometry.column_width * HORIZONTAL_RULE_IN_COLUMN_WIDTHS).min(frame.width);
        self.rows.push(Row::HorizontalRule {
            start: self.characters,
            left: frame.left + (frame.width - width) / 2.0,
            width,
        });
    }

    fn drop_a_horizontal_rule_at_the_end(&mut self) {
        if matches!(self.rows.last(), Some(Row::HorizontalRule { .. })) {
            self.rows.pop();
        }
    }

    fn add_code(&mut self, code: &CodeBlock, frame: Frame) {
        let style = TextStyle {
            typeface: Typeface::Code,
            ..TextStyle::reading(self.geometry.text_size * CODE_SIZE_IN_TEXT_SIZES)
        };
        let measurer = self.line_breaker.measurer;
        let character_width = measurer.width_of(CHARACTER_THAT_MEASURES_CODE, style);
        let characters_on_a_line = (frame.width / character_width).floor() as usize;
        self.add_gap();
        for (index, line) in wrapped_lines(&code.text, characters_on_a_line)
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
                    characters_of_the_chapter: Some(
                        start..CharacterCount(start.0 + line.text.chars().count()),
                    ),
                    text: line.text,
                    style,
                }]
            };
            self.rows.push(Row::Text {
                height_in_rows: 1,
                start,
                starts_a_block: index == 0,
                words,
            });
        }
        self.add_gap();
        self.characters.0 += code_character_count(code);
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
        let mut natural_widths = vec![Pixels::ZERO; column_count];
        let mut narrowest_widths = vec![Pixels::ZERO; column_count];
        let mut words_of_rows = Vec::new();
        for row in &table.rows {
            let mut words_of_cells = Vec::new();
            for (column, cell) in row.cells.iter().enumerate() {
                let words = self
                    .line_breaker
                    .words_of(&cell.spans, style, self.characters);
                add_links_of(&cell.spans, self.characters, &mut self.links);
                self.characters.0 += character_count_of(&cell.spans);
                let mut natural_width = space_width * words.len().saturating_sub(1) as f32;
                for word in &words {
                    natural_width += word.width();
                    narrowest_widths[column] = narrowest_widths[column].max(word.width());
                }
                natural_widths[column] = natural_widths[column].max(natural_width);
                words_of_cells.push(words);
            }
            words_of_rows.push(words_of_cells);
        }
        let gap_between_columns = self.geometry.text_size * GAP_BETWEEN_COLUMNS_IN_TEXT_SIZES;
        let room = frame.width - gap_between_columns * column_count.saturating_sub(1) as f32;
        let widths = column_widths(&natural_widths, &narrowest_widths, room);
        self.add_gap();
        for (row, words_of_cells) in table.rows.iter().zip(words_of_rows) {
            let mut lines_of_row: Vec<(CharacterCount, Vec<Word>)> = Vec::new();
            let mut left = frame.left;
            for ((cell, words), width) in row.cells.iter().zip(words_of_cells).zip(&widths) {
                let direction =
                    direction_of_block(cell.spans.iter().map(|span| span.text.as_str()));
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
                    let words = place_words(line, line_frame, alignment, space_width, direction);
                    match lines_of_row.get_mut(index) {
                        Some((_, words_of_line)) => words_of_line.extend(words),
                        None => lines_of_row.push((start, words)),
                    }
                }
                left += *width + gap_between_columns;
            }
            for (index, (start, words)) in lines_of_row.into_iter().enumerate() {
                self.rows.push(Row::Text {
                    height_in_rows: 1,
                    start,
                    starts_a_block: index == 0,
                    words,
                });
            }
        }
        self.add_gap();
    }

    fn add_picture(&mut self, picture: &Picture, frame: Frame) {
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
                let height_in_rows = ((height / self.geometry.row_height).ceil() as usize)
                    .clamp(1, self.geometry.rows_on_a_page);
                let description_if_it_cannot_be_shown = picture
                    .description
                    .as_deref()
                    .map(|description| self.one_grey_centred_line(description, frame, start));
                self.add_gap();
                self.rows.push(Row::Picture {
                    height_in_rows,
                    start,
                    picture: PlacedPicture {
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
                        start: start_of_line,
                        ..
                    } = row
                    {
                        *start_of_line = start;
                    }
                }
            }
            (None, None) => return,
        }
        self.characters = CharacterCount(start.0 + picture_character_count(picture));
    }

    fn one_grey_centred_line(&self, text: &str, frame: Frame, start: CharacterCount) -> Line {
        let style = TextStyle {
            tone: Tone::Grey,
            ..TextStyle::reading(self.geometry.text_size)
        };
        let spans = [Span {
            text: text.to_string(),
            is_italic: false,
            is_bold: false,
            link: None,
        }];
        let line = BrokenLine {
            words: self.line_breaker.words_of(&spans, style, start),
            is_last_of_block: true,
        };
        let line_frame = LineFrame {
            left: frame.left,
            width: frame.width,
        };
        let space_width = self.line_breaker.measurer.width_of(" ", style);
        let direction = direction_of_block([text]);
        let mut words = place_words(
            line,
            line_frame,
            LineAlignment::Centred,
            space_width,
            direction,
        );
        hold_no_characters_of_the_chapter(&mut words);
        Line {
            top: Pixels::ZERO,
            height: self.geometry.row_height,
            start,
            starts_a_block: true,
            height_of_a_mark: self.geometry.row_height,
            words,
        }
    }

    fn add_grey_centred_text(&mut self, text: &str, frame: Frame) {
        let spans = [Span {
            text: text.to_string(),
            is_italic: false,
            is_bold: false,
            link: None,
        }];
        let row_count_before = self.rows.len();
        self.add_text(
            TextBlock {
                spans: &spans,
                size: self.geometry.text_size,
                is_bold: false,
                tone: Tone::Grey,
                alignment: LineAlignment::Centred,
                first_line_indent: Pixels::ZERO,
            },
            frame,
        );
        for row in &mut self.rows[row_count_before..] {
            if let Row::Text { words, .. } = row {
                hold_no_characters_of_the_chapter(words);
            }
        }
    }

    fn add_list_item(&mut self, item: &ListItem, marker: &str, frame: Frame) {
        let inset = self.inset_of(frame, LIST_INSET_IN_TEXT_SIZES);
        let item_frame = frame.inset_by(inset, Pixels::ZERO);
        let row_count_before = self.rows.len();
        self.add_blocks(&item.blocks, item_frame, FirstParagraph::BesideMarker);
        let style = TextStyle::reading(self.geometry.text_size);
        let width = self.line_breaker.measurer.width_of(marker, style);
        let gap_after_marker = self.geometry.text_size * GAP_AFTER_MARKER_IN_TEXT_SIZES;
        let first_line_of_item =
            self.rows[row_count_before..]
                .iter_mut()
                .find_map(|row| match row {
                    Row::Text { words, .. } => Some(words),
                    Row::Gap
                    | Row::PageBreak
                    | Row::HorizontalRule { .. }
                    | Row::Picture { .. } => None,
                });
        if let Some(words) = first_line_of_item {
            words.insert(
                0,
                Word {
                    left: item_frame.left - gap_after_marker - width,
                    width,
                    text: marker.to_string(),
                    style,
                    characters_of_the_chapter: None,
                },
            );
        }
    }

    fn inset_of(&self, frame: Frame, inset_in_text_sizes: f32) -> Pixels {
        (self.geometry.text_size * inset_in_text_sizes)
            .min(frame.width * LARGEST_INSET_IN_FRAME_WIDTHS)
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
        let space_width = self.line_breaker.measurer.width_of(
            " ",
            TextStyle {
                is_bold: block.is_bold,
                ..style
            },
        );
        let direction = direction_of_block(block.spans.iter().map(|span| span.text.as_str()));
        let words = self
            .line_breaker
            .words_of(block.spans, style, self.characters);
        let lines = self.line_breaker.break_into_lines(
            words,
            LineWidths {
                first: frame.width - block.first_line_indent,
                rest: frame.width,
            },
            space_width,
        );
        let height_in_rows = ((block.size * self.settings.line_spacing / self.geometry.row_height)
            .ceil() as usize)
            .max(1);
        let mut is_first_line_of_the_block = true;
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
            self.rows.push(Row::Text {
                height_in_rows,
                start,
                starts_a_block: is_first_line_of_the_block,
                words: place_words(line, line_frame, block.alignment, space_width, direction),
            });
            is_first_line_of_the_block = false;
        }
        add_links_of(block.spans, self.characters, &mut self.links);
        self.characters.0 += character_count_of(block.spans);
    }
}

fn hold_no_characters_of_the_chapter(words: &mut [Word]) {
    for word in words {
        word.characters_of_the_chapter = None;
    }
}

fn character_count_of(spans: &[Span]) -> usize {
    spans.iter().map(|span| span.text.chars().count()).sum()
}

fn pages_of(rows: Vec<Row>, geometry: &Geometry) -> Vec<Page> {
    let mut pages: Vec<Page> = Vec::new();
    let mut open_page: Option<Page> = None;
    let mut used_rows = 0;
    for row in rows {
        let (height_in_rows, start) = match &row {
            Row::Gap => {
                if open_page.is_some() {
                    used_rows += 1;
                }
                continue;
            }
            Row::PageBreak => {
                pages.extend(open_page.take());
                continue;
            }
            Row::HorizontalRule { start, .. } => (1, *start),
            Row::Text {
                height_in_rows,
                start,
                ..
            }
            | Row::Picture {
                height_in_rows,
                start,
                ..
            } => (*height_in_rows, *start),
        };
        if used_rows + height_in_rows > geometry.rows_on_a_page {
            pages.extend(open_page.take());
        }
        let page = open_page.get_or_insert_with(|| {
            used_rows = 0;
            Page {
                start,
                ..Page::default()
            }
        });
        let top = geometry.first_row_top + geometry.row_height * used_rows as f32;
        let height = geometry.row_height * height_in_rows as f32;
        match row {
            Row::Gap | Row::PageBreak => {}
            Row::HorizontalRule { left, width, .. } => page.horizontal_rules.push(HorizontalRule {
                left,
                vertical_centre: top + height / 2.0,
                width,
            }),
            Row::Text {
                words,
                starts_a_block,
                ..
            } => page.lines.push(Line {
                top,
                height,
                start,
                starts_a_block,
                height_of_a_mark: words
                    .iter()
                    .map(|word| word.style.size * geometry.line_spacing)
                    .fold(geometry.row_height, Pixels::max)
                    .min(height),
                words,
            }),
            Row::Picture { picture, .. } => page.pictures.push(PlacedPicture {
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
        used_rows += height_in_rows;
    }
    pages.extend(open_page);
    pages
}

#[cfg(test)]
mod tests;
