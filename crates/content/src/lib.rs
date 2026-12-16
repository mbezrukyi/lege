mod pixels;

use std::iter::Sum;
use std::ops::{Add, AddAssign};

pub use pixels::Pixels;

const CHARACTERS_OF_A_PICTURE: CharacterCount = CharacterCount(1);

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
    pub characters_from_chapter_start: CharacterCount,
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
    pub spans: Vec<Span>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Paragraph {
    pub alignment: Alignment,
    pub spans: Vec<Span>,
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
    pub characters_from_chapter_start: CharacterCount,
}

impl Chapter {
    pub fn length(&self) -> CharacterCount {
        length_of_blocks(&self.blocks)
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
            Block::Heading(heading) => length_of(&heading.spans),
            Block::Paragraph(paragraph) => length_of(&paragraph.spans),
            Block::BlockQuote(quote) => length_of_blocks(&quote.blocks),
            Block::List(list) => list
                .items
                .iter()
                .map(|item| length_of_blocks(&item.blocks))
                .sum(),
            Block::CodeBlock(code) => code.length(),
            Block::Table(table) => table
                .rows
                .iter()
                .flat_map(|row| &row.cells)
                .map(|cell| length_of(&cell.spans))
                .sum(),
            Block::Picture(picture) => picture.length(),
            Block::BlankLine | Block::HorizontalRule | Block::PageBreak => CharacterCount(0),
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
            CHARACTERS_OF_A_PICTURE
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

pub fn length_of(spans: &[Span]) -> CharacterCount {
    CharacterCount(spans.iter().map(|span| span.text.chars().count()).sum())
}

fn length_of_blocks(blocks: &[Block]) -> CharacterCount {
    blocks.iter().map(Block::length).sum()
}

fn add_block_texts(blocks: &[Block], characters: &mut CharacterCount, texts: &mut Vec<BlockText>) {
    for block in blocks {
        match block {
            Block::Heading(heading) => add_text_of_spans(&heading.spans, characters, texts),
            Block::Paragraph(paragraph) => add_text_of_spans(&paragraph.spans, characters, texts),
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
                    add_text_of_spans(&cell.spans, characters, texts);
                }
            }
            Block::Picture(picture) => *characters += picture.length(),
            Block::BlankLine | Block::HorizontalRule | Block::PageBreak => {}
        }
    }
}

fn add_text_of_spans(spans: &[Span], characters: &mut CharacterCount, texts: &mut Vec<BlockText>) {
    texts.push(BlockText {
        start: *characters,
        text: spans.iter().map(|span| span.text.as_str()).collect(),
    });
    *characters += length_of(spans);
}

#[cfg(test)]
mod tests;
