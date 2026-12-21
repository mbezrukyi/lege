use std::borrow::Cow;
use std::collections::VecDeque;
use std::ops::Range;

use content::{
    CharacterCount, Inline, Length, LineHeight, Marker, OBJECT_REPLACEMENT_CHARACTER,
    PICTURE_LENGTH, Picture, PictureDisplay, Shown, Size, Span, VerticalAlign, WhiteSpace,
};
use unicode_linebreak::{BreakClass, break_property};

use crate::content_width::ContentWidth;
use crate::direction::{Direction, block_direction};
use crate::hyphenation::{BreakOpportunity, HyphenAtBreak, Hyphenator, first_compound_part_end};
use crate::line_box::{PlacedPicture, Strut, VerticalPlace, room_for_picture};
use crate::pages::{Drawing, marker_extent};
use crate::picture_size::{self, Extent, Lengths};
use crate::{Measurer, Pixels, TextSizes, TextStyle, Tone, Typeface};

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
enum Counting {
    Counted,
    Uncounted,
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct MeasuredPiece {
    pub(crate) text: String,
    pub(crate) style: TextStyle,
    pub(crate) width: Pixels,
    pub(crate) characters_in_chapter: Option<Range<CharacterCount>>,
    pub(crate) picture: Option<InlinePicture>,
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct InlinePicture {
    pub(crate) height: Pixels,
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
    pub(crate) space_width: Pixels,
    pub(crate) direction: Direction,
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct DescriptionBox {
    pub(crate) width: Pixels,
    pub(crate) height: Pixels,
    pub(crate) lines: DescriptionLines,
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct UnbrokenWord {
    pub(crate) pieces: Vec<MeasuredPiece>,
    pub(crate) start: CharacterCount,
    pub(crate) is_after_space: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct PictureRoom {
    pub(crate) widths: LineWidths,
    pub(crate) page_height: Pixels,
    pub(crate) strut: Strut,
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
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct BrokenLine {
    pub(crate) words: Vec<UnbrokenWord>,
    pub(crate) is_last_in_block: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct LineWidths {
    pub(crate) first: Pixels,
    pub(crate) rest: Pixels,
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
    pub(crate) line_spacing: f32,
}

impl MeasuredPiece {
    fn measured(
        text: String,
        style: TextStyle,
        characters_in_chapter: Option<Range<CharacterCount>>,
        measurer: &dyn Measurer,
    ) -> MeasuredPiece {
        MeasuredPiece {
            width: measurer.width_of(&text, style),
            text,
            style,
            characters_in_chapter,
            picture: None,
        }
    }
}

impl MeasuredPiece {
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

    pub(crate) fn text(&self) -> String {
        self.pieces
            .iter()
            .map(|piece| piece.text.as_str())
            .collect()
    }
}

impl LineBreaker<'_> {
    pub(crate) fn words_of(
        &self,
        inlines: &[Inline],
        block_style: TextStyle,
        characters_before: CharacterCount,
        picture_room: PictureRoom,
        white_space: WhiteSpace,
    ) -> Vec<UnbrokenWord> {
        let mut words = WordsInWork::default();
        let mut characters = characters_before.0;
        for inline in inlines {
            words.has_piece_of_this_inline = false;
            match inline {
                Inline::LineBreak => {}
                Inline::Marker(marker) => {
                    self.add_marker(&mut words, marker, block_style, CharacterCount(characters));
                }
                Inline::Text(span) => {
                    let style = self.style_of(span, block_style);
                    self.add_text(
                        &mut words,
                        &span.text,
                        style,
                        &mut characters,
                        white_space,
                        Counting::Counted,
                    );
                }
                Inline::AddedText(span) => {
                    let style = self.style_of(span, block_style);
                    self.add_text(
                        &mut words,
                        &span.text,
                        style,
                        &mut characters,
                        white_space,
                        Counting::Uncounted,
                    );
                }
                Inline::Picture(picture) => match (picture.shown(), picture.style.display) {
                    (Shown::Words(description), PictureDisplay::Inline) => {
                        let style = self.description_style(picture, block_style);
                        self.add_text(
                            &mut words,
                            description,
                            style,
                            &mut characters,
                            WhiteSpace::Collapsed,
                            Counting::Counted,
                        );
                    }
                    _ => {
                        let start = CharacterCount(characters);
                        let room_width = match words.words.is_empty() {
                            true => picture_room.widths.first,
                            false => picture_room.widths.rest,
                        };
                        if let Some(piece) = self.picture_piece(
                            picture,
                            block_style,
                            start,
                            room_width,
                            picture_room,
                        ) {
                            words.add_picture(piece, start);
                        }
                        characters += picture.length().0;
                    }
                },
            }
        }
        words.words
    }

    fn add_text(
        &self,
        words: &mut WordsInWork,
        text: &str,
        style: TextStyle,
        characters: &mut usize,
        white_space: WhiteSpace,
        counting: Counting,
    ) {
        let mut rest = text;
        while !rest.is_empty() {
            let space_length = rest.len() - rest.trim_start_matches(SPACE).len();
            let text_length = match space_length {
                0 => rest.find(SPACE).unwrap_or(rest.len()),
                _ => space_length,
            };
            let piece_text = &rest[..text_length];
            rest = &rest[text_length..];
            let start = CharacterCount(*characters);
            let characters_after = match counting {
                Counting::Counted => *characters + piece_text.chars().count(),
                Counting::Uncounted => *characters,
            };
            *characters = characters_after;
            let characters_in_chapter = match counting {
                Counting::Counted => Some(start..CharacterCount(characters_after)),
                Counting::Uncounted => None,
            };
            let piece = || {
                MeasuredPiece::measured(
                    piece_text.to_string(),
                    style,
                    characters_in_chapter.clone(),
                    self.measurer,
                )
            };
            match (space_length, white_space) {
                (0, _) => words.add_letters(piece(), start),
                (_, WhiteSpace::Kept) => words.add_kept_spaces(piece(), start),
                (_, WhiteSpace::Collapsed) => words.add_space(),
            }
        }
    }

    fn add_marker(
        &self,
        words: &mut WordsInWork,
        marker: &Marker,
        block_style: TextStyle,
        start: CharacterCount,
    ) {
        match marker {
            Marker::Text(span) => {
                let style = self.style_of(span, block_style);
                let sign = span.text.trim_end().to_string();
                words.add_letters(
                    MeasuredPiece::measured(sign, style, None, self.measurer),
                    start,
                );
            }
            Marker::Picture(file) => {
                let extent = marker_extent(file);
                let drawn = DrawnPicture {
                    drawing: Drawing::File(file.href.clone()),
                    width: extent.width,
                    height: extent.height,
                    character_in_chapter: None,
                };
                words.add_picture(
                    MeasuredPiece {
                        text: String::new(),
                        style: block_style,
                        width: extent.width,
                        characters_in_chapter: None,
                        picture: Some(InlinePicture {
                            height: extent.height,
                            place: VerticalPlace::Raised(Pixels::ZERO),
                            drawn: Some(drawn),
                            description: None,
                        }),
                    },
                    start,
                );
            }
        }
        words.add_space();
    }

    pub(crate) fn style_of(&self, span: &Span, block_style: TextStyle) -> TextStyle {
        TextStyle {
            is_italic: span.is_italic,
            is_bold: span.is_bold,
            size: self.pixels_of(span.size),
            typeface: if span.is_monospace {
                Typeface::Code
            } else {
                Typeface::Reading
            },
            ..block_style
        }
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
        let size = self.pixels_of(picture.style.font_size);
        let metrics = self.measurer.font_metrics(TextStyle {
            size,
            ..block_style
        });
        Extent {
            width: size * RECTANGLE_WIDTH,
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
        let style = self.description_style(picture, block_style);
        let lengths = Lengths {
            text_size: self.text_size,
            percent_base: room.percent_base,
        };
        let sides = picture_size::given_sides(&picture.style, lengths);
        let mut words = WordsInWork::default();
        let mut characters = start.0;
        self.add_text(
            &mut words,
            description,
            style,
            &mut characters,
            WhiteSpace::Collapsed,
            Counting::Counted,
        );
        let words = words.words;
        let space_width = self.measurer.width_of(" ", style);
        let words_width = self.width_of_words(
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
            words,
            LineWidths::all(width),
            space_width,
            WhiteSpace::Collapsed,
        );
        let strut = self.strut_of(style, picture.style.line_height);
        let words_height = strut.line_height() * lines.len() as f32;
        let given_height = sides.height.unwrap_or(Pixels::ZERO).min(room.page_height);
        DescriptionBox {
            width,
            height: given_height.max(words_height),
            lines: DescriptionLines {
                lines,
                strut,
                space_width,
                direction: block_direction([description]),
            },
        }
    }

    fn description_style(&self, picture: &Picture, block_style: TextStyle) -> TextStyle {
        TextStyle {
            size: self.pixels_of(picture.style.font_size),
            tone: Tone::Grey,
            ..block_style
        }
    }

    fn picture_piece(
        &self,
        picture: &Picture,
        block_style: TextStyle,
        start: CharacterCount,
        room_width: Pixels,
        room: PictureRoom,
    ) -> Option<MeasuredPiece> {
        let Shown::Words(description) = picture.shown() else {
            let percent_base = room
                .content_width
                .percent_base_for_picture(room.percent_base);
            let space = self.space_of(picture, block_style, percent_base)?;
            let space = self.fitted(space, picture, block_style, room_width, room);
            let drawn = self
                .drawn_in(space, picture, block_style)
                .map(|(drawing, extent)| DrawnPicture {
                    drawing,
                    width: extent.width,
                    height: extent.height,
                    character_in_chapter: Some(start),
                });
            return Some(self.piece_in(space, picture, block_style, drawn));
        };
        let described =
            self.description_box(picture, description, block_style, start, room_width, room);
        Some(MeasuredPiece {
            text: String::new(),
            style: block_style,
            width: described.width,
            characters_in_chapter: None,
            picture: Some(InlinePicture {
                height: described.height,
                place: self.placed(picture, described.height, block_style).place,
                drawn: None,
                description: Some(described.lines),
            }),
        })
    }

    fn fitted(
        &self,
        extent: Extent,
        picture: &Picture,
        block_style: TextStyle,
        room_width: Pixels,
        room: PictureRoom,
    ) -> Extent {
        let narrowed = extent.shrunk_to(room_width, NO_LIMIT);
        let room_height = room_for_picture(
            room.page_height,
            room.strut,
            self.placed(picture, narrowed.height, block_style),
        );
        narrowed.shrunk_to(room_width, room_height)
    }

    fn piece_in(
        &self,
        space: Extent,
        picture: &Picture,
        block_style: TextStyle,
        drawn: Option<DrawnPicture>,
    ) -> MeasuredPiece {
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
            width: space.width,
            characters_in_chapter,
            picture: Some(InlinePicture {
                height: space.height,
                place: self.placed(picture, space.height, block_style).place,
                drawn,
                description: None,
            }),
        }
    }

    fn placed(&self, picture: &Picture, height: Pixels, block_style: TextStyle) -> PlacedPicture {
        let size = self.pixels_of(picture.style.font_size);
        let metrics = self.measurer.font_metrics(TextStyle {
            size,
            ..block_style
        });
        let place = match picture.style.vertical_align {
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
                    self.line_height_of(size, picture.style.line_height) * share
                }
                Length::Auto => Pixels::ZERO,
            }),
        };
        PlacedPicture { height, place }
    }

    pub(crate) fn width_of_words(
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
                    let space_before = match index > 0 && word.is_after_space {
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
        let mut lines: Vec<BrokenLine> = Vec::new();
        let mut open_words: Vec<UnbrokenWord> = Vec::new();
        let mut open_width = Pixels::ZERO;
        let mut waiting_words = VecDeque::from(words);
        while let Some(word) = waiting_words.pop_front() {
            let line_width = if lines.is_empty() {
                widths.first
            } else {
                widths.rest
            };
            let width_before_word = match open_words.is_empty() {
                true => Pixels::ZERO,
                false if word.is_after_space => open_width + space_width,
                false => open_width,
            };
            let room = line_width - width_before_word + WIDTH_LOST_TO_ROUNDING;
            if self.fitting_width_of(&word, white_space) <= room {
                open_width = width_before_word + word.width();
                open_words.push(word);
                continue;
            }
            let split = match white_space {
                WhiteSpace::Collapsed => self.split_to_fit(&word, room),
                WhiteSpace::Kept if open_words.is_empty() => self.split_at_room(&word, room),
                WhiteSpace::Kept => None,
            };
            match split {
                Some((head, tail)) => {
                    open_words.push(head);
                    waiting_words.push_front(tail);
                }
                None if open_words.is_empty() => open_words.push(word),
                None => waiting_words.push_front(word),
            }
            lines.push(BrokenLine {
                words: std::mem::take(&mut open_words),
                is_last_in_block: false,
            });
            open_width = Pixels::ZERO;
        }
        if !open_words.is_empty() {
            lines.push(BrokenLine {
                words: open_words,
                is_last_in_block: false,
            });
        }
        if let Some(last) = lines.last_mut() {
            last.is_last_in_block = true;
        }
        lines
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
        let Some(last) = word.pieces.last() else {
            return Pixels::ZERO;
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
                break;
            }
            let length_in_head = opportunity.offset_in_word - piece_offset;
            let is_last_in_head = length_in_head <= piece.text.len();
            let is_whole = length_in_head >= piece.text.len();
            let needs_hyphen = is_last_in_head && opportunity.hyphen == HyphenAtBreak::Added;
            if piece.picture.is_some() || (is_whole && !needs_hyphen) {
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
                pieces.push(MeasuredPiece::measured(
                    text,
                    piece.style,
                    characters,
                    self.measurer,
                ));
            }
            piece_offset += piece.text.len();
        }
        UnbrokenWord {
            pieces,
            start: word.start,
            is_after_space: word.is_after_space,
        }
    }

    fn tail_of(&self, word: &UnbrokenWord, opportunity: BreakOpportunity) -> UnbrokenWord {
        let mut pieces: Vec<MeasuredPiece> = Vec::new();
        let mut piece_offset = 0;
        for piece in &word.pieces {
            let piece_end = piece_offset + piece.text.len();
            if piece_offset >= opportunity.offset_in_word {
                pieces.push(piece.clone());
            } else if piece_end > opportunity.offset_in_word {
                let offset_in_piece = opportunity.offset_in_word - piece_offset;
                let characters_in_head = piece.text[..offset_in_piece].chars().count();
                let characters = piece.characters_in_chapter.as_ref().map(|characters| {
                    CharacterCount(characters.start.0 + characters_in_head)..characters.end
                });
                pieces.push(MeasuredPiece::measured(
                    piece.text[offset_in_piece..].to_string(),
                    piece.style,
                    characters,
                    self.measurer,
                ));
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
            is_after_space: false,
        }
    }
}

#[derive(Default)]
struct WordsInWork {
    words: Vec<UnbrokenWord>,
    piece_before: PieceBefore,
    is_after_space: bool,
    has_piece_of_this_inline: bool,
}

impl WordsInWork {
    fn add_space(&mut self) {
        self.piece_before = PieceBefore::Nothing;
        self.is_after_space = true;
    }

    fn add_kept_spaces(&mut self, piece: MeasuredPiece, start: CharacterCount) {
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

    fn add_picture(&mut self, piece: MeasuredPiece, start: CharacterCount) {
        let joins_last_word = self.piece_before == PieceBefore::KeptSpacesAlone
            || self.piece_before == PieceBefore::Letters
                && self
                    .words
                    .last()
                    .and_then(|word| word.pieces.last())
                    .and_then(|last| last.text.chars().next_back())
                    .is_some_and(forbids_break_beside_picture);
        self.add(piece, start, joins_last_word);
        self.piece_before = PieceBefore::Picture;
    }

    fn add(&mut self, piece: MeasuredPiece, start: CharacterCount, joins_last_word: bool) {
        match self.words.last_mut() {
            Some(word) if joins_last_word => match word.pieces.last_mut() {
                Some(last) if self.has_piece_of_this_inline && last.can_take(&piece) => {
                    last.take(piece);
                }
                _ => word.pieces.push(piece),
            },
            _ => self.words.push(UnbrokenWord {
                pieces: vec![piece],
                start,
                is_after_space: self.is_after_space,
            }),
        }
        self.is_after_space = false;
        self.has_piece_of_this_inline = true;
    }
}

pub(crate) fn segments_of(inlines: &[Inline], start: CharacterCount) -> Vec<Segment> {
    let mut segments = Vec::new();
    let mut open = Segment {
        inlines: Vec::new(),
        start,
        ends_in_line_break: false,
    };
    let mut characters = start;
    for inline in inlines {
        match inline {
            Inline::LineBreak => {
                let next = Segment {
                    inlines: Vec::new(),
                    start: characters,
                    ends_in_line_break: false,
                };
                open.ends_in_line_break = true;
                segments.push(std::mem::replace(&mut open, next));
            }
            Inline::Text(span) if span.text.contains(LINE_BREAK) => {
                for (index, line) in span.text.split(LINE_BREAK).enumerate() {
                    if index > 0 {
                        characters += CharacterCount(1);
                        let next = Segment {
                            inlines: Vec::new(),
                            start: characters,
                            ends_in_line_break: false,
                        };
                        open.ends_in_line_break = true;
                        segments.push(std::mem::replace(&mut open, next));
                    }
                    if !line.is_empty() {
                        open.inlines.push(Inline::Text(Span {
                            text: line.to_string(),
                            ..span.clone()
                        }));
                        characters += CharacterCount(line.chars().count());
                    }
                }
            }
            inline => {
                open.inlines.push(inline.clone());
                characters += inline.length();
            }
        }
    }
    if !open.inlines.is_empty() {
        segments.push(open);
    }
    segments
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
