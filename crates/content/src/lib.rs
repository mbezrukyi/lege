mod pixels;
mod text_sizes;

use std::iter::Sum;
use std::ops::{Add, AddAssign, Range};

pub use pixels::Pixels;
pub use text_sizes::TextSizes;

pub const PICTURE_LENGTH: CharacterCount = CharacterCount(1);
pub const OBJECT_REPLACEMENT_CHARACTER: char = '\u{fffc}';

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Chapter {
    pub language: Option<LanguageTag>,
    pub blocks: Vec<Block>,
    pub anchors: Vec<Anchor>,
    pub links: Vec<LinkTarget>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BlockText {
    pub start: CharacterCount,
    pub pieces: Vec<TextPiece>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TextPiece {
    Letters(String),
    Picture { description: String },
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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LinkIndex(pub usize);

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LanguageTag(pub String);

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Block {
    pub style: BlockStyle,
    pub inside: Inside,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Inside {
    Blocks(Vec<Block>),
    Lines(Vec<Inline>),
    ListItem(ListItem),
    Table(Table),
    Picture(Picture),
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BlockStyle {
    pub margin: Sides<Length>,
    pub padding: Sides<Length>,
    pub border: Sides<Size>,
    pub text_indent: Length,
    pub alignment: Alignment,
    pub font_size: Size,
    pub line_height: LineHeight,
    pub width: Length,
    pub height: Length,
    pub white_space: WhiteSpace,
    pub break_before: Break,
    pub break_after: Break,
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Sides<T> {
    pub top: T,
    pub right: T,
    pub bottom: T,
    pub left: T,
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub enum Length {
    Pixels(Pixels),
    TextSizes(TextSizes),
    Percent(f32),
    #[default]
    Auto,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Size {
    Pixels(Pixels),
    TextSizes(TextSizes),
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub enum LineHeight {
    #[default]
    Normal,
    Factor(f32),
    Size(Size),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum WhiteSpace {
    #[default]
    Collapsed,
    Kept,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Break {
    #[default]
    Auto,
    Page,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Inline {
    Text(Span),
    Picture(Picture),
    LineBreak,
    Marker(Marker),
    AddedText(Span),
}

#[derive(Debug, Clone, PartialEq)]
pub struct ListItem {
    pub outside_marker: Option<Marker>,
    pub blocks: Vec<Block>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Marker {
    Text(Span),
    Picture(PictureFile),
}

#[derive(Debug, Clone, PartialEq)]
pub struct Table {
    pub rows: Vec<TableRow>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TableRow {
    pub cells: Vec<TableCell>,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct TableCell {
    pub alignment: Alignment,
    pub spans: Vec<Span>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Picture {
    pub file: Option<PictureFile>,
    pub description: Description,
    pub style: PictureStyle,
    pub link: Option<LinkIndex>,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum Description {
    #[default]
    Absent,
    Empty,
    Words(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Shown<'a> {
    File(&'a PictureFile),
    Words(&'a str),
    Frame,
    Rectangle,
    Space,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PictureStyle {
    pub width: Length,
    pub height: Length,
    pub min_width: Length,
    pub min_height: Length,
    pub max_width: Option<Length>,
    pub max_height: Option<Length>,
    pub vertical_align: VerticalAlign,
    pub font_size: Size,
    pub line_height: LineHeight,
    pub display: PictureDisplay,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PictureDisplay {
    #[default]
    Inline,
    InlineBlock,
    Block,
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub enum VerticalAlign {
    #[default]
    Baseline,
    Sub,
    Super,
    TextTop,
    TextBottom,
    Middle,
    Top,
    Bottom,
    Raised(Length),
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
    End,
    Left,
    Right,
    Centred,
    Justified,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Span {
    pub text: String,
    pub is_italic: bool,
    pub is_bold: bool,
    pub is_monospace: bool,
    pub size: Size,
    pub link: Option<LinkIndex>,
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

impl Size {
    pub const TEXT_SIZE: Size = Size::TextSizes(TextSizes(1.0));
}

impl Length {
    pub const ZERO: Length = Length::Pixels(Pixels::ZERO);
}

impl From<Size> for Length {
    fn from(size: Size) -> Length {
        match size {
            Size::Pixels(pixels) => Length::Pixels(pixels),
            Size::TextSizes(text_sizes) => Length::TextSizes(text_sizes),
        }
    }
}

impl<T: Copy> Sides<T> {
    pub fn all(value: T) -> Sides<T> {
        Sides {
            top: value,
            right: value,
            bottom: value,
            left: value,
        }
    }
}

impl Default for BlockStyle {
    fn default() -> Self {
        BlockStyle {
            margin: Sides::all(Length::ZERO),
            padding: Sides::all(Length::ZERO),
            border: Sides::all(Size::Pixels(Pixels::ZERO)),
            text_indent: Length::ZERO,
            alignment: Alignment::Start,
            font_size: Size::TEXT_SIZE,
            line_height: LineHeight::Normal,
            width: Length::Auto,
            height: Length::Auto,
            white_space: WhiteSpace::Collapsed,
            break_before: Break::Auto,
            break_after: Break::Auto,
        }
    }
}

impl Default for PictureStyle {
    fn default() -> Self {
        PictureStyle {
            width: Length::Auto,
            height: Length::Auto,
            min_width: Length::ZERO,
            min_height: Length::ZERO,
            max_width: None,
            max_height: None,
            vertical_align: VerticalAlign::Baseline,
            font_size: Size::TEXT_SIZE,
            line_height: LineHeight::Normal,
            display: PictureDisplay::Inline,
        }
    }
}

impl PictureStyle {
    pub fn has_both_sides(&self) -> bool {
        self.width != Length::Auto && self.height != Length::Auto
    }
}

impl Default for Inside {
    fn default() -> Self {
        Inside::Blocks(Vec::new())
    }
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
        match &self.inside {
            Inside::Blocks(blocks) => blocks_length(blocks),
            Inside::Lines(inlines) => length_of(inlines),
            Inside::ListItem(item) => blocks_length(&item.blocks),
            Inside::Table(table) => table
                .rows
                .iter()
                .flat_map(|row| &row.cells)
                .map(TableCell::length)
                .sum(),
            Inside::Picture(picture) => picture.length(),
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
            Inline::LineBreak | Inline::Marker(_) | Inline::AddedText(_) => CharacterCount(0),
        }
    }
}

impl Description {
    pub fn words(&self) -> Option<&str> {
        match self {
            Description::Words(words) => Some(words),
            Description::Absent | Description::Empty => None,
        }
    }
}

impl Picture {
    pub fn shown(&self) -> Shown<'_> {
        match (&self.file, &self.description) {
            (Some(file), _) => Shown::File(file),
            (None, Description::Words(words)) => Shown::Words(words),
            (None, _) if self.style.has_both_sides() => Shown::Frame,
            (None, Description::Absent) => Shown::Rectangle,
            (None, Description::Empty) => Shown::Space,
        }
    }

    pub fn length(&self) -> CharacterCount {
        match self.shown() {
            Shown::File(_) | Shown::Frame | Shown::Rectangle => PICTURE_LENGTH,
            Shown::Words(words) => CharacterCount(words.chars().count()),
            Shown::Space => CharacterCount(0),
        }
    }

    fn text_piece(&self) -> Option<TextPiece> {
        match self.shown() {
            Shown::File(_) | Shown::Frame | Shown::Rectangle => Some(TextPiece::Picture {
                description: self.description.words().unwrap_or_default().to_string(),
            }),
            Shown::Words(words) => Some(TextPiece::Letters(words.to_string())),
            Shown::Space => None,
        }
    }
}

impl BlockText {
    pub fn searched(&self) -> String {
        let mut searched = String::new();
        for piece in &self.pieces {
            match piece {
                TextPiece::Letters(letters) => searched.push_str(letters),
                TextPiece::Picture { .. } => searched.push(OBJECT_REPLACEMENT_CHARACTER),
            }
        }
        searched
    }

    pub fn copied(&self, characters: &Range<CharacterCount>) -> String {
        let mut copied = String::new();
        let mut place = self.start;
        for piece in &self.pieces {
            match piece {
                TextPiece::Letters(letters) => {
                    for letter in letters.chars() {
                        if characters.contains(&place) {
                            copied.push(letter);
                        }
                        place += CharacterCount(1);
                    }
                }
                TextPiece::Picture { description } => {
                    if characters.contains(&place) {
                        copied.push_str(description);
                    }
                    place += PICTURE_LENGTH;
                }
            }
        }
        copied
    }

    fn add_letters(&mut self, letters: &str) {
        match self.pieces.last_mut() {
            Some(TextPiece::Letters(last)) => last.push_str(letters),
            _ => self.pieces.push(TextPiece::Letters(letters.to_string())),
        }
    }

    fn add_piece(&mut self, piece: TextPiece) {
        match piece {
            TextPiece::Letters(letters) => self.add_letters(&letters),
            TextPiece::Picture { .. } => self.pieces.push(piece),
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
        match &block.inside {
            Inside::Blocks(blocks) => add_block_texts(blocks, characters, texts),
            Inside::Lines(inlines) => add_inlines_text(inlines, characters, texts),
            Inside::ListItem(item) => add_block_texts(&item.blocks, characters, texts),
            Inside::Table(table) => {
                for cell in table.rows.iter().flat_map(|row| &row.cells) {
                    let mut text = BlockText {
                        start: *characters,
                        pieces: Vec::new(),
                    };
                    for span in &cell.spans {
                        text.add_letters(&span.text);
                    }
                    texts.push(text);
                    *characters += cell.length();
                }
            }
            Inside::Picture(picture) => {
                if let Some(piece) = picture.text_piece() {
                    texts.push(BlockText {
                        start: *characters,
                        pieces: vec![piece],
                    });
                }
                *characters += picture.length();
            }
        }
    }
}

fn add_inlines_text(
    inlines: &[Inline],
    characters: &mut CharacterCount,
    texts: &mut Vec<BlockText>,
) {
    let mut text = BlockText {
        start: *characters,
        pieces: Vec::new(),
    };
    for inline in inlines {
        match inline {
            Inline::Text(span) => text.add_letters(&span.text),
            Inline::Picture(picture) => {
                if let Some(piece) = picture.text_piece() {
                    text.add_piece(piece);
                }
            }
            Inline::Marker(_) | Inline::AddedText(_) => {}
            Inline::LineBreak => {
                let next = BlockText {
                    start: *characters,
                    pieces: Vec::new(),
                };
                texts.push(std::mem::replace(&mut text, next));
            }
        }
        *characters += inline.length();
    }
    texts.push(text);
}

#[cfg(test)]
mod tests;
