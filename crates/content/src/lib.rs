mod pixels;

pub use pixels::Pixels;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Column {
    pub width: Pixels,
    pub text_size: Pixels,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Chapter {
    pub language: Option<LanguageTag>,
    pub blocks: Vec<Block>,
    pub anchors: Vec<Anchor>,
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

#[cfg(test)]
mod tests;
