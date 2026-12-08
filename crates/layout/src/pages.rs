use content::{Alignment, Block, Chapter, CharacterCount, HeadingLevel, ListItem, ListKind, Span};

use crate::hyphenation::Hyphenator;
use crate::justification::{LineAlignment, LineFrame, place_words};
use crate::line_breaking::{LineBreaker, LineWidths};
use crate::{Measurer, Pixels, TextStyle};

const LOWERCASE_ALPHABET: &str = "abcdefghijklmnopqrstuvwxyz";
const LEAST_SIDE_MARGIN_IN_CHARACTERS: f32 = 2.0;
const FIRST_LINE_INDENT_IN_TEXT_SIZES: f32 = 1.2;
const BLOCK_QUOTE_INSET_IN_TEXT_SIZES: f32 = 1.5;
const LIST_INSET_IN_TEXT_SIZES: f32 = 2.0;
const GAP_AFTER_MARKER_IN_TEXT_SIZES: f32 = 0.4;
const LARGEST_INSET_IN_FRAME_WIDTHS: f32 = 0.125;
const BULLET: &str = "\u{2022}";

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PageSettings {
    pub window_width: Pixels,
    pub window_height: Pixels,
    pub text_size: Pixels,
    pub line_spacing: f32,
    pub column_width_in_characters: usize,
    pub vertical_margin_in_lines: f32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Word {
    pub left: Pixels,
    pub width: Pixels,
    pub text: String,
    pub style: TextStyle,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Line {
    pub top: Pixels,
    pub height: Pixels,
    pub start: CharacterCount,
    pub words: Vec<Word>,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Page {
    pub start: CharacterCount,
    pub lines: Vec<Line>,
}

enum Row {
    Gap,
    Text {
        height_in_rows: usize,
        start: CharacterCount,
        words: Vec<Word>,
    },
}

struct Geometry {
    column_left: Pixels,
    column_width: Pixels,
    row_height: Pixels,
    rows_on_a_page: usize,
    first_row_top: Pixels,
}

pub fn lay_out(chapter: &Chapter, settings: &PageSettings, measurer: &dyn Measurer) -> Vec<Page> {
    let geometry = Geometry::new(settings, measurer);
    let mut flow = Flow {
        settings,
        geometry: &geometry,
        line_breaker: LineBreaker {
            measurer,
            hyphenator: Hyphenator::for_language(chapter.language.as_ref()),
        },
        rows: Vec::new(),
        characters: CharacterCount(0),
        open_lists: 0,
    };
    let column = Frame {
        left: geometry.column_left,
        width: geometry.column_width,
    };
    flow.add_blocks(&chapter.blocks, column, FirstParagraph::Indented);
    let mut pages = pages_of(flow.rows, &geometry);
    if pages.is_empty() {
        pages.push(Page::default());
    }
    pages
}

pub fn page_holding(pages: &[Page], characters_from_chapter_start: CharacterCount) -> usize {
    pages
        .iter()
        .rposition(|page| page.start <= characters_from_chapter_start)
        .unwrap_or(0)
}

impl Geometry {
    fn new(settings: &PageSettings, measurer: &dyn Measurer) -> Geometry {
        let body = TextStyle {
            size: settings.text_size,
            is_italic: false,
            is_bold: false,
        };
        let character_width =
            measurer.width_of(LOWERCASE_ALPHABET, body) / LOWERCASE_ALPHABET.len() as f32;
        let widest_column =
            settings.window_width - character_width * (2.0 * LEAST_SIDE_MARGIN_IN_CHARACTERS);
        let column_width = (character_width * settings.column_width_in_characters as f32)
            .min(widest_column)
            .max(character_width);
        let row_height = settings.text_size * settings.line_spacing;
        let margin = row_height * settings.vertical_margin_in_lines;
        let rows_on_a_page =
            (((settings.window_height - margin * 2.0) / row_height).floor() as usize).max(1);
        Geometry {
            column_left: (settings.window_width - column_width) / 2.0,
            column_width,
            row_height,
            rows_on_a_page,
            first_row_top: (settings.window_height - row_height * rows_on_a_page as f32) / 2.0,
        }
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
    alignment: LineAlignment,
    first_line_indent: Pixels,
}

struct Flow<'a> {
    settings: &'a PageSettings,
    geometry: &'a Geometry,
    line_breaker: LineBreaker<'a>,
    rows: Vec<Row>,
    characters: CharacterCount,
    open_lists: usize,
}

impl Frame {
    fn inset_by(self, left: Pixels, right: Pixels) -> Frame {
        Frame {
            left: self.left + left,
            width: self.width - left - right,
        }
    }
}

impl Flow<'_> {
    fn add_blocks(&mut self, blocks: &[Block], frame: Frame, first_paragraph: FirstParagraph) {
        for (index, block) in blocks.iter().enumerate() {
            match block {
                Block::Heading(heading) => {
                    self.add_gap();
                    self.add_text(
                        TextBlock {
                            spans: &heading.spans,
                            size: self.settings.text_size
                                * heading_size_in_text_sizes(heading.level),
                            is_bold: true,
                            alignment: match heading.alignment {
                                Alignment::Start => LineAlignment::Start,
                                Alignment::Centred => LineAlignment::Centred,
                                Alignment::End => LineAlignment::End,
                            },
                            first_line_indent: Pixels::ZERO,
                        },
                        frame,
                    );
                    self.add_gap();
                }
                Block::Paragraph(paragraph) => {
                    let sits_beside_marker =
                        index == 0 && first_paragraph == FirstParagraph::BesideMarker;
                    let is_indented =
                        paragraph.alignment == Alignment::Start && !sits_beside_marker;
                    self.add_text(
                        TextBlock {
                            spans: &paragraph.spans,
                            size: self.settings.text_size,
                            is_bold: false,
                            alignment: match paragraph.alignment {
                                Alignment::Start => LineAlignment::Justified,
                                Alignment::Centred => LineAlignment::Centred,
                                Alignment::End => LineAlignment::End,
                            },
                            first_line_indent: if is_indented {
                                self.settings.text_size * FIRST_LINE_INDENT_IN_TEXT_SIZES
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
            }
        }
    }

    fn add_list_item(&mut self, item: &ListItem, marker: &str, frame: Frame) {
        let inset = self.inset_of(frame, LIST_INSET_IN_TEXT_SIZES);
        let item_frame = frame.inset_by(inset, Pixels::ZERO);
        let row_count_before = self.rows.len();
        self.add_blocks(&item.blocks, item_frame, FirstParagraph::BesideMarker);
        let style = TextStyle {
            size: self.settings.text_size,
            is_italic: false,
            is_bold: false,
        };
        let width = self.line_breaker.measurer.width_of(marker, style);
        let gap_after_marker = self.settings.text_size * GAP_AFTER_MARKER_IN_TEXT_SIZES;
        let first_line_of_item =
            self.rows[row_count_before..]
                .iter_mut()
                .find_map(|row| match row {
                    Row::Text { words, .. } => Some(words),
                    Row::Gap => None,
                });
        if let Some(words) = first_line_of_item {
            words.insert(
                0,
                Word {
                    left: item_frame.left - gap_after_marker - width,
                    width,
                    text: marker.to_string(),
                    style,
                },
            );
        }
    }

    fn inset_of(&self, frame: Frame, inset_in_text_sizes: f32) -> Pixels {
        (self.settings.text_size * inset_in_text_sizes)
            .min(frame.width * LARGEST_INSET_IN_FRAME_WIDTHS)
    }

    fn add_gap(&mut self) {
        if matches!(self.rows.last(), Some(Row::Text { .. })) {
            self.rows.push(Row::Gap);
        }
    }

    fn add_text(&mut self, block: TextBlock<'_>, frame: Frame) {
        let space_width = self.line_breaker.measurer.width_of(
            " ",
            TextStyle {
                size: block.size,
                is_italic: false,
                is_bold: block.is_bold,
            },
        );
        let words = self
            .line_breaker
            .words_of(block.spans, block.size, self.characters);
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
                left: frame.left + indent,
                width: frame.width - indent,
            };
            self.rows.push(Row::Text {
                height_in_rows,
                start,
                words: place_words(line, line_frame, block.alignment, space_width),
            });
        }
        self.characters.0 += block
            .spans
            .iter()
            .map(|span| span.text.chars().count())
            .sum::<usize>();
    }
}

fn pages_of(rows: Vec<Row>, geometry: &Geometry) -> Vec<Page> {
    let mut pages: Vec<Page> = Vec::new();
    let mut open_page: Option<Page> = None;
    let mut used_rows = 0;
    for row in rows {
        match row {
            Row::Gap => {
                if open_page.is_some() {
                    used_rows += 1;
                }
            }
            Row::Text {
                height_in_rows,
                start,
                words,
            } => {
                if used_rows + height_in_rows > geometry.rows_on_a_page {
                    pages.extend(open_page.take());
                }
                let page = open_page.get_or_insert_with(|| {
                    used_rows = 0;
                    Page {
                        start,
                        lines: Vec::new(),
                    }
                });
                let height = geometry.row_height * height_in_rows as f32;
                page.lines.push(Line {
                    top: geometry.first_row_top + geometry.row_height * used_rows as f32,
                    height,
                    start,
                    words,
                });
                used_rows += height_in_rows;
            }
        }
    }
    pages.extend(open_page);
    pages
}

#[cfg(test)]
mod tests;
