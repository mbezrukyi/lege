mod pixels;

use std::iter::Sum;
use std::ops::{Add, AddAssign};

pub use pixels::Pixels;

const PICTURE_LENGTH: CharacterCount = CharacterCount(1);
pub const OBJECT_REPLACEMENT_CHARACTER: char = '\u{fffc}';

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Chapter {
    pub language: Option<LanguageTag>,
    pub blocks: Vec<Block>,
    pub anchors: Vec<Anchor>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BlockText {
    pub start: CharacterCount,
    pub text: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Anchor {
    pub name: AnchorName,
    pub distance_from_chapter_start: CharacterCount,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AnchorName(pub String);

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WebAddress(pub String);

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LinkTarget {
    Web(WebAddress),
    InBook {
        chapter: ChapterIndex,
        anchor: Option<AnchorName>,
    },
    Missing,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LanguageTag(pub String);

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Block {
    Heading(Heading),
    Paragraph(Paragraph),
    BlockQuote(BlockQuote),
    List(List),
    CodeBlock(CodeBlock),
    Table(Table),
    Picture(Picture),
    BlankLine,
    HorizontalRule,
    PageBreak,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Heading {
    pub level: HeadingLevel,
    pub alignment: Alignment,
    pub inlines: Vec<Inline>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Paragraph {
    pub alignment: Alignment,
    pub inlines: Vec<Inline>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Inline {
    Text(Span),
    Picture(Picture),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BlockQuote {
    pub blocks: Vec<Block>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct List {
    pub kind: ListKind,
    pub items: Vec<ListItem>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ListKind {
    Bulleted,
    Numbered,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ListItem {
    pub blocks: Vec<Block>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CodeBlock {
    pub text: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Table {
    pub rows: Vec<TableRow>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TableRow {
    pub cells: Vec<TableCell>,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct TableCell {
    pub alignment: Alignment,
    pub spans: Vec<Span>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Picture {
    pub file: Option<PictureFile>,
    pub description: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PictureFile {
    pub href: PictureHref,
    pub size: PictureSize,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct PictureHref(pub String);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PictureSize {
    pub width: u32,
    pub height: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Alignment {
    #[default]
    Start,
    Centred,
    End,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum HeadingLevel {
    One,
    Two,
    Three,
    Four,
    Five,
    Six,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Span {
    pub text: String,
    pub is_italic: bool,
    pub is_bold: bool,
    pub link: Option<LinkTarget>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
pub struct ChapterIndex(pub usize);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
pub struct CharacterCount(pub usize);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
pub struct Place {
    pub chapter: ChapterIndex,
    pub distance_from_chapter_start: CharacterCount,
}

impl Chapter {
    pub fn length(&self) -> CharacterCount {
        blocks_length(&self.blocks)
    }

    pub fn block_texts(&self) -> Vec<BlockText> {
        let mut texts = Vec::new();
        let mut characters = CharacterCount(0);
        add_block_texts(&self.blocks, &mut characters, &mut texts);
        texts
    }
}

impl Block {
    pub fn length(&self) -> CharacterCount {
        match self {
            Block::Heading(heading) => length_of(&heading.inlines),
            Block::Paragraph(paragraph) => length_of(&paragraph.inlines),
            Block::BlockQuote(quote) => blocks_length(&quote.blocks),
            Block::List(list) => list
                .items
                .iter()
                .map(|item| blocks_length(&item.blocks))
                .sum(),
            Block::CodeBlock(code) => code.length(),
            Block::Table(table) => table
                .rows
                .iter()
                .flat_map(|row| &row.cells)
                .map(TableCell::length)
                .sum(),
            Block::Picture(picture) => picture.length(),
            Block::BlankLine | Block::HorizontalRule | Block::PageBreak => CharacterCount(0),
        }
    }
}

impl TableCell {
    pub fn length(&self) -> CharacterCount {
        self.spans.iter().map(Span::length).sum()
    }
}

impl Span {
    pub fn length(&self) -> CharacterCount {
        CharacterCount(self.text.chars().count())
    }
}

impl Inline {
    pub fn length(&self) -> CharacterCount {
        match self {
            Inline::Text(span) => span.length(),
            Inline::Picture(picture) => picture.length(),
        }
    }
}

impl CodeBlock {
    pub fn length(&self) -> CharacterCount {
        CharacterCount(self.text.chars().count())
    }
}

impl Picture {
    pub fn length(&self) -> CharacterCount {
        if self.file.is_some() || self.description.is_some() {
            PICTURE_LENGTH
        } else {
            CharacterCount(0)
        }
    }
}

impl Add for CharacterCount {
    type Output = CharacterCount;

    fn add(self, other: CharacterCount) -> CharacterCount {
        CharacterCount(self.0 + other.0)
    }
}

impl AddAssign for CharacterCount {
    fn add_assign(&mut self, other: CharacterCount) {
        self.0 += other.0;
    }
}

impl Sum for CharacterCount {
    fn sum<I: Iterator<Item = CharacterCount>>(counts: I) -> CharacterCount {
        CharacterCount(counts.map(|count| count.0).sum())
    }
}

pub fn length_of(inlines: &[Inline]) -> CharacterCount {
    inlines.iter().map(Inline::length).sum()
}

fn blocks_length(blocks: &[Block]) -> CharacterCount {
    blocks.iter().map(Block::length).sum()
}

fn add_block_texts(blocks: &[Block], characters: &mut CharacterCount, texts: &mut Vec<BlockText>) {
    for block in blocks {
        match block {
            Block::Heading(heading) => add_inlines_text(&heading.inlines, characters, texts),
            Block::Paragraph(paragraph) => add_inlines_text(&paragraph.inlines, characters, texts),
            Block::BlockQuote(quote) => add_block_texts(&quote.blocks, characters, texts),
            Block::List(list) => {
                for item in &list.items {
                    add_block_texts(&item.blocks, characters, texts);
                }
            }
            Block::CodeBlock(code) => {
                texts.push(BlockText {
                    start: *characters,
                    text: code.text.clone(),
                });
                *characters += code.length();
            }
            Block::Table(table) => {
                for cell in table.rows.iter().flat_map(|row| &row.cells) {
                    texts.push(BlockText {
                        start: *characters,
                        text: cell.spans.iter().map(|span| span.text.as_str()).collect(),
                    });
                    *characters += cell.length();
                }
            }
            Block::Picture(picture) => *characters += picture.length(),
            Block::BlankLine | Block::HorizontalRule | Block::PageBreak => {}
        }
    }
}

fn add_inlines_text(
    inlines: &[Inline],
    characters: &mut CharacterCount,
    texts: &mut Vec<BlockText>,
) {
    let mut text = String::new();
    for inline in inlines {
        match inline {
            Inline::Text(span) => text.push_str(&span.text),
            Inline::Picture(picture) => {
                for _ in 0..picture.length().0 {
                    text.push(OBJECT_REPLACEMENT_CHARACTER);
                }
            }
        }
    }
    texts.push(BlockText {
        start: *characters,
        text,
    });
    *characters += length_of(inlines);
}

#[cfg(test)]
mod tests;
