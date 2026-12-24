mod fonts;
mod name;
mod painted_pictures;
mod pictures;
mod pixels;
mod text_piece;
mod text_sizes;

use std::iter::Sum;
use std::num::NonZeroUsize;
use std::ops::{Add, AddAssign, Range};
use std::slice;

use unicode_bidi::{Direction, get_base_direction};

pub use fonts::{
    CharacterRanges, Font, FontFace, FontFamily, FontHref, FontList, FontListIndex, FontSetting,
    FontWeight, Typeface,
};
pub use name::Name;
pub use painted_pictures::{
    BoxArea, Offset, PaintedPicture, PaintedPicturesIndex, PaintedPosition, PaintedSize, Repeat,
    Repeats,
};
pub use pictures::PictureInChapter;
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
    pub decorated_runs: Vec<DecoratedRun>,
    pub painted_pictures: Vec<Vec<PaintedPicture>>,
    pub usual_code_typeface: Option<Typeface>,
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

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct DecoratedRunIndex(pub usize);

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DecoratedRun {
    pub decoration: Decoration,
    pub margin: Sides<Length>,
    pub padding: Sides<Length>,
    pub text_direction: TextDirection,
    pub font: Font,
    pub outer: Option<DecoratedRunIndex>,
}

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
    pub decoration: Decoration,
    pub text_direction: TextDirection,
    pub text_direction_source: TextDirectionSource,
    pub text_indent: Length,
    pub alignment: Alignment,
    pub is_paragraph: bool,
    pub font: Font,
    pub line_height: LineHeight,
    pub width: Length,
    pub min_width: Length,
    pub max_width: Option<Length>,
    pub height: Length,
    pub white_space: WhiteSpace,
    pub floated_at: Option<TextSide>,
    pub clear: Clear,
    pub break_before: Break,
    pub break_after: Break,
    pub break_inside: BreakInside,
    pub least_lines: LeastLines,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TextSide {
    Left,
    Right,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Clear {
    #[default]
    None,
    Left,
    Right,
    Both,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
#[cfg_attr(
    feature = "serde",
    derive(serde::Serialize, serde::Deserialize),
    serde(rename_all = "kebab-case")
)]
pub enum TextDirection {
    #[default]
    LeftToRight,
    RightToLeft,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TextDirectionSource {
    #[default]
    Block,
    FirstLetter,
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Decoration {
    pub border: Sides<Border>,
    pub has_ground: bool,
    pub painted_pictures: Option<PaintedPicturesIndex>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Border {
    pub width: Size,
    pub style: BorderStyle,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum BorderStyle {
    #[default]
    None,
    Hidden,
    Dotted,
    Dashed,
    Solid,
    Double,
    Groove,
    Ridge,
    Inset,
    Outset,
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
    Avoid,
    Page,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum BreakInside {
    #[default]
    Auto,
    Avoid,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LeastLines {
    pub before_page_end: usize,
    pub after_page_end: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Inline {
    Text(Span),
    Picture(Box<Picture>),
    EmptyBlock(Box<EmptyBlock>),
    Floated(Box<Block>),
    LineBreak,
    Marker(Marker),
    AddedText(Span),
    RunStart(DirectedRun),
    RunEnd(DirectedRun),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DirectedRun {
    Embedded(TextDirection),
    Isolated(TextDirection),
    IsolatedByFirstLetter,
    Overridden(TextDirection),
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

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Table {
    pub border_model: BorderModel,
    pub column_groups: Vec<ColumnGroup>,
    pub head: Option<RowGroup>,
    pub bodies: Vec<RowGroup>,
    pub foot: Option<RowGroup>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum BorderModel {
    Separated {
        space_between_columns: Size,
        space_between_rows: Size,
    },
    Collapsing,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct ColumnGroup {
    pub decoration: Decoration,
    pub columns: Vec<Decoration>,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct RowGroup {
    pub decoration: Decoration,
    pub rows: Vec<TableRow>,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct TableRow {
    pub decoration: Decoration,
    pub break_inside: BreakInside,
    pub cells: Vec<TableCell>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TableCell {
    pub column_span: ColumnSpan,
    pub row_span: RowSpan,
    pub decoration: Decoration,
    pub padding: Sides<Length>,
    pub vertical_align: CellVerticalAlign,
    pub break_inside: BreakInside,
    pub blocks: Vec<Block>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ColumnSpan(pub NonZeroUsize);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RowSpan {
    Rows(NonZeroUsize),
    ToGroupEnd,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum CellVerticalAlign {
    Top,
    #[default]
    Middle,
    Bottom,
    Baseline,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Picture {
    pub file: Option<PictureFile>,
    pub description: Description,
    pub style: PictureStyle,
    pub link: Option<LinkIndex>,
    pub decorated_run: Option<DecoratedRunIndex>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct EmptyBlock {
    pub style: PictureStyle,
    pub spaces: Option<Span>,
    pub decorated_run: Option<DecoratedRunIndex>,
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
    pub margin: Sides<Length>,
    pub padding: Sides<Length>,
    pub decoration: Decoration,
    pub width: Length,
    pub height: Length,
    pub min_width: Length,
    pub min_height: Length,
    pub max_width: Option<Length>,
    pub max_height: Option<Length>,
    pub vertical_align: VerticalAlign,
    pub text_direction: TextDirection,
    pub font: Font,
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
    pub font: Font,
    pub line_height: LineHeight,
    pub link: Option<LinkIndex>,
    pub decorated_run: Option<DecoratedRunIndex>,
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

impl TextDirection {
    pub fn by_first_letter(text: &str) -> Option<TextDirection> {
        match get_base_direction(text) {
            Direction::Ltr => Some(TextDirection::LeftToRight),
            Direction::Rtl => Some(TextDirection::RightToLeft),
            Direction::Mixed => None,
        }
    }
}

impl Size {
    pub const ZERO: Size = Size::Pixels(Pixels::ZERO);
    pub const TEXT_SIZE: Size = Size::TextSizes(TextSizes(1.0));
}

impl Border {
    pub const NONE: Border = Border {
        width: Size::ZERO,
        style: BorderStyle::None,
    };
}

impl Default for Border {
    fn default() -> Self {
        Border::NONE
    }
}

impl Decoration {
    pub fn border_widths(&self) -> Sides<Size> {
        self.border.map(|border| border.width)
    }

    pub fn is_visible(&self) -> bool {
        self.has_ground
            || self.painted_pictures.is_some()
            || self.border_widths() != Sides::all(Size::ZERO)
    }
}

impl DecoratedRun {
    pub fn without_start(self) -> DecoratedRun {
        self.without_side(self.text_direction)
    }

    pub fn without_end(self) -> DecoratedRun {
        self.without_side(match self.text_direction {
            TextDirection::LeftToRight => TextDirection::RightToLeft,
            TextDirection::RightToLeft => TextDirection::LeftToRight,
        })
    }

    fn without_side(mut self, starts_there: TextDirection) -> DecoratedRun {
        let DecoratedRun {
            decoration: Decoration { border, .. },
            margin,
            padding,
            ..
        } = &mut self;
        match starts_there {
            TextDirection::LeftToRight => {
                border.left = Border::NONE;
                margin.left = Length::ZERO;
                padding.left = Length::ZERO;
            }
            TextDirection::RightToLeft => {
                border.right = Border::NONE;
                margin.right = Length::ZERO;
                padding.right = Length::ZERO;
            }
        }
        self
    }
}

impl Default for BorderModel {
    fn default() -> Self {
        BorderModel::Separated {
            space_between_columns: Size::ZERO,
            space_between_rows: Size::ZERO,
        }
    }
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

    pub fn map<U>(self, change: impl Fn(T) -> U) -> Sides<U> {
        Sides {
            top: change(self.top),
            right: change(self.right),
            bottom: change(self.bottom),
            left: change(self.left),
        }
    }

    pub fn zip<U: Copy>(self, other: Sides<U>) -> Sides<(T, U)> {
        Sides {
            top: (self.top, other.top),
            right: (self.right, other.right),
            bottom: (self.bottom, other.bottom),
            left: (self.left, other.left),
        }
    }
}

impl Default for BlockStyle {
    fn default() -> Self {
        BlockStyle {
            margin: Sides::all(Length::ZERO),
            padding: Sides::all(Length::ZERO),
            decoration: Decoration::default(),
            text_direction: TextDirection::LeftToRight,
            text_direction_source: TextDirectionSource::Block,
            text_indent: Length::ZERO,
            alignment: Alignment::Start,
            is_paragraph: true,
            font: Font::default(),
            line_height: LineHeight::Normal,
            width: Length::Auto,
            min_width: Length::ZERO,
            max_width: None,
            height: Length::Auto,
            white_space: WhiteSpace::Collapsed,
            floated_at: None,
            clear: Clear::None,
            break_before: Break::Auto,
            break_after: Break::Auto,
            break_inside: BreakInside::Auto,
            least_lines: LeastLines::default(),
        }
    }
}

impl Default for LeastLines {
    fn default() -> Self {
        LeastLines {
            before_page_end: 2,
            after_page_end: 2,
        }
    }
}

impl Default for ColumnSpan {
    fn default() -> Self {
        ColumnSpan(NonZeroUsize::MIN)
    }
}

impl Default for RowSpan {
    fn default() -> Self {
        RowSpan::Rows(NonZeroUsize::MIN)
    }
}

impl Default for TableCell {
    fn default() -> Self {
        TableCell {
            column_span: ColumnSpan::default(),
            row_span: RowSpan::default(),
            decoration: Decoration::default(),
            padding: Sides::all(Length::ZERO),
            vertical_align: CellVerticalAlign::default(),
            break_inside: BreakInside::default(),
            blocks: Vec::new(),
        }
    }
}

impl Default for PictureStyle {
    fn default() -> Self {
        PictureStyle {
            margin: Sides::all(Length::ZERO),
            padding: Sides::all(Length::ZERO),
            decoration: Decoration::default(),
            width: Length::Auto,
            height: Length::Auto,
            min_width: Length::ZERO,
            min_height: Length::ZERO,
            max_width: None,
            max_height: None,
            vertical_align: VerticalAlign::Baseline,
            text_direction: TextDirection::LeftToRight,
            font: Font::default(),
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
            Inside::Table(table) => table.length(),
            Inside::Picture(picture) => picture.length(),
        }
    }
}

impl Table {
    pub fn row_groups(&self) -> impl Iterator<Item = &RowGroup> {
        self.head.iter().chain(&self.bodies).chain(&self.foot)
    }

    pub fn rows(&self) -> impl Iterator<Item = &TableRow> {
        self.row_groups().flat_map(|group| &group.rows)
    }

    pub fn cells(&self) -> impl Iterator<Item = &TableCell> {
        self.rows().flat_map(|row| &row.cells)
    }

    pub fn length(&self) -> CharacterCount {
        self.row_groups().map(RowGroup::length).sum()
    }
}

impl RowGroup {
    pub fn length(&self) -> CharacterCount {
        self.rows
            .iter()
            .flat_map(|row| &row.cells)
            .map(|cell| blocks_length(&cell.blocks))
            .sum()
    }
}

impl Span {
    pub fn length(&self) -> CharacterCount {
        CharacterCount(self.text.chars().count())
    }
}

impl EmptyBlock {
    pub fn length(&self) -> CharacterCount {
        self.spaces.as_ref().map_or(CharacterCount(0), Span::length)
    }
}

impl Inline {
    pub fn length(&self) -> CharacterCount {
        match self {
            Inline::Text(span) => span.length(),
            Inline::Picture(picture) => picture.length(),
            Inline::EmptyBlock(block) => block.length(),
            Inline::Floated(block) => block.length(),
            Inline::LineBreak
            | Inline::Marker(_)
            | Inline::AddedText(_)
            | Inline::RunStart(_)
            | Inline::RunEnd(_) => CharacterCount(0),
        }
    }
}

impl LanguageTag {
    pub fn language(&self) -> String {
        let end = self.0.find(['-', '_']).unwrap_or(self.0.len());
        self.0[..end].to_ascii_lowercase()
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

    pub fn words_in_line(&self) -> Option<&str> {
        match (self.shown(), self.style.display) {
            (Shown::Words(words), PictureDisplay::Inline) => Some(words),
            _ => None,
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

impl Clear {
    pub fn clears(self, side: TextSide) -> bool {
        match self {
            Clear::None => false,
            Clear::Left => side == TextSide::Left,
            Clear::Right => side == TextSide::Right,
            Clear::Both => true,
        }
    }
}

impl BlockText {
    fn starting_at(start: CharacterCount) -> BlockText {
        BlockText {
            start,
            pieces: Vec::new(),
        }
    }

    fn is_blank(&self) -> bool {
        self.pieces.iter().all(|piece| match piece {
            TextPiece::Letters(letters) => letters.trim().is_empty(),
            TextPiece::Picture { .. } => false,
        })
    }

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

    fn add_picture(&mut self, picture: &Picture) {
        match picture.text_piece() {
            Some(TextPiece::Letters(words)) => self.add_letters(&words),
            Some(piece @ TextPiece::Picture { .. }) => self.pieces.push(piece),
            None => {}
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
            Inside::Lines(inlines) => {
                let mut text = BlockText::starting_at(*characters);
                add_inlines_text(inlines, characters, &mut text, texts);
                if !text.pieces.is_empty() {
                    texts.push(text);
                }
            }
            Inside::ListItem(item) => add_block_texts(&item.blocks, characters, texts),
            Inside::Table(table) => {
                for cell in table.cells() {
                    add_block_texts(&cell.blocks, characters, texts);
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
    text: &mut BlockText,
    texts: &mut Vec<BlockText>,
) {
    for inline in inlines {
        match inline {
            Inline::Text(span) => text.add_letters(&span.text),
            Inline::Picture(picture) => text.add_picture(picture),
            Inline::EmptyBlock(block) => {
                if let Some(spaces) = &block.spaces {
                    text.add_letters(&spaces.text);
                }
            }
            Inline::Floated(block) => {
                add_floated_text(block, characters, text, texts);
                continue;
            }
            Inline::Marker(_) | Inline::AddedText(_) | Inline::RunStart(_) | Inline::RunEnd(_) => {}
            Inline::LineBreak => {
                let next = BlockText::starting_at(*characters);
                texts.push(std::mem::replace(text, next));
            }
        }
        *characters += inline.length();
    }
}

fn add_floated_text(
    block: &Block,
    characters: &mut CharacterCount,
    text: &mut BlockText,
    texts: &mut Vec<BlockText>,
) {
    match &block.inside {
        Inside::Lines(inlines) => add_inlines_text(inlines, characters, text, texts),
        Inside::Picture(picture) => {
            text.add_picture(picture);
            *characters += picture.length();
        }
        Inside::Blocks(_) | Inside::ListItem(_) | Inside::Table(_) => {
            let mut own_texts = Vec::new();
            add_block_texts(slice::from_ref(block), characters, &mut own_texts);
            if own_texts.is_empty() {
                return;
            }
            let text_before = std::mem::replace(text, BlockText::starting_at(*characters));
            if !text_before.is_blank() {
                texts.push(text_before);
            }
            texts.extend(own_texts);
        }
    }
}

#[cfg(test)]
mod tests;
