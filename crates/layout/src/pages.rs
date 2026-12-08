use content::{Block, Chapter, CharacterCount, HeadingLevel};

use crate::line_breaking::{break_into_lines, words_of};
use crate::{Measurer, Pixels, TextStyle};

const LOWERCASE_ALPHABET: &str = "abcdefghijklmnopqrstuvwxyz";
const LEAST_SIDE_MARGIN_IN_CHARACTERS: f32 = 2.0;
const FIRST_LINE_INDENT_IN_TEXT_SIZES: f32 = 1.2;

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
    let rows = rows_of(chapter, settings, &geometry, measurer);
    let mut pages = pages_of(rows, &geometry);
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

fn rows_of(
    chapter: &Chapter,
    settings: &PageSettings,
    geometry: &Geometry,
    measurer: &dyn Measurer,
) -> Vec<Row> {
    let mut rows = Vec::new();
    let mut characters = CharacterCount(0);
    let mut follows_heading = true;
    for block in &chapter.blocks {
        let (size, indent, is_heading) = match block {
            Block::Heading(heading) => (
                settings.text_size * heading_size_in_text_sizes(heading.level),
                Pixels::ZERO,
                true,
            ),
            Block::Paragraph(_) if follows_heading => (settings.text_size, Pixels::ZERO, false),
            Block::Paragraph(_) => (
                settings.text_size,
                settings.text_size * FIRST_LINE_INDENT_IN_TEXT_SIZES,
                false,
            ),
        };
        let space_style = TextStyle {
            size,
            is_italic: false,
            is_bold: is_heading,
        };
        let words = words_of(block.spans(), size, characters, measurer);
        let lines = break_into_lines(
            words,
            geometry.column_width,
            indent,
            measurer.width_of(" ", space_style),
        );
        let height_in_rows =
            ((size * settings.line_spacing / geometry.row_height).ceil() as usize).max(1);
        if is_heading {
            rows.push(Row::Gap);
        }
        for line in lines {
            rows.push(Row::Text {
                height_in_rows,
                start: line.start,
                words: line
                    .pieces
                    .into_iter()
                    .map(|(left, piece)| Word {
                        left: geometry.column_left + left,
                        text: piece.text,
                        style: piece.style,
                    })
                    .collect(),
            });
        }
        if is_heading {
            rows.push(Row::Gap);
        }
        follows_heading = is_heading;
        characters.0 += block
            .spans()
            .iter()
            .map(|span| span.text.chars().count())
            .sum::<usize>();
    }
    rows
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
