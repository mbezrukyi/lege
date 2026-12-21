use std::cmp::Ordering;
use std::ops::Range;

use content::{CharacterCount, PICTURE_LENGTH};
use layout::Pixels;
use layout::pages::{Lane, Line, LineKind, Page};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Motion {
    PreviousCharacter,
    NextCharacter,
    NextWord,
    PreviousWord,
    WordEnd,
    NextLine,
    PreviousLine,
    LineStart,
    LineEnd,
    NextParagraph,
    PreviousParagraph,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum CursorToLandOn {
    FirstCharacter,
    FirstShownCharacter,
    LastCharacter,
    LastWordStart,
    LastLineStart,
    LastParagraphStart,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct PageCursor {
    pub(crate) character: CharacterCount,
    pub(crate) page_start: CharacterCount,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Moved {
    To(PageCursor),
    PastChapterEnd,
    BeforeChapterStart,
}

struct ShownWord {
    line: usize,
    characters: Range<CharacterCount>,
    left: Pixels,
    width: Pixels,
}

struct ShownLine {
    page: usize,
    page_start: CharacterCount,
    top: Pixels,
    height: Pixels,
    lane: Lane,
    words: Range<usize>,
    starts_block: bool,
    starts_word: bool,
}

pub(crate) struct ShownText {
    words: Vec<ShownWord>,
    lines: Vec<ShownLine>,
}

#[derive(Clone, Copy)]
struct Cursor {
    word: usize,
    character: CharacterCount,
}

const CHARACTER_MIDDLE: f32 = 0.5;

impl Motion {
    pub(crate) fn cursor_to_land_on_in_previous_chapter(self) -> CursorToLandOn {
        match self {
            Motion::PreviousWord => CursorToLandOn::LastWordStart,
            Motion::PreviousLine => CursorToLandOn::LastLineStart,
            Motion::PreviousParagraph => CursorToLandOn::LastParagraphStart,
            Motion::PreviousCharacter
            | Motion::NextCharacter
            | Motion::NextWord
            | Motion::WordEnd
            | Motion::NextLine
            | Motion::LineStart
            | Motion::LineEnd
            | Motion::NextParagraph => CursorToLandOn::LastCharacter,
        }
    }

    fn goes_forward(self) -> bool {
        match self {
            Motion::NextCharacter
            | Motion::NextWord
            | Motion::WordEnd
            | Motion::NextLine
            | Motion::LineEnd
            | Motion::NextParagraph => true,
            Motion::PreviousCharacter
            | Motion::PreviousWord
            | Motion::PreviousLine
            | Motion::LineStart
            | Motion::PreviousParagraph => false,
        }
    }

    fn is_repeated_by_count(self) -> bool {
        !matches!(self, Motion::LineStart | Motion::LineEnd)
    }
}

impl ShownWord {
    fn character_count(&self) -> usize {
        self.characters.end.0 - self.characters.start.0
    }

    fn distance_to(&self, left: Pixels) -> Pixels {
        if left < self.left {
            self.left - left
        } else {
            (left - self.left - self.width).max(Pixels::ZERO)
        }
    }
}

impl ShownLine {
    fn middle(&self) -> Pixels {
        self.top + self.height / 2.0
    }

    fn bottom(&self) -> Pixels {
        self.top + self.height
    }

    fn is_above(&self, other: &ShownLine) -> bool {
        match self.page.cmp(&other.page) {
            Ordering::Less => true,
            Ordering::Equal => self.bottom() <= other.middle() && self.middle() <= other.top,
            Ordering::Greater => false,
        }
    }
}

impl ShownText {
    pub(crate) fn of(pages: &[Page]) -> ShownText {
        let mut text = ShownText {
            words: Vec::new(),
            lines: Vec::new(),
        };
        let mut does_block_start = false;
        let mut does_word_start = false;
        for (page_index, line) in lines_in_text_order(pages) {
            does_block_start |= line.kind == LineKind::FirstInBlock;
            does_word_start |= line.kind != LineKind::Wrapped;
            let words = words_on(line, text.lines.len());
            if words.is_empty() {
                continue;
            }
            let first_word = text.words.len();
            text.words.extend(words);
            text.lines.push(ShownLine {
                page: page_index,
                page_start: pages[page_index].start,
                top: line.top,
                height: line.height,
                lane: line.lane,
                words: first_word..text.words.len(),
                starts_block: does_block_start,
                starts_word: does_word_start,
            });
            does_block_start = false;
            does_word_start = false;
        }
        text
    }

    pub(crate) fn at_or_after(&self, character: CharacterCount) -> Option<PageCursor> {
        let cursor = self
            .word_holding(character)
            .map(|word| Cursor { word, character })
            .or_else(|| {
                self.words
                    .iter()
                    .position(|word| word.characters.start > character)
                    .map(|word| self.start_of(word))
            })
            .or_else(|| {
                self.words
                    .len()
                    .checked_sub(1)
                    .map(|last| self.end_of(last))
            })?;
        Some(self.on_its_page(cursor))
    }

    pub(crate) fn first_on_page(&self, page_start: CharacterCount) -> Option<PageCursor> {
        Some(self.on_its_page(self.first_cursor_on_page(page_start)?))
    }

    pub(crate) fn landing(
        &self,
        on: CursorToLandOn,
        shown_page_start: CharacterCount,
    ) -> Option<PageCursor> {
        let last_word = self.words.len().checked_sub(1)?;
        let last_line = self.lines.len().checked_sub(1)?;
        let cursor = match on {
            CursorToLandOn::FirstCharacter => self.start_of(0),
            CursorToLandOn::FirstShownCharacter => self.first_cursor_on_page(shown_page_start)?,
            CursorToLandOn::LastCharacter => self.end_of(last_word),
            CursorToLandOn::LastWordStart => self.start_of(self.first_piece_of(last_word)),
            CursorToLandOn::LastLineStart => self.start_of(self.lines[last_line].words.start),
            CursorToLandOn::LastParagraphStart => {
                self.start_of(self.lines[self.block_first_line(last_line)].words.start)
            }
        };
        Some(self.on_its_page(cursor))
    }

    pub(crate) fn line_holding(&self, character: CharacterCount) -> Option<Range<CharacterCount>> {
        let line = &self.lines[self.words[self.word_holding(character)?].line];
        let words = &self.words[line.words.clone()];
        let start = words.iter().map(|word| word.characters.start).min()?;
        let end = words.iter().map(|word| word.characters.end).max()?;
        Some(start..end)
    }

    pub(crate) fn word_around(&self, character: CharacterCount) -> Option<Range<CharacterCount>> {
        let piece = self.word_holding(character)?;
        let first = self.first_piece_of(piece);
        let last = self.last_piece_of(piece);
        Some(self.words[first].characters.start..self.words[last].characters.end)
    }

    pub(crate) fn moved(&self, from: CharacterCount, motion: Motion, repeats: usize) -> Moved {
        let past_chapter = if motion.goes_forward() {
            Moved::PastChapterEnd
        } else {
            Moved::BeforeChapterStart
        };
        let Some(word) = self.word_holding(from) else {
            return past_chapter;
        };
        let mut cursor = Cursor {
            word,
            character: from,
        };
        let steps = if motion.is_repeated_by_count() {
            repeats.max(1)
        } else {
            1
        };
        for _ in 0..steps {
            match self.one_step(cursor, motion) {
                Some(after_step) => cursor = after_step,
                None => return past_chapter,
            }
        }
        Moved::To(self.on_its_page(cursor))
    }

    fn one_step(&self, cursor: Cursor, motion: Motion) -> Option<Cursor> {
        let word = &self.words[cursor.word];
        let line = word.line;
        match motion {
            Motion::NextCharacter => {
                let next_character = cursor.character + CharacterCount(1);
                if next_character < word.characters.end {
                    return Some(Cursor {
                        character: next_character,
                        ..cursor
                    });
                }
                self.words
                    .get(cursor.word + 1)
                    .map(|_| self.start_of(cursor.word + 1))
            }
            Motion::PreviousCharacter => {
                if cursor.character > word.characters.start {
                    return Some(Cursor {
                        character: CharacterCount(cursor.character.0 - 1),
                        ..cursor
                    });
                }
                cursor.word.checked_sub(1).map(|word| self.end_of(word))
            }
            Motion::NextWord => {
                let next = self.last_piece_of(cursor.word) + 1;
                self.words.get(next).map(|_| self.start_of(next))
            }
            Motion::PreviousWord => {
                let first_piece = self.first_piece_of(cursor.word);
                if cursor.character > self.words[first_piece].characters.start {
                    return Some(self.start_of(first_piece));
                }
                let previous_word_last_piece = first_piece.checked_sub(1)?;
                Some(self.start_of(self.first_piece_of(previous_word_last_piece)))
            }
            Motion::WordEnd => {
                let end = self.end_of(self.last_piece_of(cursor.word));
                if cursor.character < end.character {
                    return Some(end);
                }
                self.words
                    .get(end.word + 1)
                    .map(|_| self.end_of(self.last_piece_of(end.word + 1)))
            }
            Motion::NextLine => {
                let left = self.middle_of(cursor);
                self.line_below(line, left)
                    .map(|line_below| self.nearest_on_line(line_below, left))
            }
            Motion::PreviousLine => {
                let left = self.middle_of(cursor);
                self.line_above(line, left)
                    .map(|line_above| self.nearest_on_line(line_above, left))
            }
            Motion::LineStart => Some(self.start_of(self.lines[line].words.start)),
            Motion::LineEnd => Some(self.end_of(self.lines[line].words.end - 1)),
            Motion::NextParagraph => (line + 1..self.lines.len())
                .find(|later_line| self.lines[*later_line].starts_block)
                .map(|first_line| self.start_of(self.lines[first_line].words.start)),
            Motion::PreviousParagraph => {
                let first_line = self.block_first_line(line);
                let start = self.start_of(self.lines[first_line].words.start);
                if (cursor.word, cursor.character) != (start.word, start.character) {
                    return Some(start);
                }
                let previous_block_last_line = first_line.checked_sub(1)?;
                let first_line_before = self.block_first_line(previous_block_last_line);
                Some(self.start_of(self.lines[first_line_before].words.start))
            }
        }
    }

    fn first_cursor_on_page(&self, page_start: CharacterCount) -> Option<Cursor> {
        let line = self
            .lines
            .iter()
            .find(|line| line.page_start == page_start)?;
        Some(self.start_of(line.words.start))
    }

    fn word_holding(&self, character: CharacterCount) -> Option<usize> {
        self.words
            .iter()
            .position(|word| word.characters.contains(&character))
    }

    fn start_of(&self, word: usize) -> Cursor {
        Cursor {
            word,
            character: self.words[word].characters.start,
        }
    }

    fn end_of(&self, word: usize) -> Cursor {
        Cursor {
            word,
            character: CharacterCount(self.words[word].characters.end.0 - 1),
        }
    }

    fn on_its_page(&self, cursor: Cursor) -> PageCursor {
        PageCursor {
            character: cursor.character,
            page_start: self.lines[self.words[cursor.word].line].page_start,
        }
    }

    fn continues_previous_word(&self, word: usize) -> bool {
        let Some(before) = word.checked_sub(1) else {
            return false;
        };
        let line = &self.lines[self.words[word].line];
        let starts_word = line.starts_word && line.words.start == word;
        !starts_word && self.words[before].characters.end == self.words[word].characters.start
    }

    fn first_piece_of(&self, mut word: usize) -> usize {
        while self.continues_previous_word(word) {
            word -= 1;
        }
        word
    }

    fn last_piece_of(&self, mut word: usize) -> usize {
        while word + 1 < self.words.len() && self.continues_previous_word(word + 1) {
            word += 1;
        }
        word
    }

    fn block_first_line(&self, line: usize) -> usize {
        (0..=line)
            .rev()
            .find(|line_above| self.lines[*line_above].starts_block)
            .unwrap_or(0)
    }

    fn middle_of(&self, cursor: Cursor) -> Pixels {
        let word = &self.words[cursor.word];
        let index_in_word = cursor.character.0 - word.characters.start.0;
        let word_share = (index_in_word as f32 + CHARACTER_MIDDLE) / word.character_count() as f32;
        word.left + word.width * word_share
    }

    fn line_below(&self, line: usize, left: Pixels) -> Option<usize> {
        let from = &self.lines[line];
        self.nearest_line(left, |other| {
            from.is_above(other)
                .then(|| (other.page - from.page, other.top - from.bottom()))
        })
    }

    fn line_above(&self, line: usize, left: Pixels) -> Option<usize> {
        let from = &self.lines[line];
        self.nearest_line(left, |other| {
            other
                .is_above(from)
                .then(|| (from.page - other.page, from.top - other.bottom()))
        })
    }

    fn nearest_line(
        &self,
        left: Pixels,
        pages_and_height_between: impl Fn(&ShownLine) -> Option<(usize, Pixels)>,
    ) -> Option<usize> {
        let distance_to_words = |line: usize| {
            let word = &self.words[self.nearest_word_on(line, left)];
            word.distance_to(left).0
        };
        self.lines
            .iter()
            .enumerate()
            .filter_map(|(index, line)| {
                let between = pages_and_height_between(line)?;
                Some((index, (!line.lane.holds(left), between)))
            })
            .min_by(|(one, distance), (other, other_distance)| {
                distance
                    .partial_cmp(other_distance)
                    .unwrap_or(Ordering::Equal)
                    .then_with(|| distance_to_words(*one).total_cmp(&distance_to_words(*other)))
            })
            .map(|(index, _)| index)
    }

    fn nearest_word_on(&self, line: usize, left: Pixels) -> usize {
        let words = self.lines[line].words.clone();
        let first = words.start;
        words
            .min_by(|one, other| {
                let distance_to = |word: usize| self.words[word].distance_to(left).0;
                distance_to(*one).total_cmp(&distance_to(*other))
            })
            .unwrap_or(first)
    }

    fn nearest_on_line(&self, line: usize, left: Pixels) -> Cursor {
        let nearest = self.nearest_word_on(line, left);
        let word = &self.words[nearest];
        let character_count = word.character_count();
        let word_share =
            ((left - word.left) / word.width.max(Pixels(f32::EPSILON))).clamp(0.0, 1.0);
        let index_in_word =
            ((word_share * character_count as f32) as usize).min(character_count - 1);
        Cursor {
            word: nearest,
            character: word.characters.start + CharacterCount(index_in_word),
        }
    }
}

fn lines_in_text_order(pages: &[Page]) -> Vec<(usize, &Line)> {
    let mut lines: Vec<(usize, &Line)> = pages
        .iter()
        .enumerate()
        .flat_map(|(page_index, page)| page.lines.iter().map(move |line| (page_index, line)))
        .collect();
    lines.sort_by_key(|(_, line)| line.start);
    lines
}

fn words_on(line: &Line, line_index: usize) -> Vec<ShownWord> {
    let pictures = line.pictures.iter().filter_map(|picture| {
        let character = picture.character_in_chapter?;
        Some(ShownWord {
            line: line_index,
            characters: character..character + PICTURE_LENGTH,
            left: picture.left,
            width: picture.width,
        })
    });
    let mut words: Vec<ShownWord> = line
        .words
        .iter()
        .filter_map(|word| {
            let word_characters = word.characters_in_chapter.as_ref()?;
            (word_characters.start < word_characters.end).then_some(ShownWord {
                line: line_index,
                characters: word_characters.clone(),
                left: word.left,
                width: word.width,
            })
        })
        .chain(pictures)
        .collect();
    words.sort_by_key(|word| word.characters.start);
    words
}

#[cfg(test)]
mod tests;
