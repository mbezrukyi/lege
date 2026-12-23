use std::borrow::Cow;
use std::ops::Range;
use std::rc::Rc;
use std::sync::Arc;

use content::{
    Block, CharacterCount, DecoratedRun, DecoratedRunIndex, DirectedRun, EmptyBlock, Font, Inline,
    Length, LineHeight, Marker, OBJECT_REPLACEMENT_CHARACTER, PICTURE_LENGTH, Picture, PictureFile,
    PictureStyle, Shown, Size, Span, TextDirection, TextDirectionSource, VerticalAlign, WhiteSpace,
};
use unicode_bidi::Level;
use unicode_linebreak::{BreakClass, break_property};

use crate::content_width::ContentWidth;
use crate::decorated_runs::{MeasuredRun, RunEdge, RunsAround, run_holding};
use crate::decoration::Surround;
use crate::embedding_levels::{
    first_letter_direction, level_of, levels_by_inline, levels_in, text_direction_at,
};
use crate::hyphenation::{BreakOpportunity, HyphenAtBreak, Hyphenator, first_compound_part_end};
use crate::line_box::{PlacedPicture, Strut, VerticalPlace, room_for_picture};
use crate::pages::{Drawing, marker_extent};
use crate::picture_size::{self, Extent, Lengths};
use crate::{LineSpacing, Measurer, Pixels, TextSizes, TextStyle, Tone};

const HYPHEN: char = '-';
const NON_BREAKING_SPACE: char = '\u{a0}';
const SPACE: char = ' ';
const LINE_BREAK: char = '\n';
const SUBSCRIPT_DROP: TextSizes = TextSizes(1.0 / 5.0);
const SUPERSCRIPT_RISE: TextSizes = TextSizes(1.0 / 3.0);
const NO_LIMIT: Pixels = Pixels(f32::INFINITY);
const RECTANGLE_WIDTH: TextSizes = TextSizes(0.5);
const WIDTH_LOST_TO_ROUNDING: Pixels = Pixels(0.01);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Counting {
    Counted,
    Uncounted,
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct MeasuredPiece {
    pub(crate) text: String,
    pub(crate) style: TextStyle,
    pub(crate) line_height: LineHeight,
    pub(crate) level: Level,
    pub(crate) width: Pixels,
    pub(crate) characters_in_chapter: Option<Range<CharacterCount>>,
    pub(crate) picture: Option<Box<InlinePicture>>,
    pub(crate) decorated_run: Option<Arc<MeasuredRun>>,
    pub(crate) run_edge: Option<RunEdge>,
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct InlinePicture {
    pub(crate) height: Pixels,
    pub(crate) surround: Surround,
    pub(crate) place: VerticalPlace,
    pub(crate) drawn: Option<DrawnPicture>,
    pub(crate) description: Option<DescriptionLines>,
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct DrawnPicture {
    pub(crate) drawing: Drawing,
    pub(crate) width: Pixels,
    pub(crate) height: Pixels,
    pub(crate) character_in_chapter: Option<CharacterCount>,
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct DescriptionLines {
    pub(crate) lines: Vec<BrokenLine>,
    pub(crate) strut: Strut,
    pub(crate) text_size: Pixels,
    pub(crate) space_width: Pixels,
    pub(crate) text_direction: TextDirection,
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct DescriptionBox {
    pub(crate) width: Pixels,
    pub(crate) height: Pixels,
    pub(crate) words: Vec<UnbrokenWord>,
    pub(crate) lines: DescriptionLines,
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct UnbrokenWord {
    pub(crate) pieces: Vec<MeasuredPiece>,
    pub(crate) start: CharacterCount,
    pub(crate) space_before: Option<Level>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct LettersLook {
    pub(crate) style: TextStyle,
    pub(crate) line_height: LineHeight,
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Words<'a> {
    pub(crate) words: Vec<UnbrokenWord>,
    pub(crate) floated: Vec<FloatedAmongWords<'a>>,
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct FloatedAmongWords<'a> {
    pub(crate) block: &'a Block,
    pub(crate) start: CharacterCount,
    pub(crate) point: PointAmongWords,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct PointAmongWords {
    pub(crate) whole_words_before: usize,
    pub(crate) word_pieces_before: usize,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct PictureRoom {
    pub(crate) widths: LineWidths,
    pub(crate) height: Pixels,
    pub(crate) strut: Strut,
    pub(crate) block_line_height: LineHeight,
    pub(crate) percent_base: Option<Pixels>,
    pub(crate) content_width: ContentWidth,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
enum PieceBefore {
    #[default]
    Nothing,
    Letters,
    Picture,
    KeptSpacesAlone,
    KeptSpacesAfterText,
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Segment {
    pub(crate) inlines: Vec<Inline>,
    pub(crate) start: CharacterCount,
    pub(crate) ends_in_line_break: bool,
    pub(crate) text_direction: TextDirection,
    pub(crate) runs_around: RunsAround,
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct BrokenLine {
    pub(crate) words: Vec<UnbrokenWord>,
    pub(crate) is_last_in_block: bool,
}

pub(crate) struct LineWords<'a> {
    pub(crate) words: Vec<&'a UnbrokenWord>,
    pub(crate) is_last_in_block: bool,
}

#[derive(Debug, Clone)]
pub(crate) struct WaitingWords {
    all: Rc<Vec<UnbrokenWord>>,
    taken: usize,
    rest_of_first: Option<UnbrokenWord>,
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct LineEnd {
    pub(crate) whole_words: usize,
    split: Option<(UnbrokenWord, UnbrokenWord)>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct LineWidths {
    pub(crate) first: Pixels,
    pub(crate) rest: Pixels,
}

impl PointAmongWords {
    pub(crate) const TEXT_START: PointAmongWords = PointAmongWords {
        whole_words_before: 0,
        word_pieces_before: 0,
    };

    pub(crate) fn is_inside_later_word(self) -> bool {
        self.whole_words_before > 0 && self.word_pieces_before > 0
    }

    pub(crate) fn is_inside(self, word: usize) -> bool {
        self.whole_words_before == word && self.word_pieces_before > 0
    }

    pub(crate) fn after_line_with(self, whole_words: usize) -> PointAmongWords {
        match self.whole_words_before.checked_sub(whole_words) {
            Some(whole_words_before) => PointAmongWords {
                whole_words_before,
                ..self
            },
            None => PointAmongWords::TEXT_START,
        }
    }
}

impl From<Vec<UnbrokenWord>> for WaitingWords {
    fn from(words: Vec<UnbrokenWord>) -> Self {
        WaitingWords {
            all: Rc::new(words),
            taken: 0,
            rest_of_first: None,
        }
    }
}

impl WaitingWords {
    pub(crate) fn iter(&self) -> impl Iterator<Item = &UnbrokenWord> {
        let whole_words = self.taken + usize::from(self.rest_of_first.is_some());
        self.rest_of_first
            .iter()
            .chain(self.all.iter().skip(whole_words))
    }

    pub(crate) fn first(&self) -> Option<&UnbrokenWord> {
        self.iter().next()
    }

    pub(crate) fn len(&self) -> usize {
        self.all.len() - self.taken
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.len() == 0
    }

    pub(crate) fn change_each(&mut self, change: impl FnMut(&mut UnbrokenWord)) {
        Rc::make_mut(&mut self.all).iter_mut().for_each(change);
    }

    pub(crate) fn pass_line(&mut self, end: LineEnd) {
        if end.whole_words > 0 {
            self.taken += end.whole_words;
            self.rest_of_first = None;
        }
        if let Some((_, tail)) = end.split {
            self.rest_of_first = Some(tail);
        }
    }
}

impl LineEnd {
    pub(crate) fn after(whole_words: usize) -> LineEnd {
        LineEnd {
            whole_words,
            split: None,
        }
    }

    pub(crate) fn is_after_all(&self, words: &WaitingWords) -> bool {
        self.whole_words == words.len()
    }

    pub(crate) fn words_in<'a>(
        &'a self,
        words: &'a WaitingWords,
    ) -> impl Iterator<Item = &'a UnbrokenWord> {
        let split_word = self.split.iter().map(|(head, _)| head);
        words.iter().take(self.whole_words).chain(split_word)
    }

    pub(crate) fn line_in<'a>(&'a self, words: &'a WaitingWords) -> LineWords<'a> {
        LineWords {
            words: self.words_in(words).collect(),
            is_last_in_block: self.split.is_none() && self.is_after_all(words),
        }
    }
}

impl BrokenLine {
    pub(crate) fn as_words(&self) -> LineWords<'_> {
        LineWords {
            words: self.words.iter().collect(),
            is_last_in_block: self.is_last_in_block,
        }
    }
}

impl LineWidths {
    pub(crate) fn all(width: Pixels) -> LineWidths {
        LineWidths {
            first: width,
            rest: width,
        }
    }
}

#[derive(Clone, Copy)]
pub(crate) struct LineBreaker<'a> {
    pub(crate) measurer: &'a dyn Measurer,
    pub(crate) hyphenator: Hyphenator,
    pub(crate) text_size: Pixels,
    pub(crate) line_spacing: LineSpacing,
    pub(crate) decorated_runs: &'a [DecoratedRun],
}

impl MeasuredPiece {
    fn measured(
        text: String,
        LettersLook { style, line_height }: LettersLook,
        level: Level,
        characters_in_chapter: Option<Range<CharacterCount>>,
        measurer: &dyn Measurer,
    ) -> MeasuredPiece {
        let style = TextStyle {
            text_direction: text_direction_at(level),
            ..style
        };
        MeasuredPiece {
            width: measurer.width_of(&text, style),
            text,
            style,
            line_height,
            level,
            characters_in_chapter,
            picture: None,
            decorated_run: None,
            run_edge: None,
        }
    }

    fn at_edge(run: Arc<MeasuredRun>, run_edge: RunEdge, level: Level) -> MeasuredPiece {
        MeasuredPiece {
            text: String::new(),
            style: TextStyle::reading(Pixels::ZERO),
            line_height: LineHeight::Normal,
            level,
            width: run.width_at(run_edge),
            characters_in_chapter: None,
            picture: None,
            decorated_run: Some(run),
            run_edge: Some(run_edge),
        }
    }

    fn part_with(
        &self,
        text: String,
        characters_in_chapter: Option<Range<CharacterCount>>,
        measurer: &dyn Measurer,
    ) -> MeasuredPiece {
        MeasuredPiece {
            decorated_run: self.decorated_run.clone(),
            ..MeasuredPiece::measured(
                text,
                LettersLook {
                    style: self.style,
                    line_height: self.line_height,
                },
                self.level,
                characters_in_chapter,
                measurer,
            )
        }
    }

    fn holds_letters(&self) -> bool {
        self.picture.is_none() && self.run_edge.is_none()
    }

    pub(crate) fn holds_spaces_alone(&self) -> bool {
        self.picture.is_none() && self.text.chars().all(|character| character == SPACE)
    }

    fn is_in(&self, run: &MeasuredRun) -> bool {
        MeasuredRun::chain(self.decorated_run.as_ref())
            .iter()
            .any(|holding| holding.is_same(run))
    }

    fn can_take(&self, next: &MeasuredPiece) -> bool {
        let are_characters_side_by_side =
            match (&self.characters_in_chapter, &next.characters_in_chapter) {
                (Some(characters), Some(next_characters)) => {
                    characters.end == next_characters.start
                }
                (None, None) => true,
                _ => false,
            };
        self.picture.is_none()
            && next.picture.is_none()
            && self.style == next.style
            && self.line_height == next.line_height
            && self.level == next.level
            && are_characters_side_by_side
    }

    fn take(&mut self, next: MeasuredPiece) {
        self.text.push_str(&next.text);
        self.width += next.width;
        if let (Some(characters), Some(next_characters)) =
            (&mut self.characters_in_chapter, next.characters_in_chapter)
        {
            characters.end = next_characters.end;
        }
    }
}

impl UnbrokenWord {
    pub(crate) fn width(&self) -> Pixels {
        self.pieces
            .iter()
            .fold(Pixels::ZERO, |width, piece| width + piece.width)
    }

    fn last_piece(&self) -> Option<&MeasuredPiece> {
        self.pieces.iter().rfind(|piece| piece.run_edge.is_none())
    }

    pub(crate) fn text(&self) -> String {
        self.pieces
            .iter()
            .map(|piece| piece.text.as_str())
            .collect()
    }
}

impl LineBreaker<'_> {
    pub(crate) fn words_of<'a>(
        &self,
        segment: &'a Segment,
        block_style: TextStyle,
        picture_room: PictureRoom,
        white_space: WhiteSpace,
    ) -> Words<'a> {
        let mut floated = Vec::new();
        let mut words = WordsInWork::after(segment.start, block_style.text_direction);
        let runs_before = self.runs_holding(segment.runs_around.before);
        let runs_after = self.runs_holding(segment.runs_around.after);
        let percent_base = picture_room.percent_base;
        let levels = levels_by_inline(&segment.inlines, block_style.text_direction);
        for (inline, levels) in segment.inlines.iter().zip(&levels) {
            words.has_piece_from_this_inline = false;
            if let Some(run) = run_holding(inline) {
                let run = self.measured_run(run, percent_base, &words.open_runs);
                words.go_to_run(run.as_ref(), &runs_before);
            }
            match inline {
                Inline::LineBreak | Inline::RunStart(_) | Inline::RunEnd(_) => {}
                Inline::Floated(block) => {
                    floated.push(FloatedAmongWords {
                        block,
                        start: words.characters,
                        point: words.end(),
                    });
                    words.characters += block.length();
                }
                Inline::Marker(Marker::Text(span)) => {
                    let look = self.look_of(span, block_style, picture_room.block_line_height);
                    let (sign_white_space, counting) = (WhiteSpace::Collapsed, Counting::Uncounted);
                    self.add_text(
                        &mut words,
                        &span.text,
                        levels,
                        look,
                        sign_white_space,
                        counting,
                    );
                }
                Inline::Marker(Marker::Picture(file)) => {
                    let level = words.level_in(levels);
                    words.add_picture(marker_picture_piece(file, block_style, level));
                    words.add_space(level);
                }
                Inline::Text(span) => {
                    let look = self.look_of(span, block_style, picture_room.block_line_height);
                    let counting = Counting::Counted;
                    self.add_text(&mut words, &span.text, levels, look, white_space, counting);
                }
                Inline::AddedText(span) => {
                    let look = self.look_of(span, block_style, picture_room.block_line_height);
                    let counting = Counting::Uncounted;
                    self.add_text(&mut words, &span.text, levels, look, white_space, counting);
                }
                Inline::EmptyBlock(block) => {
                    let level = words.level_in(levels);
                    words.add_picture(self.empty_block_piece(
                        block,
                        block_style,
                        level,
                        picture_room,
                    ));
                    words.characters += block.length();
                }
                Inline::Picture(picture) => match picture.words_in_line() {
                    Some(description) => {
                        let look = LettersLook {
                            style: self.description_style(picture, block_style),
                            line_height: self.line_height_of_picture(&picture.style, picture_room),
                        };
                        let (white_space, counting) = (WhiteSpace::Collapsed, Counting::Counted);
                        self.add_text(&mut words, description, levels, look, white_space, counting);
                    }
                    None => {
                        let room_width = match words.words.is_empty() {
                            true => picture_room.widths.first,
                            false => picture_room.widths.rest,
                        };
                        let level = words.level_in(levels);
                        if let Some(piece) = self.picture_piece(
                            picture,
                            block_style,
                            level,
                            words.characters,
                            room_width,
                            picture_room,
                        ) {
                            words.add_picture(piece);
                        }
                        words.characters += picture.length();
                    }
                },
            }
        }
        words.end_runs(&runs_after);
        Words {
            words: words.words,
            floated,
        }
    }

    pub(crate) fn words_in(
        &self,
        text: &str,
        look: LettersLook,
        start: CharacterCount,
        counting: Counting,
    ) -> Vec<UnbrokenWord> {
        let mut words = WordsInWork::after(start, look.style.text_direction);
        let levels = levels_in(text, look.style.text_direction);
        let white_space = WhiteSpace::Collapsed;
        self.add_text(&mut words, text, &levels, look, white_space, counting);
        words.words
    }

    fn add_text(
        &self,
        words: &mut WordsInWork,
        text: &str,
        levels: &[Level],
        look: LettersLook,
        white_space: WhiteSpace,
        counting: Counting,
    ) {
        let (mut rest, mut rest_levels) = (text, levels);
        while let Some(level) = rest_levels.first().copied() {
            let space_length = rest.len() - rest.trim_start_matches(SPACE).len();
            let text_length = match space_length {
                0 => rest.find(SPACE).unwrap_or(rest.len()),
                _ => space_length,
            };
            let piece_length = rest_levels[..text_length]
                .iter()
                .take_while(|next| **next == level)
                .count();
            let (piece_text, text_after) = rest.split_at(piece_length);
            rest = text_after;
            rest_levels = &rest_levels[piece_text.len()..];
            let start = words.characters;
            let characters_in_chapter = match counting {
                Counting::Counted => {
                    words.characters += CharacterCount(piece_text.chars().count());
                    Some(start..words.characters)
                }
                Counting::Uncounted => None,
            };
            let decorated_run = words.open_runs.last().cloned();
            let piece = || MeasuredPiece {
                decorated_run,
                ..MeasuredPiece::measured(
                    piece_text.to_string(),
                    look,
                    level,
                    characters_in_chapter,
                    self.measurer,
                )
            };
            match (space_length, white_space) {
                (0, _) => words.add_letters(piece(), start),
                (_, WhiteSpace::Kept) => words.add_kept_spaces(piece(), start),
                (_, WhiteSpace::Collapsed) => words.add_space(level),
            }
        }
    }

    pub(crate) fn look_of(
        &self,
        span: &Span,
        block_style: TextStyle,
        block_line_height: LineHeight,
    ) -> LettersLook {
        LettersLook {
            style: self.with_font(span.font, block_style),
            line_height: self
                .line_spacing
                .line_height_of_part(span.line_height, block_line_height),
        }
    }

    fn line_height_of_picture(&self, style: &PictureStyle, room: PictureRoom) -> LineHeight {
        self.line_spacing
            .line_height_of_part(style.line_height, room.block_line_height)
    }

    pub(crate) fn with_font(&self, font: Font, style: TextStyle) -> TextStyle {
        TextStyle {
            size: self.pixels_of(font.size),
            weight: font.weight,
            is_italic: font.is_italic,
            typeface: font.typeface,
            ..style
        }
    }

    pub(crate) fn text_style_of(&self, font: Font) -> TextStyle {
        self.with_font(font, TextStyle::reading(self.text_size))
    }

    pub(crate) fn pixels_of(&self, size: Size) -> Pixels {
        match size {
            Size::Pixels(pixels) => pixels,
            Size::TextSizes(text_sizes) => self.text_size * text_sizes,
        }
    }

    pub(crate) fn line_height_of(&self, size: Pixels, line_height: LineHeight) -> Pixels {
        match line_height {
            LineHeight::Normal => size * self.line_spacing,
            LineHeight::Factor(factor) => size * factor,
            LineHeight::Size(height) => self.pixels_of(height),
        }
    }

    pub(crate) fn strut_of(&self, style: TextStyle, line_height: LineHeight) -> Strut {
        let metrics = self.measurer.font_metrics(style);
        let height = self.line_height_of(style.size, line_height);
        let half_leading = (height - metrics.ascent - metrics.descent) / 2.0;
        Strut {
            above_baseline: metrics.ascent + half_leading,
            below_baseline: metrics.descent + half_leading,
        }
    }

    pub(crate) fn space_of(
        &self,
        picture: &Picture,
        block_style: TextStyle,
        percent_base: Option<Pixels>,
    ) -> Option<Extent> {
        let lengths = Lengths {
            text_size: self.text_size,
            percent_base,
        };
        let sides = picture_size::given_sides(&picture.style, lengths);
        let when_not_given = match picture.shown() {
            Shown::File(file) => {
                return Some(picture_size::extent_of(file.size, &picture.style, lengths));
            }
            Shown::Words(_) => return None,
            Shown::Space if sides.width.is_none() && sides.height.is_none() => return None,
            Shown::Frame | Shown::Space => Extent::EMPTY,
            Shown::Rectangle => self.rectangle_of(picture, block_style),
        };
        Some(Extent {
            width: sides.width.unwrap_or(when_not_given.width),
            height: sides.height.unwrap_or(when_not_given.height),
        })
    }

    pub(crate) fn drawn_in(
        &self,
        space: Extent,
        picture: &Picture,
        block_style: TextStyle,
    ) -> Option<(Drawing, Extent)> {
        match picture.shown() {
            Shown::File(file) => Some((Drawing::File(file.href.clone()), space)),
            Shown::Frame => Some((Drawing::Frame, space)),
            Shown::Rectangle => {
                let rectangle = self.rectangle_of(picture, block_style);
                let rectangle_in_space = Extent {
                    width: rectangle.width.min(space.width),
                    height: rectangle.height.min(space.height),
                };
                Some((Drawing::Frame, rectangle_in_space))
            }
            Shown::Space | Shown::Words(_) => None,
        }
    }

    fn rectangle_of(&self, picture: &Picture, block_style: TextStyle) -> Extent {
        let style = self.with_font(picture.style.font, block_style);
        let metrics = self.measurer.font_metrics(style);
        Extent {
            width: style.size * RECTANGLE_WIDTH,
            height: metrics.cap_height,
        }
    }

    pub(crate) fn description_box(
        &self,
        picture: &Picture,
        description: &str,
        block_style: TextStyle,
        start: CharacterCount,
        room_width: Pixels,
        room: PictureRoom,
    ) -> DescriptionBox {
        let text_direction = picture.style.text_direction;
        let style = TextStyle {
            text_direction,
            ..self.description_style(picture, block_style)
        };
        let lengths = Lengths {
            text_size: self.text_size,
            percent_base: room.percent_base,
        };
        let sides = picture_size::given_sides(&picture.style, lengths);
        let line_height = self.line_height_of_picture(&picture.style, room);
        let look = LettersLook { style, line_height };
        let words = self.words_in(description, look, start, Counting::Counted);
        let space_width = self.measurer.width_of(" ", style);
        let words_width = self.words_width(
            &words,
            Pixels::ZERO,
            space_width,
            WhiteSpace::Collapsed,
            room_width,
            room.content_width,
        );
        let width = sides
            .width
            .unwrap_or(words_width)
            .min(room_width)
            .max(Pixels::ZERO);
        let lines = self.break_into_lines(
            words.clone(),
            LineWidths::all(width),
            space_width,
            WhiteSpace::Collapsed,
        );
        let strut = self.strut_of(style, line_height);
        let words_height = strut.line_height() * lines.len() as f32;
        let given_height = sides.height.unwrap_or(Pixels::ZERO).min(room.height);
        DescriptionBox {
            width,
            height: given_height.max(words_height),
            words,
            lines: DescriptionLines {
                lines,
                strut,
                text_size: style.size,
                space_width,
                text_direction,
            },
        }
    }

    fn description_style(&self, picture: &Picture, block_style: TextStyle) -> TextStyle {
        TextStyle {
            tone: Tone::Grey,
            ..self.with_font(picture.style.font, block_style)
        }
    }

    fn picture_piece(
        &self,
        picture: &Picture,
        block_style: TextStyle,
        level: Level,
        start: CharacterCount,
        room_width: Pixels,
        room: PictureRoom,
    ) -> Option<MeasuredPiece> {
        let percent_base = room
            .content_width
            .percent_base_for_picture(room.percent_base);
        let PictureStyle {
            margin,
            padding,
            decoration,
            ..
        } = picture.style;
        let lengths = Lengths {
            text_size: self.text_size,
            percent_base,
        };
        let surround = Surround::of(margin, padding, decoration, lengths);
        let insets = surround.insets();
        let room_width = room_width - insets.left - insets.right;
        let Shown::Words(description) = picture.shown() else {
            let space = self.space_of(picture, block_style, percent_base)?;
            let space = self.fitted(space, picture, block_style, room_width, room, &surround);
            let drawn = self
                .drawn_in(space, picture, block_style)
                .map(|(drawing, extent)| DrawnPicture {
                    drawing,
                    width: extent.width,
                    height: extent.height,
                    character_in_chapter: Some(start),
                });
            return Some(self.piece_in(space, picture, block_style, level, drawn, surround));
        };
        let described =
            self.description_box(picture, description, block_style, start, room_width, room);
        let height = insets.top + described.height + insets.bottom;
        Some(MeasuredPiece {
            text: String::new(),
            style: block_style,
            line_height: LineHeight::Normal,
            level,
            width: insets.left + described.width + insets.right,
            characters_in_chapter: None,
            picture: Some(Box::new(InlinePicture {
                height,
                surround,
                place: self.placed(&picture.style, height, block_style).place,
                drawn: None,
                description: Some(described.lines),
            })),
            decorated_run: None,
            run_edge: None,
        })
    }

    fn empty_block_piece(
        &self,
        block: &EmptyBlock,
        block_style: TextStyle,
        level: Level,
        room: PictureRoom,
    ) -> MeasuredPiece {
        let style = &block.style;
        let lengths = Lengths {
            text_size: self.text_size,
            percent_base: room
                .content_width
                .percent_base_for_picture(room.percent_base),
        };
        let surround = Surround::of(style.margin, style.padding, style.decoration, lengths);
        let insets = surround.insets();
        let spaces = block.spaces.as_ref().map(|spaces| {
            let look = self.look_of(spaces, block_style, room.block_line_height);
            let width = self.measurer.width_of(&spaces.text, look.style);
            let line_height = self.line_height_of_picture(style, room);
            (width, self.strut_of(look.style, line_height))
        });
        let own = spaces.map_or(Extent::EMPTY, |(width, strut)| Extent {
            width,
            height: strut.line_height(),
        });
        let extent = picture_size::empty_extent(style, own, lengths);
        let height = insets.top + extent.height.min(room.height) + insets.bottom;
        let below_baseline = spaces.map_or(Pixels::ZERO, |(_, strut)| {
            height - insets.top - strut.above_baseline
        });
        let is_raised_from_baseline = matches!(
            style.vertical_align,
            VerticalAlign::Baseline
                | VerticalAlign::Sub
                | VerticalAlign::Super
                | VerticalAlign::Raised(_)
        );
        let place = match self.placed(style, height, block_style).place {
            VerticalPlace::Raised(rise) if is_raised_from_baseline => {
                VerticalPlace::Raised(rise - below_baseline)
            }
            place => place,
        };
        MeasuredPiece {
            text: String::new(),
            style: block_style,
            line_height: LineHeight::Normal,
            level,
            width: insets.left + extent.width + insets.right,
            characters_in_chapter: None,
            picture: Some(Box::new(InlinePicture {
                height,
                surround,
                place,
                drawn: None,
                description: None,
            })),
            decorated_run: None,
            run_edge: None,
        }
    }

    fn fitted(
        &self,
        extent: Extent,
        picture: &Picture,
        block_style: TextStyle,
        room_width: Pixels,
        room: PictureRoom,
        surround: &Surround,
    ) -> Extent {
        let insets = surround.insets();
        let height_around = insets.top + insets.bottom;
        let narrowed = extent.shrunk_to(room_width, NO_LIMIT);
        let room_height = room_for_picture(
            room.height,
            room.strut,
            self.placed(&picture.style, narrowed.height + height_around, block_style),
        );
        narrowed.shrunk_to(room_width, room_height - height_around)
    }

    fn piece_in(
        &self,
        space: Extent,
        picture: &Picture,
        block_style: TextStyle,
        level: Level,
        drawn: Option<DrawnPicture>,
        surround: Surround,
    ) -> MeasuredPiece {
        let insets = surround.insets();
        let height = insets.top + space.height + insets.bottom;
        let character_in_chapter = drawn.as_ref().and_then(|drawn| drawn.character_in_chapter);
        let (text, characters_in_chapter) = match character_in_chapter {
            Some(character) => (
                OBJECT_REPLACEMENT_CHARACTER.to_string(),
                Some(character..character + PICTURE_LENGTH),
            ),
            None => (String::new(), None),
        };
        MeasuredPiece {
            text,
            style: block_style,
            line_height: LineHeight::Normal,
            level,
            width: insets.left + space.width + insets.right,
            characters_in_chapter,
            picture: Some(Box::new(InlinePicture {
                height,
                surround,
                place: self.placed(&picture.style, height, block_style).place,
                drawn,
                description: None,
            })),
            decorated_run: None,
            run_edge: None,
        }
    }

    fn placed(
        &self,
        picture_style: &PictureStyle,
        height: Pixels,
        block_style: TextStyle,
    ) -> PlacedPicture {
        let style = self.with_font(picture_style.font, block_style);
        let size = style.size;
        let metrics = self.measurer.font_metrics(style);
        let place = match picture_style.vertical_align {
            VerticalAlign::Baseline => VerticalPlace::Raised(Pixels::ZERO),
            VerticalAlign::Sub => VerticalPlace::Raised(-(size * SUBSCRIPT_DROP)),
            VerticalAlign::Super => VerticalPlace::Raised(size * SUPERSCRIPT_RISE),
            VerticalAlign::TextTop => VerticalPlace::Raised(metrics.ascent - height),
            VerticalAlign::TextBottom => VerticalPlace::Raised(-metrics.descent),
            VerticalAlign::Middle => VerticalPlace::Raised((metrics.x_height - height) / 2.0),
            VerticalAlign::Top => VerticalPlace::LineTop,
            VerticalAlign::Bottom => VerticalPlace::LineBottom,
            VerticalAlign::Raised(length) => VerticalPlace::Raised(match length {
                Length::Pixels(pixels) => pixels,
                Length::TextSizes(text_sizes) => self.text_size * text_sizes,
                Length::Percent(share) => {
                    self.line_height_of(size, picture_style.line_height) * share
                }
                Length::Auto => Pixels::ZERO,
            }),
        };
        PlacedPicture { height, place }
    }

    pub(crate) fn words_width(
        &self,
        words: &[UnbrokenWord],
        first_line_indent: Pixels,
        space_width: Pixels,
        white_space: WhiteSpace,
        room: Pixels,
        content_width: ContentWidth,
    ) -> Pixels {
        match content_width {
            ContentWidth::Natural => {
                let mut line_width = Pixels::ZERO;
                let mut width_before_next = Pixels::ZERO;
                for (index, word) in words.iter().enumerate() {
                    let space_before = match index > 0 && word.space_before.is_some() {
                        true => space_width,
                        false => Pixels::ZERO,
                    };
                    let width_before_word = width_before_next + space_before;
                    line_width = width_before_word + self.fitting_width_of(word, white_space);
                    width_before_next = width_before_word + word.width();
                }
                first_line_indent + line_width
            }
            ContentWidth::Narrowest => {
                let mut indent = first_line_indent;
                words
                    .iter()
                    .flat_map(|word| self.parts_of(word, white_space))
                    .map(|part| {
                        let indent = std::mem::take(&mut indent);
                        indent + self.widest_line_of(&part, room - indent, white_space)
                    })
                    .fold(Pixels::ZERO, Pixels::max)
            }
        }
    }

    fn widest_line_of(&self, part: &UnbrokenWord, room: Pixels, white_space: WhiteSpace) -> Pixels {
        let whole_width = self.fitting_width_of(part, white_space);
        if whole_width <= room {
            return whole_width;
        }
        let words = vec![part.clone()];
        self.break_into_lines(words, LineWidths::all(room), Pixels::ZERO, white_space)
            .iter()
            .flat_map(|line| &line.words)
            .map(|word| self.fitting_width_of(word, white_space))
            .fold(Pixels::ZERO, Pixels::max)
    }

    pub(crate) fn break_into_lines(
        &self,
        words: Vec<UnbrokenWord>,
        widths: LineWidths,
        space_width: Pixels,
        white_space: WhiteSpace,
    ) -> Vec<BrokenLine> {
        let mut lines = Vec::new();
        let mut waiting_words = WaitingWords::from(words);
        let mut width = widths.first;
        while !waiting_words.is_empty() {
            let end = self.line_end(&waiting_words, width, space_width, white_space);
            let LineWords {
                words,
                is_last_in_block,
            } = end.line_in(&waiting_words);
            lines.push(BrokenLine {
                words: words.into_iter().cloned().collect(),
                is_last_in_block,
            });
            waiting_words.pass_line(end);
            width = widths.rest;
        }
        lines
    }

    pub(crate) fn line_end(
        &self,
        words: &WaitingWords,
        width: Pixels,
        space_width: Pixels,
        white_space: WhiteSpace,
    ) -> LineEnd {
        let mut line_width = Pixels::ZERO;
        for (index, word) in words.iter().enumerate() {
            let is_first = index == 0;
            let width_before_word = match word.space_before {
                Some(_) if !is_first => line_width + space_width,
                _ => line_width,
            };
            let room = width - width_before_word + WIDTH_LOST_TO_ROUNDING;
            if self.fitting_width_of(word, white_space) <= room {
                line_width = width_before_word + word.width();
                continue;
            }
            let split = match white_space {
                WhiteSpace::Collapsed => self.split_to_fit(word, room),
                WhiteSpace::Kept if is_first => self.split_at_room(word, room),
                WhiteSpace::Kept => None,
            };
            return LineEnd {
                whole_words: match split.is_none() && is_first {
                    true => 1,
                    false => index,
                },
                split,
            };
        }
        LineEnd::after(words.len())
    }

    pub(crate) fn does_first_word_fit(
        &self,
        words: &WaitingWords,
        width: Pixels,
        white_space: WhiteSpace,
    ) -> bool {
        words
            .first()
            .and_then(|word| self.parts_of(word, white_space).into_iter().next())
            .is_none_or(|part| {
                self.fitting_width_of(&part, white_space) <= width + WIDTH_LOST_TO_ROUNDING
            })
    }

    fn split_to_fit(
        &self,
        word: &UnbrokenWord,
        room: Pixels,
    ) -> Option<(UnbrokenWord, UnbrokenWord)> {
        let text = word.text();
        self.hyphenator
            .break_opportunities(&text)
            .into_iter()
            .rev()
            .find_map(|opportunity| {
                let head = self.head_of(word, opportunity);
                (head.width() <= room).then(|| (head, self.tail_of(word, opportunity)))
            })
    }

    fn parts_of<'a>(
        &self,
        word: &'a UnbrokenWord,
        white_space: WhiteSpace,
    ) -> Vec<Cow<'a, UnbrokenWord>> {
        let mut parts = Vec::new();
        let mut rest = Cow::Borrowed(word);
        while white_space == WhiteSpace::Collapsed
            && let Some(offset_in_word) = first_compound_part_end(&rest.text())
        {
            let part_end = BreakOpportunity {
                offset_in_word,
                hyphen: HyphenAtBreak::AlreadyThere,
            };
            parts.push(Cow::Owned(self.head_of(&rest, part_end)));
            rest = Cow::Owned(self.tail_of(&rest, part_end));
        }
        parts.push(rest);
        parts
    }

    fn fitting_width_of(&self, word: &UnbrokenWord, white_space: WhiteSpace) -> Pixels {
        match white_space {
            WhiteSpace::Collapsed => word.width(),
            WhiteSpace::Kept => self.width_without_trailing_spaces(word),
        }
    }

    fn width_without_trailing_spaces(&self, word: &UnbrokenWord) -> Pixels {
        let Some(last) = word.last_piece() else {
            return word.width();
        };
        let trimmed = last.text.trim_end_matches(SPACE);
        if trimmed.len() == last.text.len() {
            return word.width();
        }
        word.width() - last.width + self.measurer.width_of(trimmed, last.style)
    }

    fn split_at_room(
        &self,
        word: &UnbrokenWord,
        room: Pixels,
    ) -> Option<(UnbrokenWord, UnbrokenWord)> {
        let text = word.text();
        let mut fitting = None;
        for (offset, _) in text.char_indices().skip(1) {
            let opportunity = BreakOpportunity {
                offset_in_word: offset,
                hyphen: HyphenAtBreak::Absent,
            };
            let head = self.head_of(word, opportunity);
            if head.width() > room {
                break;
            }
            fitting = Some(opportunity);
        }
        let opportunity = fitting.or_else(|| {
            text.char_indices()
                .nth(1)
                .map(|(offset, _)| BreakOpportunity {
                    offset_in_word: offset,
                    hyphen: HyphenAtBreak::Absent,
                })
        })?;
        Some((
            self.head_of(word, opportunity),
            self.tail_of(word, opportunity),
        ))
    }

    fn head_of(&self, word: &UnbrokenWord, opportunity: BreakOpportunity) -> UnbrokenWord {
        let mut pieces: Vec<MeasuredPiece> = Vec::new();
        let mut piece_offset = 0;
        for piece in &word.pieces {
            if piece_offset >= opportunity.offset_in_word {
                if piece.run_edge != Some(RunEdge::End) {
                    break;
                }
                pieces.push(piece.clone());
                continue;
            }
            let length_in_head = opportunity.offset_in_word - piece_offset;
            let is_last_in_head = length_in_head <= piece.text.len();
            let is_whole = length_in_head >= piece.text.len();
            let needs_hyphen = is_last_in_head && opportunity.hyphen == HyphenAtBreak::Added;
            if !piece.holds_letters() || (is_whole && !needs_hyphen) {
                pieces.push(piece.clone());
            } else {
                let mut text = piece.text[..length_in_head.min(piece.text.len())].to_string();
                let character_count = text.chars().count();
                let characters = piece.characters_in_chapter.as_ref().map(|characters| {
                    characters.start..CharacterCount(characters.start.0 + character_count)
                });
                if needs_hyphen {
                    text.push(HYPHEN);
                }
                pieces.push(piece.part_with(text, characters, self.measurer));
            }
            piece_offset += piece.text.len();
        }
        UnbrokenWord {
            pieces,
            start: word.start,
            space_before: word.space_before,
        }
    }

    fn tail_of(&self, word: &UnbrokenWord, opportunity: BreakOpportunity) -> UnbrokenWord {
        let mut pieces: Vec<MeasuredPiece> = Vec::new();
        let mut piece_offset = 0;
        for piece in &word.pieces {
            let piece_end = piece_offset + piece.text.len();
            let ends_run_in_head = pieces.is_empty() && piece.run_edge == Some(RunEdge::End);
            if piece_offset >= opportunity.offset_in_word {
                pieces.extend((!ends_run_in_head).then(|| piece.clone()));
            } else if piece_end > opportunity.offset_in_word {
                let offset_in_piece = opportunity.offset_in_word - piece_offset;
                let characters_in_head = piece.text[..offset_in_piece].chars().count();
                let characters = piece.characters_in_chapter.as_ref().map(|characters| {
                    CharacterCount(characters.start.0 + characters_in_head)..characters.end
                });
                let text = piece.text[offset_in_piece..].to_string();
                pieces.push(piece.part_with(text, characters, self.measurer));
            }
            piece_offset = piece_end;
        }
        let start = pieces
            .iter()
            .find_map(|piece| piece.characters_in_chapter.as_ref())
            .map_or(word.start, |characters| characters.start);
        UnbrokenWord {
            pieces,
            start,
            space_before: None,
        }
    }
}

struct WordsInWork {
    words: Vec<UnbrokenWord>,
    characters: CharacterCount,
    paragraph_level: Level,
    piece_before: PieceBefore,
    space_before: Option<Level>,
    has_piece_from_this_inline: bool,
    open_runs: Vec<Arc<MeasuredRun>>,
    waiting_run_starts: Vec<Arc<MeasuredRun>>,
}

impl WordsInWork {
    fn after(characters: CharacterCount, text_direction: TextDirection) -> WordsInWork {
        WordsInWork {
            words: Vec::new(),
            characters,
            paragraph_level: level_of(text_direction),
            piece_before: PieceBefore::Nothing,
            space_before: None,
            has_piece_from_this_inline: false,
            open_runs: Vec::new(),
            waiting_run_starts: Vec::new(),
        }
    }

    fn go_to_run(&mut self, run: Option<&Arc<MeasuredRun>>, runs_before: &[DecoratedRunIndex]) {
        let chain = MeasuredRun::chain(run);
        let kept = self
            .open_runs
            .iter()
            .zip(&chain)
            .take_while(|(open, run)| open.is_same(run))
            .count();
        for run in self.open_runs.split_off(kept).into_iter().rev() {
            self.end_run(run);
        }
        let opened = &chain[kept..];
        self.open_runs.extend_from_slice(opened);
        let starts = opened.iter().filter(|run| !run.is_among(runs_before));
        self.waiting_run_starts.extend(starts.cloned());
    }

    fn end_runs(&mut self, runs_after: &[DecoratedRunIndex]) {
        for run in std::mem::take(&mut self.open_runs).into_iter().rev() {
            if !run.is_among(runs_after) {
                self.end_run(run);
            }
        }
    }

    fn end_run(&mut self, run: Arc<MeasuredRun>) {
        self.waiting_run_starts
            .retain(|waiting| !waiting.is_same(&run));
        if let Some(word) = self.words.last_mut()
            && word.pieces.iter().any(|piece| piece.is_in(&run))
        {
            let level = self.paragraph_level;
            word.pieces
                .push(MeasuredPiece::at_edge(run, RunEdge::End, level));
        }
    }

    fn end(&self) -> PointAmongWords {
        match (self.words.split_last(), self.piece_before) {
            (None, _) => PointAmongWords::TEXT_START,
            (Some(_), PieceBefore::Nothing) => PointAmongWords {
                whole_words_before: self.words.len(),
                word_pieces_before: 0,
            },
            (Some((last, words_before)), _) => PointAmongWords {
                whole_words_before: words_before.len(),
                word_pieces_before: last.pieces.len(),
            },
        }
    }

    fn level_in(&self, levels: &[Level]) -> Level {
        levels.first().copied().unwrap_or(self.paragraph_level)
    }

    fn add_space(&mut self, level: Level) {
        self.piece_before = PieceBefore::Nothing;
        self.space_before = Some(level);
    }

    fn add_kept_spaces(&mut self, piece: MeasuredPiece, start: CharacterCount) {
        if piece.level != self.paragraph_level {
            self.has_piece_from_this_inline = false;
        }
        match self.piece_before {
            PieceBefore::Nothing => {
                self.add(piece, start, false);
                self.piece_before = PieceBefore::KeptSpacesAlone;
            }
            PieceBefore::KeptSpacesAlone => {
                self.add(piece, start, true);
            }
            PieceBefore::Letters | PieceBefore::Picture | PieceBefore::KeptSpacesAfterText => {
                self.add(piece, start, true);
                self.piece_before = PieceBefore::KeptSpacesAfterText;
            }
        }
    }

    fn add_letters(&mut self, piece: MeasuredPiece, start: CharacterCount) {
        let joins_last_word = match self.piece_before {
            PieceBefore::Nothing | PieceBefore::KeptSpacesAfterText => false,
            PieceBefore::Letters | PieceBefore::KeptSpacesAlone => true,
            PieceBefore::Picture => piece
                .text
                .chars()
                .next()
                .is_some_and(forbids_break_beside_picture),
        };
        self.add(piece, start, joins_last_word);
        self.piece_before = PieceBefore::Letters;
    }

    fn add_picture(&mut self, piece: MeasuredPiece) {
        let piece = MeasuredPiece {
            decorated_run: self.open_runs.last().cloned(),
            ..piece
        };
        let joins_last_word = self.piece_before == PieceBefore::KeptSpacesAlone
            || self.piece_before == PieceBefore::Letters
                && self
                    .words
                    .last()
                    .and_then(UnbrokenWord::last_piece)
                    .and_then(|last| last.text.chars().next_back())
                    .is_some_and(forbids_break_beside_picture);
        self.add(piece, self.characters, joins_last_word);
        self.piece_before = PieceBefore::Picture;
    }

    fn add(&mut self, piece: MeasuredPiece, start: CharacterCount, joins_last_word: bool) {
        let level = self.paragraph_level;
        let run_starts = std::mem::take(&mut self.waiting_run_starts)
            .into_iter()
            .map(|run| MeasuredPiece::at_edge(run, RunEdge::Start, level));
        match self.words.last_mut() {
            Some(word) if joins_last_word => match word.pieces.last_mut() {
                Some(last) if self.has_piece_from_this_inline && last.can_take(&piece) => {
                    last.take(piece);
                }
                _ => {
                    word.pieces.extend(run_starts);
                    word.pieces.push(piece);
                }
            },
            _ => self.words.push(UnbrokenWord {
                pieces: run_starts.chain([piece]).collect(),
                start,
                space_before: self.space_before,
            }),
        }
        self.space_before = None;
        self.has_piece_from_this_inline = true;
    }
}

pub(crate) fn segments_of(
    inlines: &[Inline],
    start: CharacterCount,
    text_direction: TextDirection,
    text_direction_source: TextDirectionSource,
) -> Vec<Segment> {
    let mut segments = SegmentsInWork {
        closed: Vec::new(),
        open: Segment {
            inlines: Vec::new(),
            start,
            ends_in_line_break: false,
            text_direction,
            runs_around: RunsAround::default(),
        },
        open_runs: Vec::new(),
        characters: start,
    };
    for inline in inlines {
        match inline {
            Inline::LineBreak => segments.end_in_line_break(),
            Inline::Text(span) if span.text.contains(LINE_BREAK) => {
                for (index, line) in span.text.split(LINE_BREAK).enumerate() {
                    if index > 0 {
                        segments.characters += CharacterCount(1);
                        segments.end_in_line_break();
                    }
                    if !line.is_empty() {
                        segments.add(Inline::Text(Span {
                            text: line.to_string(),
                            ..span.clone()
                        }));
                    }
                }
            }
            inline => segments.add(inline.clone()),
        }
    }
    let mut segments = segments.closed_with_last();
    set_runs_around(&mut segments);
    if text_direction_source == TextDirectionSource::FirstLetter {
        let mut last_text_direction = text_direction;
        for segment in &mut segments {
            last_text_direction =
                first_letter_direction(&segment.inlines).unwrap_or(last_text_direction);
            segment.text_direction = last_text_direction;
        }
    }
    segments
}

fn set_runs_around(segments: &mut [Segment]) {
    let mut before = None;
    for segment in segments.iter_mut() {
        segment.runs_around.before = before;
        before = segment
            .inlines
            .iter()
            .rev()
            .find_map(run_holding)
            .unwrap_or(before);
    }
    let mut after = None;
    for segment in segments.iter_mut().rev() {
        segment.runs_around.after = after;
        after = segment
            .inlines
            .iter()
            .find_map(run_holding)
            .unwrap_or(after);
    }
}

struct SegmentsInWork {
    closed: Vec<Segment>,
    open: Segment,
    open_runs: Vec<DirectedRun>,
    characters: CharacterCount,
}

impl SegmentsInWork {
    fn add(&mut self, inline: Inline) {
        match &inline {
            Inline::RunStart(run) => self.open_runs.push(*run),
            Inline::RunEnd(_) => {
                self.open_runs.pop();
            }
            _ => self.characters += inline.length(),
        }
        self.open.inlines.push(inline);
    }

    fn end_in_line_break(&mut self) {
        let next = Segment {
            inlines: self
                .open_runs
                .iter()
                .copied()
                .map(Inline::RunStart)
                .collect(),
            start: self.characters,
            ends_in_line_break: false,
            text_direction: self.open.text_direction,
            runs_around: RunsAround::default(),
        };
        let mut ended = std::mem::replace(&mut self.open, next);
        let run_ends = self.open_runs.iter().rev().copied().map(Inline::RunEnd);
        ended.inlines.extend(run_ends);
        ended.ends_in_line_break = true;
        self.closed.push(ended);
    }

    fn closed_with_last(mut self) -> Vec<Segment> {
        let is_run_edge =
            |inline: &Inline| matches!(inline, Inline::RunStart(_) | Inline::RunEnd(_));
        if !self.open.inlines.iter().all(is_run_edge) {
            self.closed.push(self.open);
        }
        self.closed
    }
}

fn marker_picture_piece(file: &PictureFile, block_style: TextStyle, level: Level) -> MeasuredPiece {
    let extent = marker_extent(file);
    MeasuredPiece {
        text: String::new(),
        style: block_style,
        line_height: LineHeight::Normal,
        level,
        width: extent.width,
        characters_in_chapter: None,
        decorated_run: None,
        run_edge: None,
        picture: Some(Box::new(InlinePicture {
            height: extent.height,
            surround: Surround::NONE,
            place: VerticalPlace::Raised(Pixels::ZERO),
            drawn: Some(DrawnPicture {
                drawing: Drawing::File(file.href.clone()),
                width: extent.width,
                height: extent.height,
                character_in_chapter: None,
            }),
            description: None,
        })),
    }
}

fn forbids_break_beside_picture(character: char) -> bool {
    character != NON_BREAKING_SPACE
        && matches!(
            break_property(u32::from(character)),
            BreakClass::NonBreakingGlue | BreakClass::WordJoiner | BreakClass::ZeroWidthJoiner
        )
}

#[cfg(test)]
mod tests;
