mod cell_widths;
mod decorated_block;
mod filling;
mod floated_blocks;
mod flow_items;
mod margins;
mod page_ends;
mod placing;
mod small_drawing;
mod strip;
mod table_grid;
mod table_look;
mod table_repeats;
mod table_rows;
mod unbroken_text;

use std::cmp::Ordering;
use std::collections::VecDeque;
use std::ops::Range;
use std::sync::Arc;

use content::{
    Alignment, Block, BlockStyle, BorderStyle, Break, BreakInside, Chapter, CharacterCount,
    DecoratedRun, Font, Inline, Inside, LanguageTag, LeastLines, Length, LineHeight, LinkTarget,
    ListItem, Marker, PictureFile, PictureHref, RowGroup, Shown, Sides, Size, Span, Table,
    TableCell, TextDirectionSource, TextSide, WhiteSpace, length_of,
};

use crate::content_width::ContentWidth;
use crate::decorated_runs::RunsAround;
use crate::decoration::{DecoratedPart, Look, sum_of};
use crate::hyphenation::Hyphenator;
use crate::justification::{LineAlignment, LineFrame, PositionedDescription, position_words};
use crate::line_box::Strut;
use crate::line_breaking::{
    BrokenLine, Counting, DescriptionBox, LineBreaker, LineWidths, PictureRoom, PointAmongWords,
    Segment, WaitingWords, Words, segments_of,
};
use crate::links::{ChapterLinks, Link};
use crate::painting::{Area, Painting, PictureCopies, lay_out_painted_pictures};
use crate::paragraph_alignment::line_alignment;
use crate::picture_size::{self, Extent, Lengths};
use crate::wide_tables::{self, Cut, WideTable};
use crate::{
    CharacterWidths, LineHeights, LineSpacing, LongWords, Measurer, ParagraphAlignment, Pixels,
    TextDirection, TextStyle, Tone,
};
use decorated_block::{DecoratedBlock, end_decoration_in};
use filling::pages_of;
use floated_blocks::FloatedBlock;
use flow_items::{FirstLineHolder, FlowItem, Piece, WidthBesideFloated, first_line_holder};
use page_ends::PageEnd;
use placing::PageEndsInside;
use strip::stack_of;
use table_grid::TableGrid;
use table_look::TableLook;
use table_repeats::{RepeatedRows, Repeats};
use unbroken_text::{BlockLines, FirstLine, FloatedInText, MarkerBeside, TextLook, UnbrokenText};

const LOWERCASE_ALPHABET: &str = "abcdefghijklmnopqrstuvwxyz";
const LEAST_SIDE_MARGIN: CharacterWidths = CharacterWidths(2);
const THINNEST_EMPTY_BLOCK: Pixels = Pixels(1.0);
const ROUNDING_ERROR: f32 = 0.001;
const NON_BREAKING_SPACE: char = '\u{a0}';
const SPACE: char = ' ';

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Column {
    pub width: Pixels,
    pub text_size: Pixels,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Dimensions {
    pub window_width: Pixels,
    pub window_height: Pixels,
    pub line_spacing: LineSpacing,
    pub picked_alignment: Option<ParagraphAlignment>,
    pub long_words: LongWords,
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
    pub text_size: Pixels,
    pub start: CharacterCount,
    pub kind: LineKind,
    pub lane: Lane,
    pub words: Vec<Word>,
    pub pictures: Vec<Picture>,
    pub grounds: Vec<Ground>,
    pub borders: Vec<Border>,
    pub wide_table_cell: Option<wide_tables::Cell>,
    pub floated_line_starts: Vec<CharacterCount>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct WordPoint {
    pub word: Word,
    pub left: Pixels,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LineKind {
    FirstInBlock,
    AfterLineBreak,
    Wrapped,
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Lane {
    pub left: Pixels,
    pub right: Pixels,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Picture {
    pub left: Pixels,
    pub top: Pixels,
    pub width: Pixels,
    pub height: Pixels,
    pub drawing: Drawing,
    pub character_in_chapter: Option<CharacterCount>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Drawing {
    File(PictureHref),
    Frame,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Ground {
    pub left: Pixels,
    pub top: Pixels,
    pub width: Pixels,
    pub height: Pixels,
    pub fill: Fill,
    pub(crate) wide_table_part: Option<wide_tables::Part>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Fill {
    Grey,
    Pictures(Painting),
}

#[derive(Debug, Clone, PartialEq)]
pub struct Border {
    pub left: Pixels,
    pub top: Pixels,
    pub width: Pixels,
    pub height: Pixels,
    pub side: Side,
    pub style: BorderStyle,
    pub corners: Corners,
    pub(crate) wide_table_part: Option<wide_tables::Part>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Side {
    Top,
    Right,
    Bottom,
    Left,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Corners {
    pub start: Pixels,
    pub end: Pixels,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Page {
    pub characters: Vec<Range<CharacterCount>>,
    pub grounds: Vec<Ground>,
    pub borders: Vec<Border>,
    pub lines: Vec<Line>,
    pub repeated_lines: Vec<Line>,
    pub links: Vec<Link>,
}

#[derive(Clone)]
enum Item {
    Space(Pixels),
    PageBreak,
    PageEnd(PageEnd),
    Line(Line),
    BlockPicture(Line),
    Beside(Line),
    Uncut(Stack),
    Floated {
        space_above: Pixels,
        stack: Stack,
    },
    DecorationStart(DecoratedBlock),
    DecorationEnd,
    EmptyBlock {
        block: DecoratedBlock,
        height: Pixels,
    },
    Table(Box<table_rows::Rows>),
}

#[derive(Clone, Default)]
struct Stack {
    items: Vec<Item>,
    height: Pixels,
    margin_below: Pixels,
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
    height: Pixels,
    percent_base: Option<Pixels>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct Insets {
    margin: Sides<Pixels>,
    border: Sides<Pixels>,
    padding: Sides<Pixels>,
}

struct DecoratedInside {
    block: Option<DecoratedBlock>,
    space_above: Pixels,
    space_below: Pixels,
}

struct TableInFrame<'a> {
    table: &'a Table,
    look: &'a TableLook,
    wide_table: Option<&'a Arc<WideTable>>,
    frame: Frame,
}

struct LinesStyle {
    text_style: TextStyle,
    line_height: LineHeight,
    alignment: Alignment,
    picked_alignment: Option<ParagraphAlignment>,
    white_space: WhiteSpace,
    first_line_indent: Pixels,
    text_direction_source: TextDirectionSource,
    least_lines: LeastLines,
}

struct Flow<'a> {
    geometry: &'a Geometry,
    line_breaker: LineBreaker<'a>,
    picked_alignment: Option<ParagraphAlignment>,
    items: Vec<FlowItem>,
    lane: Lane,
    wide_table_cell: Option<wide_tables::Cell>,
    page_ends_inside: PageEndsInside,
    links: ChapterLinks<'a>,
    characters: CharacterCount,
}

pub fn lay_out(
    chapter: &Chapter,
    column: Column,
    dimensions: &Dimensions,
    measurer: &dyn Measurer,
) -> Vec<Page> {
    let geometry = Geometry::new(column, dimensions);
    let mut flow = Flow::new(
        dimensions,
        &geometry,
        measurer,
        chapter.language.as_ref(),
        &chapter.links,
        &chapter.decorated_runs,
    );
    for block in &chapter.blocks {
        flow.add_block(block, geometry.column());
    }
    let mut pages = pages_of(flow.items, &geometry, flow.line_breaker);
    lay_out_painted_pictures(&mut pages, &chapter.painted_pictures, geometry.text_size);
    flow.links.put_on_their_pages(&mut pages);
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

pub fn text_area(column: Column, dimensions: &Dimensions) -> Area {
    let geometry = Geometry::new(column, dimensions);
    let Lane { left, right } = geometry.column_lane();
    let top = geometry.first_row_top;
    Area {
        sides: left..right,
        heights: top..top + geometry.page_height(),
    }
}

pub fn lay_out_notice(
    notice: &str,
    column: Column,
    dimensions: &Dimensions,
    measurer: &dyn Measurer,
) -> Vec<Page> {
    let geometry = Geometry::new(column, dimensions);
    let mut flow = Flow::new(dimensions, &geometry, measurer, None, &[], &[]);
    flow.add_grey_centred_text(notice, geometry.column());
    let mut page = pages_of(flow.items, &geometry, flow.line_breaker)
        .into_iter()
        .next()
        .unwrap_or_default();
    page.characters = vec![CharacterCount(0)..CharacterCount(usize::MAX)];
    let notice_height = page.lines.last().map_or(Pixels::ZERO, |last| {
        last.top + last.height - geometry.first_row_top
    });
    let shift = ((geometry.page_height() - notice_height) / 2.0).max(Pixels::ZERO);
    for line in &mut page.lines {
        line.move_down(shift);
    }
    vec![page]
}

pub fn rows_on_page(text_size: Pixels, dimensions: &Dimensions) -> usize {
    let row_height = text_size * dimensions.line_spacing.of_rows();
    let margin = row_height * dimensions.vertical_margin;
    (((dimensions.window_height - margin * 2.0) / row_height).floor() as usize).max(1)
}

pub fn lines_on_page(text_size: Pixels, dimensions: &Dimensions) -> usize {
    let page_height =
        text_size * dimensions.line_spacing.of_rows() * rows_on_page(text_size, dimensions) as f32;
    let line_height = text_size * dimensions.line_spacing;
    ((page_height / line_height + ROUNDING_ERROR).floor() as usize).max(1)
}

pub fn page_holding(pages: &[Page], distance_from_chapter_start: CharacterCount) -> usize {
    pages
        .iter()
        .enumerate()
        .flat_map(|(index, page)| page.characters.iter().map(move |run| (run.start, index)))
        .filter(|(start, _)| *start <= distance_from_chapter_start)
        .max()
        .map_or(0, |(_, index)| index)
}

impl Ground {
    pub fn cut(&self) -> Cut {
        cut_of(self.wide_table_part.as_ref())
    }

    pub fn picture_copies(&self) -> impl Iterator<Item = PictureCopies> {
        let copies = match &self.fill {
            Fill::Grey => &[][..],
            Fill::Pictures(painting) => &painting.copies,
        };
        copies
            .iter()
            .map(|copies| copies.moved_by(self.left, self.top))
    }

    pub fn is_grey_at(&self, left: Pixels, top: Pixels) -> bool {
        self.fill == Fill::Grey && self.holds(left, top)
    }

    fn holds(&self, left: Pixels, top: Pixels) -> bool {
        self.left <= left
            && left < self.left + self.width
            && self.top <= top
            && top < self.top + self.height
    }
}

impl Border {
    pub fn cut(&self) -> Cut {
        cut_of(self.wide_table_part.as_ref())
    }
}

impl Page {
    pub fn start(&self) -> CharacterCount {
        self.characters
            .first()
            .map_or(CharacterCount(0), |run| run.start)
    }

    pub fn holds(&self, character: CharacterCount) -> bool {
        self.characters.iter().any(|run| run.contains(&character))
    }

    pub fn drawn_lines(&self) -> impl Iterator<Item = &Line> {
        self.lines.iter().chain(&self.repeated_lines)
    }

    pub(crate) fn drawn_lines_mut(&mut self) -> impl Iterator<Item = &mut Line> {
        self.lines.iter_mut().chain(&mut self.repeated_lines)
    }

    pub fn pictures(&self) -> impl Iterator<Item = &Picture> {
        self.drawn_lines().flat_map(|line| &line.pictures)
    }

    pub(crate) fn has_painted_picture(&self) -> bool {
        self.drawn_grounds()
            .any(|(ground, _)| ground.fill != Fill::Grey)
    }

    pub fn moved_by(&self, right: Pixels, down: Pixels) -> Page {
        let mut page = self.clone();
        for line in page.drawn_lines_mut() {
            line.move_down(down);
            line.move_right(right, Lane::EVERYWHERE);
            if let Some(cell) = &mut line.wide_table_cell {
                cell.part.move_cut_right(right);
            }
        }
        for ground in &mut page.grounds {
            ground.left += right;
            ground.top += down;
            if let Some(part) = &mut ground.wide_table_part {
                part.move_right(right);
                part.move_cut_right(right);
            }
        }
        for border in &mut page.borders {
            border.left += right;
            border.top += down;
            if let Some(part) = &mut border.wide_table_part {
                part.move_right(right);
                part.move_cut_right(right);
            }
        }
        page
    }

    pub fn drawn_grounds(&self) -> impl Iterator<Item = (&Ground, Cut)> {
        let block_grounds = self.grounds.iter().map(|ground| (ground, ground.cut()));
        let line_grounds = self
            .drawn_lines()
            .flat_map(|line| line.grounds.iter().map(|ground| (ground, line.cut())));
        block_grounds.chain(line_grounds)
    }

    pub fn drawn_borders(&self) -> impl Iterator<Item = (&Border, Cut)> {
        let block_borders = self.borders.iter().map(|border| (border, border.cut()));
        let line_borders = self
            .drawn_lines()
            .flat_map(|line| line.borders.iter().map(|border| (border, line.cut())));
        block_borders.chain(line_borders)
    }

    pub fn has_ground_at(&self, left: Pixels, top: Pixels) -> bool {
        self.drawn_grounds()
            .any(|(ground, _)| ground.is_grey_at(left, top))
    }

    pub fn word_at(&self, left: Pixels, top: Pixels) -> Option<&Word> {
        self.lines
            .iter()
            .filter(|line| line.is_at_height(top) && line.cut().shows(left))
            .flat_map(Line::chapter_words)
            .find(|word| word.left <= left && left < word.left + word.width)
    }

    pub fn word_point_nearest_to(&self, left: Pixels, top: Pixels) -> Option<WordPoint> {
        let distances_to = |line: &Line, (shown_left, shown_right): (Pixels, Pixels)| {
            [
                line.lane.distance_to(left),
                distance_to(top, line.top, line.height),
                distance_to(left, shown_left, shown_right - shown_left),
            ]
        };
        self.lines
            .iter()
            .flat_map(|line| line.chapter_words().map(move |word| (line, word)))
            .filter_map(|(line, word)| Some((line, word, line.cut().shown_part_of(word.edges())?)))
            .min_by(|(line, _, edges), (other_line, _, other_edges)| {
                distances_to(line, *edges)
                    .iter()
                    .zip(distances_to(other_line, *other_edges))
                    .map(|(distance, other)| distance.total_cmp(&other))
                    .find(|order| order.is_ne())
                    .unwrap_or(Ordering::Equal)
            })
            .map(|(_, word, (shown_left, shown_right))| WordPoint {
                word: word.clone(),
                left: left.max(shown_left).min(shown_right),
            })
    }
}

impl Line {
    fn move_down(&mut self, distance: Pixels) {
        self.top += distance;
        self.text_top += distance;
        self.baseline += distance;
        for picture in &mut self.pictures {
            picture.move_down(distance);
        }
        for ground in &mut self.grounds {
            ground.top += distance;
        }
        for border in &mut self.borders {
            border.top += distance;
        }
    }

    pub(crate) fn move_left(&mut self, distance: Pixels) {
        for word in &mut self.words {
            word.left = word.left - distance;
        }
        for picture in &mut self.pictures {
            picture.left = picture.left - distance;
        }
        for ground in &mut self.grounds {
            ground.left = ground.left - distance;
        }
        for border in &mut self.borders {
            border.left = border.left - distance;
        }
    }

    fn move_right(&mut self, distance: Pixels, room: Lane) {
        self.move_left(-distance);
        self.lane = Lane {
            left: (self.lane.left + distance).max(room.left),
            right: (self.lane.right + distance).min(room.right),
        };
        if let Some(cell) = &mut self.wide_table_cell {
            cell.move_right(distance);
        }
    }

    fn surround_with(&mut self, look: Look, insets: &Insets, sides: &Range<Pixels>) {
        let around = insets.inside_margin();
        self.move_down(around.top);
        self.top = Pixels::ZERO;
        self.height += around.top + around.bottom;
        self.baseline = self.height;
        let area = Area {
            sides: sides.clone(),
            heights: Pixels::ZERO..self.height,
        };
        let part = DecoratedPart::whole(area, insets.padding);
        self.borders.extend(look.borders_of(&part));
        self.grounds.extend(look.grounds_of(part));
    }

    pub fn cut(&self) -> Cut {
        cut_of(self.wide_table_cell.as_ref().map(|cell| &cell.part))
    }

    pub(crate) fn is_at_height(&self, top: Pixels) -> bool {
        self.top <= top && top < self.top + self.height
    }

    pub(crate) fn word_and_picture_edges(&self) -> impl Iterator<Item = (Pixels, Pixels)> {
        let words = self.words.iter().map(Word::edges);
        words.chain(self.pictures.iter().map(Picture::edges))
    }

    pub(crate) fn shows(&self, edges: (Pixels, Pixels)) -> bool {
        self.cut().shown_part_of(edges).is_some()
    }

    pub(crate) fn holds_no_characters(&self) -> bool {
        self.chapter_words().next().is_none()
            && self
                .pictures
                .iter()
                .all(|picture| picture.character_in_chapter.is_none())
    }

    pub(crate) fn chapter_words(&self) -> impl Iterator<Item = &Word> {
        self.words.iter().filter(|word| {
            word.characters_in_chapter
                .as_ref()
                .is_some_and(|characters| characters.start < characters.end)
        })
    }
}

impl Lane {
    pub(crate) const NOWHERE: Lane = Lane {
        left: Pixels(f32::INFINITY),
        right: Pixels(f32::NEG_INFINITY),
    };
    const EVERYWHERE: Lane = Lane {
        left: Pixels(f32::NEG_INFINITY),
        right: Pixels(f32::INFINITY),
    };

    pub fn holds(&self, left: Pixels) -> bool {
        self.left <= left && left <= self.right
    }

    fn distance_to(&self, left: Pixels) -> f32 {
        distance_to(left, self.left, self.right - self.left)
    }
}

impl Picture {
    fn move_down(&mut self, distance: Pixels) {
        self.top += distance;
    }

    pub(crate) fn edges(&self) -> (Pixels, Pixels) {
        (self.left, self.left + self.width)
    }

    pub fn is_among(&self, characters: &Range<CharacterCount>) -> bool {
        self.character_in_chapter
            .is_some_and(|character| characters.contains(&character))
    }

    pub fn href(&self) -> Option<&PictureHref> {
        match &self.drawing {
            Drawing::File(href) => Some(href),
            Drawing::Frame => None,
        }
    }
}

impl Word {
    pub(crate) fn edges(&self) -> (Pixels, Pixels) {
        (self.left, self.left + self.width)
    }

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
        self.style.text_direction == TextDirection::RightToLeft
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
        let row_height = column.text_size * dimensions.line_spacing.of_rows();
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
            height: self.page_height(),
            percent_base: Some(self.column_width),
        }
    }

    fn column_lane(&self) -> Lane {
        Lane {
            left: self.column_left,
            right: self.column_left + self.column_width,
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
    fn right(self) -> Pixels {
        self.left + self.width
    }

    fn inset_by(self, left: Pixels, right: Pixels) -> Frame {
        Frame {
            left: self.left + left,
            width: (self.width - left - right).max(Pixels::ZERO),
            percent_base: self
                .percent_base
                .map(|base| (base - left - right).max(Pixels::ZERO)),
            ..self
        }
    }

    fn inside_picture_surround(self, around: Sides<Pixels>) -> Frame {
        Frame {
            height: (self.height - around.top - around.bottom).max(Pixels::ZERO),
            percent_base: self.percent_base,
            ..self.inset_by(around.left, around.right)
        }
    }

    fn inside_cell(self, cell: &table_grid::Cell, height_beside_rows: Pixels) -> Frame {
        let insets = cell.insets;
        let height_beside = height_beside_rows + insets.top + insets.bottom;
        Frame {
            height: (self.height - height_beside).max(Pixels::ZERO),
            ..self.inset_by(insets.left, insets.right)
        }
    }
}

impl Insets {
    fn outside(self, inside: &Inside) -> Insets {
        match inside {
            Inside::Table(_) | Inside::Picture(_) => Insets {
                border: Sides::all(Pixels::ZERO),
                padding: Sides::all(Pixels::ZERO),
                ..self
            },
            _ => self,
        }
    }

    fn left(&self) -> Pixels {
        self.margin.left + self.border.left + self.padding.left
    }

    fn right(&self) -> Pixels {
        self.margin.right + self.border.right + self.padding.right
    }

    fn inside_margin(&self) -> Sides<Pixels> {
        sum_of(self.border, self.padding)
    }
}

impl Item {
    fn height(&self) -> Pixels {
        match self {
            Item::Space(height) | Item::EmptyBlock { height, .. } => *height,
            Item::PageBreak
            | Item::PageEnd(_)
            | Item::DecorationStart(_)
            | Item::DecorationEnd
            | Item::Beside(_)
            | Item::Floated { .. } => Pixels::ZERO,
            Item::Line(line) | Item::BlockPicture(line) => line.height,
            Item::Uncut(stack) => stack.height,
            Item::Table(rows) => rows.height(),
        }
    }

    fn move_right(&mut self, distance: Pixels, room: Lane) {
        match self {
            Item::Space(_) | Item::PageBreak | Item::PageEnd(_) | Item::DecorationEnd => {}
            Item::Line(line) | Item::BlockPicture(line) | Item::Beside(line) => {
                line.move_right(distance, room);
            }
            Item::Uncut(stack) | Item::Floated { stack, .. } => stack.move_right(distance, room),
            Item::DecorationStart(block) | Item::EmptyBlock { block, .. } => {
                block.move_right(distance);
            }
            Item::Table(rows) => rows.move_right(distance, room),
        }
    }
}

impl Stack {
    fn add_space_above(&mut self, space: Pixels) {
        self.items.insert(0, Item::Space(space));
        self.height += space;
    }

    fn add_space_below(&mut self, space: Pixels) {
        if space != Pixels::ZERO {
            self.items.push(Item::Space(space));
            self.height += space;
            self.margin_below = (self.margin_below + space).min(Pixels::ZERO);
        }
    }

    fn content_height(&self) -> Pixels {
        self.height - self.margin_below
    }

    fn holds_picture(&self) -> bool {
        self.items.iter().any(|item| match item {
            Item::Line(line) | Item::BlockPicture(line) | Item::Beside(line) => {
                !line.pictures.is_empty()
            }
            Item::Uncut(stack) | Item::Floated { stack, .. } => stack.holds_picture(),
            Item::Table(rows) => rows.cells().any(|cell| cell.stack.holds_picture()),
            Item::Space(_)
            | Item::PageBreak
            | Item::PageEnd(_)
            | Item::DecorationStart(_)
            | Item::DecorationEnd
            | Item::EmptyBlock { .. } => false,
        })
    }

    fn move_right(&mut self, distance: Pixels, room: Lane) {
        for item in &mut self.items {
            item.move_right(distance, room);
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

fn is_missing_picture_alone(inlines: &[Inline]) -> bool {
    let mut shown = inlines.iter().filter(|inline| match inline {
        Inline::Text(span) | Inline::AddedText(span) => !span
            .text
            .chars()
            .all(|character| character == SPACE || character == NON_BREAKING_SPACE),
        Inline::Picture(_) | Inline::EmptyBlock(_) | Inline::LineBreak | Inline::Marker(_) => true,
        Inline::Floated(_) | Inline::RunStart(_) | Inline::RunEnd(_) => false,
    });
    match (shown.next(), shown.next()) {
        (Some(Inline::Picture(picture)), None) => {
            picture.words_in_line().is_some() || picture.shown() == Shown::Rectangle
        }
        _ => false,
    }
}

pub(crate) fn marker_extent(file: &PictureFile) -> Extent {
    Extent {
        width: Pixels(file.size.width as f32),
        height: Pixels(file.size.height as f32),
    }
}

fn left_in(frame: Frame, width: Pixels, margin: &Sides<Length>) -> Pixels {
    let room_beside = (frame.width - width).max(Pixels::ZERO);
    frame.left
        + match (margin.left, margin.right) {
            (Length::Auto, Length::Auto) => room_beside / 2.0,
            (Length::Auto, _) => room_beside,
            _ => Pixels::ZERO,
        }
}

fn lines_of(
    description: PositionedDescription,
    top: Pixels,
    lane: Lane,
    wide_table_cell: Option<&wide_tables::Cell>,
) -> Vec<Line> {
    let row_height = description.strut.line_height();
    description
        .rows
        .into_iter()
        .enumerate()
        .filter_map(|(index, words)| {
            let start = words
                .iter()
                .filter_map(|word| Some(word.characters_in_chapter.as_ref()?.start))
                .min()?;
            let row_top = top + row_height * index as f32;
            Some(Line {
                top: row_top,
                height: row_height,
                baseline: row_top + description.strut.above_baseline,
                text_top: row_top,
                text_height: row_height,
                text_size: description.text_size,
                start,
                kind: LineKind::Wrapped,
                lane,
                words,
                pictures: Vec::new(),
                grounds: Vec::new(),
                borders: Vec::new(),
                wide_table_cell: wide_table_cell.cloned(),
                floated_line_starts: Vec::new(),
            })
        })
        .collect()
}

fn cut_of(wide_table_part: Option<&wide_tables::Part>) -> Cut {
    wide_table_part.map_or(Cut::NOWHERE, |part| part.cut())
}

fn first_line(items: &mut [Item]) -> Option<&mut Line> {
    items.iter_mut().find_map(|item| match item {
        Item::Line(line) | Item::BlockPicture(line) => Some(line),
        Item::Uncut(stack) => first_line(&mut stack.items),
        Item::Table(rows) => rows
            .cells_mut()
            .find_map(|cell| first_line(&mut cell.stack.items)),
        Item::Space(_)
        | Item::PageBreak
        | Item::PageEnd(_)
        | Item::Beside(_)
        | Item::Floated { .. }
        | Item::DecorationStart(_)
        | Item::DecorationEnd
        | Item::EmptyBlock { .. } => None,
    })
}

fn insert_beside_first_line(items: &mut Vec<Item>, beside: Line) {
    let holds_line = |item: &mut Item| first_line(std::slice::from_mut(item)).is_some();
    let Some(index) = items.iter_mut().position(holds_line) else {
        return;
    };
    match &mut items[index] {
        Item::Table(rows) => insert_beside_table_first_line(rows, beside),
        Item::Uncut(stack) => insert_beside_first_line(&mut stack.items, beside),
        _ => items.insert(index + 1, Item::Beside(beside)),
    }
}

fn insert_beside_table_first_line(rows: &mut table_rows::Rows, beside: Line) {
    let cell_with_line = rows
        .cells_mut()
        .find_map(|cell| first_line(&mut cell.stack.items).is_some().then_some(cell));
    if let Some(cell) = cell_with_line {
        insert_beside_first_line(&mut cell.stack.items, beside);
    }
}

impl<'a> Flow<'a> {
    fn new(
        dimensions: &Dimensions,
        geometry: &'a Geometry,
        measurer: &'a dyn Measurer,
        language: Option<&LanguageTag>,
        link_targets: &'a [LinkTarget],
        decorated_runs: &'a [DecoratedRun],
    ) -> Flow<'a> {
        let language_to_split = language.filter(|_| dimensions.long_words == LongWords::Split);
        Flow {
            geometry,
            line_breaker: LineBreaker {
                measurer,
                hyphenator: Hyphenator::for_language(language_to_split),
                text_size: geometry.text_size,
                line_spacing: dimensions.line_spacing,
                decorated_runs,
            },
            picked_alignment: dimensions.picked_alignment,
            items: Vec::new(),
            lane: geometry.column_lane(),
            wide_table_cell: None,
            page_ends_inside: PageEndsInside::Allowed,
            links: ChapterLinks::of(link_targets),
            characters: CharacterCount(0),
        }
    }

    fn sides_of(&self, sides: Sides<Length>, containing_width: Pixels) -> Sides<Pixels> {
        sides.map(|side| self.geometry.resolved(side, containing_width))
    }

    fn look_of(&self, style: &BlockStyle) -> Look {
        Look::of(style.decoration, self.geometry.text_size)
    }

    fn insets_of(&self, style: &BlockStyle, containing_width: Pixels) -> Insets {
        Insets {
            margin: self.sides_of(style.margin, containing_width),
            border: self.look_of(style).border_widths(),
            padding: self.sides_of(style.padding, containing_width),
        }
    }

    fn frame_inside(&self, style: &BlockStyle, insets: &Insets, containing: Frame) -> Frame {
        let frame = containing.inset_by(insets.left(), insets.right());
        let percent_base = match style.width {
            Length::Auto => frame.percent_base,
            Length::Percent(share) => containing.percent_base.map(|base| base * share),
            Length::Pixels(_) | Length::TextSizes(_) => {
                Some(self.geometry.resolved(style.width, containing.width))
            }
        };
        Frame {
            percent_base,
            ..frame
        }
    }

    fn frame_in_flow(&self, block: &Block, insets: &Insets, containing: Frame) -> Frame {
        let style = &block.style;
        let room = self.frame_inside(style, insets, containing);
        let has_width_of_its_own = !matches!(block.inside, Inside::Table(_))
            && self.look_of(style).is_visible()
            && (style.width != Length::Auto
                || style.min_width != Length::ZERO
                || style.max_width.is_some());
        if !has_width_of_its_own {
            return room;
        }
        let lengths = Lengths {
            text_size: self.geometry.text_size,
            percent_base: containing.percent_base,
        };
        let most = style.max_width.and_then(|width| lengths.width(width));
        let least = lengths.width(style.min_width).unwrap_or(Pixels::ZERO);
        let width = lengths
            .width(style.width)
            .unwrap_or(room.width)
            .min(most.unwrap_or(Pixels(f32::INFINITY)))
            .max(least);
        Frame {
            left: left_in(room, width, &style.margin),
            width,
            percent_base: room.percent_base.map(|_| width),
            ..room
        }
    }

    fn decorated_block(
        &self,
        style: &BlockStyle,
        insets: &Insets,
        sides: Range<Pixels>,
    ) -> Option<DecoratedBlock> {
        let look = self.look_of(style);
        look.is_visible().then(|| DecoratedBlock {
            sides,
            look,
            padding: insets.padding,
            wide_table_part: self.wide_table_cell.as_ref().map(|cell| cell.part.clone()),
        })
    }

    fn add_decorated(&mut self, around: DecoratedInside, add_inside: impl FnOnce(&mut Self)) {
        let DecoratedInside {
            block,
            space_above,
            space_below,
        } = around;
        let is_decorated = block.is_some();
        self.items
            .extend(block.map(|block| FlowItem::DecorationStart(Box::new(block))));
        if space_above > Pixels::ZERO {
            self.items.push(FlowItem::Space(space_above));
        }
        add_inside(self);
        let ends_its_page = is_decorated && matches!(self.items.last(), Some(FlowItem::PageBreak));
        if ends_its_page {
            self.items.pop();
        }
        if space_below > Pixels::ZERO {
            self.items.push(FlowItem::Space(space_below));
        }
        if is_decorated {
            self.items.push(FlowItem::DecorationEnd);
        }
        if ends_its_page {
            self.items.push(FlowItem::PageBreak);
        }
    }

    fn add_block(&mut self, block: &Block, containing: Frame) {
        let style = &block.style;
        if let Some(side) = style.floated_at {
            let start = self.characters;
            let floated = self.floated_block(block, side, start, containing);
            self.characters = floated.characters.end;
            return self.items.push(FlowItem::Floated(Box::new(floated)));
        }
        self.add_break(style.break_before);
        let page_ends_around = self.page_ends_inside;
        if style.break_inside == BreakInside::Avoid {
            self.page_ends_inside = PageEndsInside::Avoided;
            self.items.push(FlowItem::KeptWholeStart);
        }
        let insets = self.insets_of(style, containing.width);
        let insets_outside = insets.outside(&block.inside);
        let Insets { margin, .. } = insets_outside;
        let Sides {
            top: space_above,
            right: space_at_right,
            bottom: space_below,
            left: space_at_left,
        } = insets_outside.inside_margin();
        self.items.push(FlowItem::BlockStart {
            margin_top: margin.top,
            clear: style.clear,
        });
        let frame = self.frame_in_flow(block, &insets_outside, containing);
        let sides = frame.left - space_at_left..frame.right() + space_at_right;
        let decorated = match &block.inside {
            Inside::Table(_) | Inside::Picture(_) => None,
            _ => self.decorated_block(style, &insets, sides.clone()),
        };
        let around = DecoratedInside {
            block: decorated,
            space_above,
            space_below,
        };
        let has_border_across =
            insets.border.top > Pixels::ZERO || insets.border.bottom > Pixels::ZERO;
        match (holds_nothing(&block.inside), around) {
            (
                true,
                DecoratedInside {
                    block: Some(decorated),
                    ..
                },
            ) if has_border_across => {
                let height = self.given_height(style, containing.width);
                let item = Item::EmptyBlock {
                    block: decorated,
                    height: space_above + height.unwrap_or(Pixels::ZERO) + space_below,
                };
                let room = containing.inset_by(margin.left, margin.right);
                self.push_piece(item, sides, style, &insets, room);
            }
            (true, around) => {
                let height = self.given_height(style, containing.width);
                self.add_decorated(around, |flow| {
                    if let Some(height) = height.filter(|height| *height > Pixels::ZERO) {
                        flow.items.push(FlowItem::Space(height));
                    }
                });
            }
            (false, around) => self.add_decorated(around, |flow| {
                flow.add_inside(block, &insets, frame, containing);
            }),
        }
        self.items.push(FlowItem::BlockEnd {
            margin_bottom: margin.bottom,
        });
        if style.break_inside == BreakInside::Avoid {
            self.page_ends_inside = page_ends_around;
            self.items.push(FlowItem::KeptWholeEnd);
        }
        self.add_break(style.break_after);
    }

    fn add_break(&mut self, page_break: Break) {
        match page_break {
            Break::Auto => {}
            Break::Avoid => self.items.push(FlowItem::PageEndAvoided),
            Break::Page => self.items.push(FlowItem::PageBreak),
        }
    }

    fn page_ends_in(&self, break_inside: BreakInside) -> PageEndsInside {
        match break_inside {
            BreakInside::Auto => self.page_ends_inside,
            BreakInside::Avoid => PageEndsInside::Avoided,
        }
    }

    fn given_height(&self, style: &BlockStyle, containing_width: Pixels) -> Option<Pixels> {
        match style.height {
            Length::Auto | Length::Percent(_) => None,
            height => Some(self.geometry.resolved(height, containing_width)),
        }
    }

    fn add_inside(&mut self, block: &Block, insets: &Insets, frame: Frame, containing: Frame) {
        let style = &block.style;
        let height = self.given_height(style, containing.width);
        if height.is_some() {
            self.items.push(FlowItem::HeightStart);
        }
        match &block.inside {
            Inside::Blocks(blocks) => {
                for inner in blocks {
                    self.add_block(inner, frame);
                }
            }
            Inside::Lines(inlines) => self.add_lines(inlines, style, frame),
            Inside::ListItem(item) => self.add_list_item(item, style, frame),
            Inside::Table(table) => self.add_table(table, style, insets, height, frame),
            Inside::Picture(picture) => {
                let percent_base = containing.percent_base;
                self.add_block_picture(
                    picture,
                    style,
                    insets,
                    Frame {
                        percent_base,
                        ..frame
                    },
                );
            }
        }
        if let Some(height) = height {
            self.items.push(FlowItem::HeightEnd(height));
        }
    }

    fn push_piece(
        &mut self,
        item: Item,
        edges: Range<Pixels>,
        style: &BlockStyle,
        insets: &Insets,
        containing: Frame,
    ) {
        let width = edges.end - edges.start;
        let width_beside_floated = match (&item, style.width) {
            (Item::EmptyBlock { .. }, Length::Auto) => WidthBesideFloated::Narrowed,
            _ => WidthBesideFloated::Kept,
        };
        let least_width = match width_beside_floated {
            WidthBesideFloated::Narrowed => (insets.border.left + insets.border.right)
                .max(THINNEST_EMPTY_BLOCK)
                .min(width),
            WidthBesideFloated::Kept => width,
        };
        self.items.push(FlowItem::Piece(Box::new(Piece {
            item,
            containing,
            left: edges.start,
            width,
            least_width,
            margin: style.margin,
            margin_right: insets.margin.right.max(Pixels::ZERO),
            lane: self.lane,
            kept_below: None,
            width_beside_floated,
        })));
    }

    fn floated_block(
        &mut self,
        block: &Block,
        side: TextSide,
        start: CharacterCount,
        containing: Frame,
    ) -> FloatedBlock {
        let style = &block.style;
        let insets = self.insets_of(style, containing.width);
        let insets_outside = insets.outside(&block.inside);
        let Insets { margin, .. } = insets_outside;
        let around = insets_outside.inside_margin();
        let width_inside = self.floated_width(block, &insets, containing);
        let width = insets_outside.left() + width_inside + insets_outside.right();
        let left = match side {
            TextSide::Left => containing.left,
            TextSide::Right => containing.right() - width,
        };
        let frame = Frame {
            left: left + insets_outside.left(),
            width: width_inside,
            percent_base: Some(width_inside),
            ..containing
        };
        let lane = match side {
            TextSide::Left => Lane {
                right: left + width,
                ..self.lane
            },
            TextSide::Right => Lane { left, ..self.lane },
        };
        let characters_around = std::mem::replace(&mut self.characters, start);
        let page_ends_inside = self.page_ends_in(style.break_inside);
        let mut stack = self.stack_apart(
            lane,
            self.wide_table_cell.clone(),
            page_ends_inside,
            |flow| {
                if !holds_nothing(&block.inside) {
                    flow.add_inside(block, &insets, frame, containing);
                }
            },
        );
        let is_table = matches!(block.inside, Inside::Table(_));
        if let Some(height) = self.given_height(style, containing.width)
            && !is_table
        {
            stack.add_space_below(height - stack.height);
        }
        let sides = left + margin.left..left + width - margin.right;
        let decorated = match &block.inside {
            Inside::Table(_) | Inside::Picture(_) => None,
            _ => self.decorated_block(style, &insets, sides),
        };
        let is_decorated = decorated.is_some();
        stack.add_space_above(around.top);
        stack
            .items
            .splice(0..0, decorated.map(Item::DecorationStart));
        stack.add_space_below(around.bottom);
        if is_decorated {
            end_decoration_in(&mut stack.items);
        }
        stack.add_space_above(margin.top);
        let end = std::mem::replace(&mut self.characters, characters_around);
        FloatedBlock {
            side,
            clear: style.clear,
            containing,
            left,
            width,
            margin_below: margin.bottom,
            stack,
            characters: start..end,
        }
    }

    fn lines_style_of(&self, style: &BlockStyle, containing_width: Pixels) -> LinesStyle {
        LinesStyle {
            text_style: TextStyle {
                text_direction: style.text_direction,
                ..self.line_breaker.text_style_of(style.font)
            },
            line_height: style.line_height,
            alignment: style.alignment,
            picked_alignment: self.picked_alignment.filter(|_| style.is_paragraph),
            white_space: style.white_space,
            first_line_indent: self.geometry.resolved(style.text_indent, containing_width),
            text_direction_source: style.text_direction_source,
            least_lines: style.least_lines,
        }
    }

    fn picture_room(
        &self,
        widths: LineWidths,
        text_style: TextStyle,
        block_line_height: LineHeight,
        frame: Frame,
        content_width: ContentWidth,
    ) -> PictureRoom {
        PictureRoom {
            widths,
            height: frame.height,
            strut: self.block_strut(text_style, block_line_height),
            block_line_height,
            percent_base: frame.percent_base,
            content_width,
        }
    }

    fn block_strut(&self, style: TextStyle, line_height: LineHeight) -> Strut {
        let line_spacing = self.line_breaker.line_spacing;
        self.line_breaker
            .strut_of(style, line_spacing.line_height_of_block(line_height))
    }

    fn add_lines(&mut self, inlines: &[Inline], style: &BlockStyle, frame: Frame) {
        let mut lines_style = self.lines_style_of(style, frame.width);
        if is_missing_picture_alone(inlines) {
            lines_style.alignment = Alignment::Centred;
        }
        self.add_segments(inlines, self.characters, &lines_style, frame);
        self.links.add_inlines(inlines, self.characters);
        self.characters += length_of(inlines);
    }

    fn add_segments(
        &mut self,
        inlines: &[Inline],
        start: CharacterCount,
        style: &LinesStyle,
        frame: Frame,
    ) {
        let segments = segments_of(
            inlines,
            start,
            style.text_style.text_direction,
            style.text_direction_source,
        );
        let item_count_before = self.items.len();
        for (index, segment) in segments.iter().enumerate() {
            let (indent, first_line_kind) = match index {
                0 => (style.first_line_indent, LineKind::FirstInBlock),
                _ => (Pixels::ZERO, LineKind::AfterLineBreak),
            };
            self.add_segment(segment, style, frame, indent, first_line_kind);
        }
        self.count_lines_after_texts(item_count_before, style.least_lines);
    }

    fn count_lines_after_texts(&mut self, first_item: usize, least: LeastLines) {
        let mut texts: Vec<&mut UnbrokenText> = self.items[first_item..]
            .iter_mut()
            .filter_map(|item| match item {
                FlowItem::Text(text) => Some(&mut **text),
                _ => None,
            })
            .collect();
        let mut after_text = 0;
        for text in texts.iter_mut().rev() {
            text.block_lines.after_text = after_text;
            after_text = text.lines_to_block_end(least.after_page_end, &self.line_breaker);
        }
        if let Some(first) = texts.first_mut() {
            first.block_lines.starts_block = true;
        }
    }

    fn add_segment(
        &mut self,
        segment: &Segment,
        style: &LinesStyle,
        frame: Frame,
        first_line_indent: Pixels,
        first_line_kind: LineKind,
    ) {
        let text_direction = segment.text_direction;
        let text_style = TextStyle {
            text_direction,
            ..style.text_style
        };
        let space_width = self.line_breaker.measurer.width_of(" ", text_style);
        let line_widths = LineWidths {
            first: frame.width - first_line_indent,
            rest: frame.width,
        };
        let picture_room = self.picture_room(
            line_widths,
            text_style,
            style.line_height,
            frame,
            ContentWidth::Natural,
        );
        let Words { words, floated } =
            self.line_breaker
                .words_of(segment, text_style, picture_room, style.white_space);
        let mut text_kind = first_line_kind;
        let floated: VecDeque<FloatedInText> = floated
            .into_iter()
            .filter_map(|floated| {
                let side = floated.block.style.floated_at?;
                let inside = &floated.block.inside;
                let line_spacing = self.line_breaker.line_spacing;
                let is_line_height_own = matches!(inside, Inside::Lines(_))
                    && floated.block.style.line_height != style.line_height;
                if is_line_height_own {
                    self.line_breaker.line_spacing = line_spacing.where_book_sets_none();
                }
                let mut block = self.floated_block(floated.block, side, floated.start, frame);
                self.line_breaker.line_spacing = line_spacing;
                if floated.point == PointAmongWords::TEXT_START {
                    text_kind = block.take_line_kind(text_kind, inside);
                } else {
                    block.take_line_kind(LineKind::Wrapped, inside);
                }
                Some(FloatedInText {
                    point: floated.point,
                    block,
                })
            })
            .collect();
        let holds_picture = segment
            .inlines
            .iter()
            .any(|inline| matches!(inline, Inline::Picture(_)));
        if words.is_empty() && !segment.ends_in_line_break && !holds_picture {
            for floated in floated {
                self.items.push(FlowItem::Floated(Box::new(floated.block)));
            }
            return;
        }
        self.push_text(UnbrokenText {
            words: WaitingWords::from(words),
            floated,
            first_line: Some(FirstLine {
                start: segment.start,
                indent: first_line_indent,
                kind: text_kind,
                markers: Vec::new(),
            }),
            look: TextLook {
                strut: picture_room.strut,
                text_size: text_style.size,
                alignment: line_alignment(style.alignment, style.picked_alignment, text_direction),
                white_space: style.white_space,
                space_width,
                text_direction,
            },
            containing: frame,
            lane: self.lane,
            wide_table_cell: self.wide_table_cell.clone(),
            kept_below_last_line: None,
            block_lines: BlockLines {
                starts_block: false,
                least: style.least_lines,
                after_text: 0,
            },
        });
    }

    fn push_text(&mut self, text: UnbrokenText) {
        self.items.push(FlowItem::Text(Box::new(text)));
    }

    fn add_list_item(&mut self, item: &ListItem, style: &BlockStyle, frame: Frame) {
        let item_count_before = self.items.len();
        for block in &item.blocks {
            self.add_block(block, frame);
        }
        let Some(marker) = &item.outside_marker else {
            return;
        };
        let lines_style = self.lines_style_of(style, frame.width);
        if first_line_holder(&mut self.items[item_count_before..]).is_none() {
            let no_inlines = Segment {
                inlines: Vec::new(),
                start: self.characters,
                ends_in_line_break: true,
                text_direction: style.text_direction,
                runs_around: RunsAround::default(),
            };
            let (indent, kind) = (Pixels::ZERO, LineKind::FirstInBlock);
            self.add_segment(&no_inlines, &lines_style, frame, indent, kind);
        }
        let marker = self.marker_beside(marker, lines_style.text_style, frame);
        let marker_lane = self.lane;
        let is_in_wide_table = self.wide_table_cell.is_some();
        match first_line_holder(&mut self.items[item_count_before..]) {
            Some(FirstLineHolder::Text(text)) => text.hold_marker(marker),
            Some(FirstLineHolder::Item(item)) => {
                let Some(line) = first_line(std::slice::from_mut(item)) else {
                    return;
                };
                if line.wide_table_cell.is_none() || is_in_wide_table {
                    return line.hold_marker(marker);
                }
                let mut marker_line = Line {
                    kind: LineKind::Wrapped,
                    lane: marker_lane,
                    words: Vec::new(),
                    pictures: Vec::new(),
                    grounds: Vec::new(),
                    borders: Vec::new(),
                    wide_table_cell: None,
                    floated_line_starts: Vec::new(),
                    ..*line
                };
                marker_line.hold_marker(marker);
                if let Item::Table(rows) = item {
                    insert_beside_table_first_line(rows, marker_line);
                }
            }
            None => {}
        }
    }

    fn marker_beside(&self, marker: &Marker, item_style: TextStyle, frame: Frame) -> MarkerBeside {
        let measurer = self.line_breaker.measurer;
        let text_direction = item_style.text_direction;
        let (words, pictures) = match marker {
            Marker::Text(span) => {
                let look = self
                    .line_breaker
                    .look_of(span, item_style, span.line_height);
                let style = look.style;
                let start = self.characters;
                let words =
                    self.line_breaker
                        .words_in(&span.text, look, start, Counting::Uncounted);
                let width = words
                    .iter()
                    .fold(Pixels::ZERO, |width, word| width + word.width());
                let width_with_space = measurer.width_of(&span.text, style);
                let line_frame = LineFrame {
                    left: match style.text_direction {
                        TextDirection::LeftToRight => frame.left - width_with_space,
                        TextDirection::RightToLeft => frame.right() + width_with_space - width,
                    },
                    width,
                };
                let line = BrokenLine {
                    words,
                    is_last_in_block: true,
                };
                let positioned = position_words(
                    line.as_words(),
                    line_frame,
                    LineAlignment::Start,
                    Pixels::ZERO,
                    style.text_direction,
                );
                (positioned.words, Vec::new())
            }
            Marker::Picture(file) => {
                let space_width = measurer.width_of(" ", item_style);
                let extent = marker_extent(file);
                let picture = Picture {
                    left: match item_style.text_direction {
                        TextDirection::LeftToRight => frame.left - space_width - extent.width,
                        TextDirection::RightToLeft => frame.right() + space_width,
                    },
                    top: -extent.height,
                    width: extent.width,
                    height: extent.height,
                    drawing: Drawing::File(file.href.clone()),
                    character_in_chapter: None,
                };
                (Vec::new(), vec![picture])
            }
        };
        MarkerBeside {
            words,
            pictures,
            text_direction,
        }
    }

    fn add_table(
        &mut self,
        table: &Table,
        style: &BlockStyle,
        insets: &Insets,
        height: Option<Pixels>,
        frame: Frame,
    ) {
        let grid = TableGrid::of(table, style, insets, frame.width, self.geometry);
        let column_widths = self.column_widths_of(table, &grid, frame);
        let width = column_widths
            .iter()
            .fold(grid.width_beside_cells(), |sum, width| sum + *width);
        let left = match style.text_direction {
            TextDirection::RightToLeft if width > frame.width => frame.right() - width,
            _ => left_in(frame, width, &style.margin),
        };
        let first_left = left + grid.space_around_cells.left;
        let table_columns: Vec<Range<Pixels>> = column_widths
            .into_iter()
            .scan(first_left, |left, width| {
                let table_column = *left..*left + width;
                *left = table_column.end + grid.gap_between_columns;
                Some(table_column)
            })
            .collect();
        let last_right = table_columns.last().map_or(first_left, |last| last.end);
        let edges = left..last_right + grid.space_around_cells.right;
        let table_edges = edges.clone();
        let wide_table = self.wide_table_of(table, &grid, &table_columns, &edges, frame);
        let wide_table_part = match &wide_table {
            Some(wide_table) => Some(wide_table.part()),
            None => self.wide_table_cell.as_ref().map(|cell| cell.part.clone()),
        };
        let look = TableLook {
            grid,
            edges,
            table_columns,
            wide_table_part,
        };
        let table_in_frame = TableInFrame {
            table,
            look: &look,
            wide_table: wide_table.as_ref(),
            frame,
        };
        let (rows, repeats) = self.rows_of(&table_in_frame);
        let mut rows = table_rows::Rows::of(
            rows,
            look,
            repeats,
            self.page_ends_inside == PageEndsInside::Avoided,
        );
        if let Some(height) = height {
            rows.stretch_to(height);
        }
        self.push_piece(
            Item::Table(Box::new(rows)),
            table_edges,
            style,
            insets,
            frame,
        );
    }

    fn rows_of(&mut self, table_in_frame: &TableInFrame) -> (Vec<table_rows::Row>, Repeats) {
        let TableInFrame { table, look, .. } = table_in_frame;
        let grid = &look.grid;
        let head_rows = 0..grid.body_rows.start;
        let foot_rows = grid.body_rows.end..grid.row_count;
        let start = self.characters;
        let length_of =
            |group: &Option<RowGroup>| group.as_ref().map_or(CharacterCount(0), RowGroup::length);
        let bodies_start = start + length_of(&table.head);
        let foot_start = bodies_start + table.bodies.iter().map(RowGroup::length).sum();
        let page_height = table_in_frame.frame.height;
        let mut repeats = Repeats {
            head: None,
            foot: RepeatedRows::tallest(foot_rows.clone(), grid, page_height),
        };
        let head = self.rows_in(head_rows.clone(), start, table_in_frame, &repeats);
        repeats = Repeats {
            head: RepeatedRows::of(&head, head_rows, grid, page_height),
            foot: None,
        };
        let foot = self.rows_in(foot_rows.clone(), foot_start, table_in_frame, &repeats);
        repeats.foot = RepeatedRows::of(&foot, foot_rows, grid, page_height);
        let bodies = self.rows_in(
            grid.body_rows.clone(),
            bodies_start,
            table_in_frame,
            &repeats,
        );
        self.characters = foot_start + length_of(&table.foot);
        (
            head.into_iter().chain(bodies).chain(foot).collect(),
            repeats,
        )
    }

    fn rows_in(
        &mut self,
        rows: Range<usize>,
        start: CharacterCount,
        table_in_frame: &TableInFrame,
        repeats: &Repeats,
    ) -> Vec<table_rows::Row> {
        self.characters = start;
        let grid = &table_in_frame.look.grid;
        let mut laid_out_rows: Vec<table_rows::Row> = table_in_frame
            .table
            .rows()
            .enumerate()
            .take(rows.end)
            .skip(rows.start)
            .map(|(index, row)| {
                let cells = row
                    .cells
                    .iter()
                    .zip(grid.cells_starting_in(index))
                    .map(|(cell, grid_cell)| {
                        let height_beside = repeats.height_beside(&grid_cell.area.rows, grid);
                        let page_ends_in_row = self.page_ends_in(row.break_inside);
                        let page_ends_inside = match cell.break_inside {
                            BreakInside::Auto => page_ends_in_row,
                            BreakInside::Avoid => PageEndsInside::Avoided,
                        };
                        self.cell_in(
                            table_in_frame,
                            cell,
                            grid_cell,
                            height_beside,
                            page_ends_inside,
                        )
                    })
                    .collect();
                table_rows::Row::of(cells)
            })
            .collect();
        table_rows::make_room_for_spanning_cells(
            &mut laid_out_rows,
            rows.start,
            grid.gap_between_rows,
        );
        laid_out_rows
    }

    fn cell_in(
        &mut self,
        table_in_frame: &TableInFrame,
        cell: &TableCell,
        grid_cell: &table_grid::Cell,
        height_beside_rows: Pixels,
        page_ends_inside: PageEndsInside,
    ) -> table_rows::Cell {
        let TableInFrame {
            look,
            wide_table,
            frame,
            ..
        } = table_in_frame;
        let grid = &look.grid;
        let half_gap = grid.gap_between_columns / 2.0;
        let columns = &grid_cell.area.columns;
        let sides = look.sides_of(columns);
        let offsets = wide_table.map_or(Pixels::ZERO..Pixels::ZERO, |wide_table| {
            wide_table.offsets()
        });
        let lane = Lane {
            left: match grid.is_leftmost_in_its_rows(&grid_cell.area) {
                true => self.lane.left + offsets.start,
                false => look.table_columns[columns.start - 1].end + half_gap,
            },
            right: match grid.is_rightmost_in_its_rows(&grid_cell.area) {
                true => self.lane.right + offsets.end,
                false => sides.end + half_gap,
            },
        };
        let wide_table_cell = match wide_table {
            Some(wide_table) => Some(wide_table.cell(columns)),
            None => self.wide_table_cell.clone(),
        };
        let cell_frame = Frame {
            left: sides.start,
            width: sides.end - sides.start,
            percent_base: Some(sides.end - sides.start),
            ..*frame
        }
        .inside_cell(grid_cell, height_beside_rows);
        let stack = self.stack_apart(lane, wide_table_cell, page_ends_inside, |flow| {
            for block in &cell.blocks {
                flow.add_block(block, cell_frame);
            }
        });
        table_rows::Cell::of(
            stack,
            grid_cell.area.rows.clone(),
            grid_cell.insets,
            cell.vertical_align,
        )
    }

    fn wide_table_of(
        &self,
        table: &Table,
        grid: &TableGrid,
        table_columns: &[Range<Pixels>],
        edges: &Range<Pixels>,
        frame: Frame,
    ) -> Option<Arc<WideTable>> {
        if self.wide_table_cell.is_some() {
            return None;
        }
        let mut are_filled = vec![false; grid.column_count];
        for (cell, grid_cell) in table.cells().zip(&grid.cells) {
            if !cell.blocks.is_empty() {
                are_filled[grid_cell.area.columns.clone()].fill(true);
            }
        }
        let first_filled = are_filled.iter().position(|is_filled| *is_filled)?;
        let last_filled = are_filled.iter().rposition(|is_filled| *is_filled)?;
        let table_columns = table_columns
            .iter()
            .enumerate()
            .map(|(column, table_column)| {
                if !are_filled[column] {
                    return table_column.start..table_column.start;
                }
                let with_borders = grid.with_borders(column, table_column);
                Range {
                    start: match column == first_filled {
                        true => edges.start,
                        false => with_borders.start,
                    },
                    end: match column == last_filled {
                        true => edges.end,
                        false => with_borders.end,
                    },
                }
            })
            .collect();
        WideTable::of(
            self.characters..self.characters + table.length(),
            table_columns,
            grid.widest_space_between_columns(),
            frame.left..frame.right(),
            self.lane,
            self.geometry.text_size,
            self.line_breaker.measurer,
        )
    }

    fn stack_apart(
        &mut self,
        lane: Lane,
        wide_table_cell: Option<wide_tables::Cell>,
        page_ends_inside: PageEndsInside,
        add_items: impl FnOnce(&mut Self),
    ) -> Stack {
        let items_around = std::mem::take(&mut self.items);
        let lane_around = std::mem::replace(&mut self.lane, lane);
        let cell_around = std::mem::replace(&mut self.wide_table_cell, wide_table_cell);
        let page_ends_around = std::mem::replace(&mut self.page_ends_inside, page_ends_inside);
        add_items(self);
        self.page_ends_inside = page_ends_around;
        self.lane = lane_around;
        self.wide_table_cell = cell_around;
        let items = std::mem::replace(&mut self.items, items_around);
        stack_of(items, self.line_breaker, page_ends_inside)
    }

    fn add_block_picture(
        &mut self,
        picture: &content::Picture,
        style: &BlockStyle,
        insets: &Insets,
        frame: Frame,
    ) {
        let start = self.characters;
        let block_style = self.line_breaker.text_style_of(style.font);
        let around = insets.inside_margin();
        let look = self.look_of(style);
        let frame_inside = frame.inside_picture_surround(around);
        let sides_around = |width: Pixels| {
            let width = around.left + width + around.right;
            let left = left_in(frame, width, &style.margin);
            left..left + width
        };
        match picture.shown() {
            Shown::Words(description) => {
                let described = self.description_box_of(
                    picture,
                    description,
                    style,
                    frame_inside,
                    start,
                    ContentWidth::Natural,
                );
                let sides = sides_around(described.width);
                let left = sides.start + around.left;
                let decorated = DecoratedInside {
                    block: self.decorated_block(style, insets, sides),
                    space_above: around.top,
                    space_below: around.bottom,
                };
                self.add_decorated(decorated, |flow| {
                    flow.add_description_box(
                        described,
                        frame_inside,
                        left,
                        start,
                        style.least_lines,
                    );
                });
            }
            Shown::Space => {
                let lengths = Lengths {
                    text_size: self.geometry.text_size,
                    percent_base: frame.percent_base,
                };
                let given = picture_size::given_sides(&picture.style, lengths);
                let decorated = DecoratedInside {
                    block: self.decorated_block(
                        style,
                        insets,
                        sides_around(given.width.unwrap_or(Pixels::ZERO)),
                    ),
                    space_above: around.top,
                    space_below: around.bottom,
                };
                self.add_decorated(decorated, |flow| {
                    if let Some(height) = given.height {
                        let height = height.min(frame_inside.height);
                        flow.items.push(FlowItem::Space(height));
                    }
                });
            }
            Shown::File(_) | Shown::Frame | Shown::Rectangle => {
                if let Some(space) = self.block_picture_space(
                    picture,
                    block_style,
                    frame_inside,
                    ContentWidth::Natural,
                ) && let Some(drawn) = self.line_breaker.drawn_in(space, picture, block_style)
                {
                    let sides = sides_around(space.width);
                    let mut line = self.block_picture_line(
                        space,
                        drawn,
                        style,
                        sides.start + around.left,
                        start,
                    );
                    line.surround_with(look, insets, &sides);
                    self.push_piece(Item::BlockPicture(line), sides, style, insets, frame);
                }
            }
        }
        self.characters = start + picture.length();
        self.links.add(picture.link, start..self.characters);
    }

    fn block_picture_space(
        &self,
        picture: &content::Picture,
        block_style: TextStyle,
        frame: Frame,
        content_width: ContentWidth,
    ) -> Option<Extent> {
        let percent_base = content_width.percent_base_for_picture(frame.percent_base);
        let space = self
            .line_breaker
            .space_of(picture, block_style, percent_base)?;
        Some(space.shrunk_to(frame.width, frame.height))
    }

    fn block_picture_line(
        &self,
        space: Extent,
        (drawing, drawn): (Drawing, Extent),
        style: &BlockStyle,
        left: Pixels,
        start: CharacterCount,
    ) -> Line {
        let text_style = self.line_breaker.text_style_of(style.font);
        let strut = self.block_strut(text_style, style.line_height);
        Line {
            top: Pixels::ZERO,
            height: space.height,
            baseline: space.height,
            text_top: space.height - strut.above_baseline,
            text_height: strut.line_height(),
            text_size: text_style.size,
            start,
            kind: LineKind::FirstInBlock,
            lane: self.lane,
            words: Vec::new(),
            pictures: vec![Picture {
                left,
                top: Pixels::ZERO,
                width: drawn.width,
                height: drawn.height,
                drawing,
                character_in_chapter: Some(start),
            }],
            grounds: Vec::new(),
            borders: Vec::new(),
            wide_table_cell: self.wide_table_cell.clone(),
            floated_line_starts: Vec::new(),
        }
    }

    fn description_box_of(
        &self,
        picture: &content::Picture,
        description: &str,
        style: &BlockStyle,
        frame: Frame,
        start: CharacterCount,
        content_width: ContentWidth,
    ) -> DescriptionBox {
        let block_style = self.line_breaker.text_style_of(style.font);
        let room = self.picture_room(
            LineWidths::all(frame.width),
            block_style,
            style.line_height,
            frame,
            content_width,
        );
        self.line_breaker.description_box(
            picture,
            description,
            block_style,
            start,
            frame.width,
            room,
        )
    }

    fn add_description_box(
        &mut self,
        described: DescriptionBox,
        frame: Frame,
        left: Pixels,
        start: CharacterCount,
        least_lines: LeastLines,
    ) {
        self.items.push(FlowItem::HeightStart);
        self.push_text(UnbrokenText {
            words: WaitingWords::from(described.words),
            floated: VecDeque::new(),
            first_line: Some(FirstLine {
                start,
                indent: Pixels::ZERO,
                kind: LineKind::FirstInBlock,
                markers: Vec::new(),
            }),
            look: TextLook {
                strut: described.lines.strut,
                text_size: described.lines.text_size,
                alignment: LineAlignment::Start,
                white_space: WhiteSpace::Collapsed,
                space_width: described.lines.space_width,
                text_direction: described.lines.text_direction,
            },
            containing: Frame {
                left,
                width: described.width,
                ..frame
            },
            lane: self.lane,
            wide_table_cell: self.wide_table_cell.clone(),
            kept_below_last_line: None,
            block_lines: BlockLines {
                starts_block: true,
                least: least_lines,
                after_text: 0,
            },
        });
        self.items.push(FlowItem::HeightEnd(described.height));
    }

    fn grey_style(&self) -> TextStyle {
        TextStyle {
            tone: Tone::Grey,
            ..TextStyle::reading(self.geometry.text_size)
        }
    }

    fn add_grey_centred_text(&mut self, text: &str, frame: Frame) {
        let style = BlockStyle {
            alignment: Alignment::Centred,
            ..BlockStyle::default()
        };
        let lines_style = LinesStyle {
            text_style: self.grey_style(),
            ..self.lines_style_of(&style, frame.width)
        };
        let inlines = [grey_text(text, lines_style.text_style)];
        let item_count_before = self.items.len();
        self.add_segments(&inlines, self.characters, &lines_style, frame);
        for item in &mut self.items[item_count_before..] {
            if let FlowItem::Text(text) = item {
                text.show_as_notice();
            }
        }
    }
}

fn grey_text(text: &str, style: TextStyle) -> Inline {
    Inline::Text(Span {
        text: text.to_string(),
        font: Font {
            size: Size::Pixels(style.size),
            weight: style.weight,
            is_italic: style.is_italic,
            typeface: style.typeface,
        },
        line_height: LineHeight::Normal,
        link: None,
        decorated_run: None,
    })
}

#[cfg(test)]
mod tests;
