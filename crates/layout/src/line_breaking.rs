use std::collections::VecDeque;
use std::ops::Range;

use content::{
    CharacterCount, Inline, OBJECT_REPLACEMENT_CHARACTER, Picture, PictureHref, Size, Span,
    WhiteSpace,
};
use unicode_linebreak::{BreakClass, break_property};

use crate::hyphenation::{BreakOpportunity, HyphenAtBreak, Hyphenator};
use crate::{Measurer, Pixels, TextStyle, Tone, Typeface};

const HYPHEN: char = '-';
const NON_BREAKING_SPACE: char = '\u{a0}';
const DESCRIPTION_WORD_SEPARATOR: char = ' ';
const SPACE: char = ' ';
const LINE_BREAK: char = '\n';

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
    pub(crate) href: PictureHref,
    pub(crate) height: Pixels,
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
    pub(crate) height: Pixels,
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

#[derive(Clone, Copy)]
pub(crate) struct LineBreaker<'a> {
    pub(crate) measurer: &'a dyn Measurer,
    pub(crate) hyphenator: Hyphenator,
    pub(crate) text_size: Pixels,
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
                Inline::Text(span) => {
                    let style = self.style_of(span, block_style);
                    let mut rest = span.text.as_str();
                    while !rest.is_empty() {
                        let space_length = rest.len() - rest.trim_start_matches(SPACE).len();
                        if space_length > 0 && white_space == WhiteSpace::Kept {
                            let spaces = &rest[..space_length];
                            let characters_after = characters + space_length;
                            words.add_kept_spaces(
                                MeasuredPiece::measured(
                                    spaces.to_string(),
                                    style,
                                    Some(
                                        CharacterCount(characters)
                                            ..CharacterCount(characters_after),
                                    ),
                                    self.measurer,
                                ),
                                CharacterCount(characters),
                            );
                            characters = characters_after;
                            rest = &rest[space_length..];
                            continue;
                        }
                        if space_length > 0 {
                            words.add_space();
                            characters += space_length;
                            rest = &rest[space_length..];
                            continue;
                        }
                        let text_length = rest.find(SPACE).unwrap_or(rest.len());
                        let text = &rest[..text_length];
                        let characters_after = characters + text.chars().count();
                        words.add_letters(
                            MeasuredPiece::measured(
                                text.to_string(),
                                style,
                                Some(CharacterCount(characters)..CharacterCount(characters_after)),
                                self.measurer,
                            ),
                            CharacterCount(characters),
                        );
                        characters = characters_after;
                        rest = &rest[text_length..];
                    }
                }
                Inline::Picture(picture) => {
                    let start = CharacterCount(characters);
                    let room_width = match words.words.is_empty() {
                        true => picture_room.widths.first,
                        false => picture_room.widths.rest,
                    };
                    for (index, piece) in self
                        .picture_pieces(
                            picture,
                            block_style,
                            start,
                            room_width,
                            picture_room.height,
                        )
                        .into_iter()
                        .enumerate()
                    {
                        if index > 0 {
                            words.add_space();
                        }
                        words.add_picture(piece, start);
                    }
                    characters += picture.length().0;
                }
            }
        }
        words.words
    }

    fn style_of(&self, span: &Span, block_style: TextStyle) -> TextStyle {
        TextStyle {
            is_italic: span.is_italic,
            is_bold: span.is_bold,
            size: match span.size {
                Size::Pixels(pixels) => pixels,
                Size::TextSizes(text_sizes) => self.text_size * text_sizes,
            },
            typeface: if span.is_monospace {
                Typeface::Code
            } else {
                Typeface::Reading
            },
            ..block_style
        }
    }

    fn picture_pieces(
        &self,
        picture: &Picture,
        block_style: TextStyle,
        start: CharacterCount,
        room_width: Pixels,
        room_height: Pixels,
    ) -> Vec<MeasuredPiece> {
        match (&picture.file, &picture.description) {
            (Some(file), _) => {
                let own_width = Pixels(file.size.width.max(1) as f32);
                let own_height = Pixels(file.size.height.max(1) as f32);
                let scale = (room_width / own_width)
                    .min(room_height / own_height)
                    .clamp(0.0, 1.0);
                vec![MeasuredPiece {
                    text: OBJECT_REPLACEMENT_CHARACTER.to_string(),
                    style: block_style,
                    width: own_width * scale,
                    characters_in_chapter: Some(start..CharacterCount(start.0 + 1)),
                    picture: Some(InlinePicture {
                        href: file.href.clone(),
                        height: own_height * scale,
                    }),
                }]
            }
            (None, Some(description)) => {
                let style = TextStyle {
                    tone: Tone::Grey,
                    ..block_style
                };
                description
                    .split(DESCRIPTION_WORD_SEPARATOR)
                    .filter(|word| !word.is_empty())
                    .map(|word| {
                        MeasuredPiece::measured(word.to_string(), style, None, self.measurer)
                    })
                    .collect()
            }
            (None, None) => Vec::new(),
        }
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
            let room = line_width - width_before_word;
            let word_width = word.width();
            let fitting_width = match white_space {
                WhiteSpace::Collapsed => word_width,
                WhiteSpace::Kept => self.width_without_trailing_spaces(&word),
            };
            if fitting_width <= room {
                open_width = width_before_word + word_width;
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
