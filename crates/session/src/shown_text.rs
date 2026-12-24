use std::cmp::Ordering;
use std::collections::BTreeMap;
use std::ops::Range;

use content::{CharacterCount, PICTURE_LENGTH};
use layout::pages::{Lane, Line, LineKind, Page};
use layout::wide_tables::{Cell, Cut};
use layout::{Pixels, TextDirection};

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
    NearestTo(CharacterCount),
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
    text_direction: TextDirection,
    follows_break: bool,
    starts_block: bool,
}

struct ShownLine {
    page: usize,
    page_start: CharacterCount,
    top: Pixels,
    height: Pixels,
    lane: Lane,
    cut: Cut,
    is_cell_shown_whole: bool,
    characters: Range<CharacterCount>,
    words: Vec<usize>,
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

    fn left_at(&self, share_from_start: f32) -> Pixels {
        let share_from_left = match self.text_direction {
            TextDirection::LeftToRight => share_from_start,
            TextDirection::RightToLeft => 1.0 - share_from_start,
        };
        self.left + self.width * share_from_left
    }

    fn share_from_start_at(&self, left: Pixels) -> f32 {
        let distance_from_start = match self.text_direction {
            TextDirection::LeftToRight => left - self.left,
            TextDirection::RightToLeft => self.left + self.width - left,
        };
        (distance_from_start / self.width.max(Pixels(f32::EPSILON))).clamp(0.0, 1.0)
    }

    fn split_at_spaces(&self, text: &str) -> impl Iterator<Item = ShownWord> {
        let text_length = text.chars().count();
        let text_share = move |length: usize| length as f32 / text_length as f32;
        let mut next_index = 0;
        text.split_inclusive(char::is_whitespace)
            .filter_map(move |letters_and_space| {
                let index = next_index;
                next_index += letters_and_space.chars().count();
                let letter_count = letters_and_space.trim_end().chars().count();
                let start = self.characters.start + CharacterCount(index);
                let end = self
                    .characters
                    .end
                    .min(start + CharacterCount(letter_count));
                let one_end = self.left_at(text_share(index));
                let other_end = self.left_at(text_share(index + letter_count));
                (start < end).then(|| ShownWord {
                    characters: start..end,
                    left: one_end.min(other_end),
                    width: self.width * text_share(letter_count),
                    ..*self
                })
            })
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
    fn length(&self) -> usize {
        self.characters.end.0 - self.characters.start.0
    }

    fn middle(&self) -> Pixels {
        self.top + self.height / 2.0
    }

    fn bottom(&self) -> Pixels {
        self.top + self.height
    }

    fn join(&mut self, floated: ShownLine) {
        self.characters.start = self.characters.start.min(floated.characters.start);
        self.characters.end = self.characters.end.max(floated.characters.end);
        self.words.extend(floated.words);
        self.words.sort();
    }

    fn first_word(&self) -> usize {
        self.words[0]
    }

    fn last_word(&self) -> usize {
        self.words[self.words.len() - 1]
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
    pub(crate) fn of<'a>(pages: impl IntoIterator<Item = &'a Page>) -> ShownText {
        let pages: Vec<&Page> = pages.into_iter().collect();
        let mut text = ShownText {
            words: Vec::new(),
            lines: Vec::new(),
        };
        let mut does_block_start = false;
        let mut does_word_start = false;
        let mut owners_of_floated: BTreeMap<(usize, CharacterCount), usize> = BTreeMap::new();
        for (page_index, line) in lines_in_text_order(&pages) {
            does_block_start |= line.kind == LineKind::FirstInBlock;
            does_word_start |= line.kind != LineKind::Wrapped;
            let line_index = text.lines.len();
            let mut words = words_on(line, line_index);
            let Some(first_word) = words.iter_mut().min_by_key(|word| word.characters.start) else {
                continue;
            };
            first_word.starts_block = does_block_start;
            first_word.follows_break = does_word_start;
            text.words.extend(words);
            for start in &line.floated_line_starts {
                owners_of_floated.insert((page_index, *start), line_index);
            }
            text.lines.push(ShownLine {
                page: page_index,
                page_start: pages[page_index].start(),
                top: line.top,
                height: line.height,
                lane: line.lane,
                cut: line.cut(),
                is_cell_shown_whole: line
                    .wide_table_cell
                    .as_ref()
                    .is_none_or(Cell::is_shown_whole),
                characters: characters_on(line),
                words: Vec::new(),
            });
            does_block_start = false;
            does_word_start = false;
        }
        text.words.sort_by_key(|word| word.characters.start);
        for (index, word) in text.words.iter().enumerate() {
            text.lines[word.line].words.push(index);
        }
        if !owners_of_floated.is_empty() {
            text.join_floated_lines(&owners_of_floated);
        }
        text
    }

    fn join_floated_lines(&mut self, owners_of_floated: &BTreeMap<(usize, CharacterCount), usize>) {
        let owners: Vec<usize> = self
            .lines
            .iter()
            .enumerate()
            .map(|(index, line)| {
                let owner = owners_of_floated.get(&(line.page, line.characters.start));
                owner.copied().unwrap_or(index)
            })
            .collect();
        let is_joined = |line: usize| {
            let owner = owners[line];
            self.words_between(line, owner)
                .all(|word| owners[self.words[word].line] == owner)
        };
        let joined: Vec<bool> = (0..self.lines.len()).map(is_joined).collect();
        let mut new_indexes = vec![0; self.lines.len()];
        let mut lines: Vec<ShownLine> = Vec::with_capacity(self.lines.len());
        let mut floated: Vec<(usize, ShownLine)> = Vec::new();
        for (index, line) in std::mem::take(&mut self.lines).into_iter().enumerate() {
            if joined[index] && owners[index] != index {
                floated.push((owners[index], line));
            } else {
                new_indexes[index] = lines.len();
                lines.push(line);
            }
        }
        for (owner, line) in floated {
            lines[new_indexes[owner]].join(line);
        }
        for (index, line) in lines.iter().enumerate() {
            for word in &line.words {
                self.words[*word].line = index;
            }
        }
        self.lines = lines;
    }

    fn words_between(&self, line: usize, other: usize) -> Range<usize> {
        let (line, other) = (&self.lines[line], &self.lines[other]);
        if line.last_word() < other.first_word() {
            line.last_word() + 1..other.first_word()
        } else {
            other.last_word() + 1..line.first_word()
        }
    }

    pub(crate) fn at_or_after(&self, character: CharacterCount) -> Option<PageCursor> {
        let ends_after = |word: &usize| character < self.words[*word].characters.end;
        let every_word = 0..self.words.len();
        let (word_after, last_word) = match self.line_at(character) {
            Some(line) => (
                line.words.iter().copied().find(ends_after),
                line.last_word(),
            ),
            None => (every_word.clone().find(ends_after), every_word.last()?),
        };
        let cursor = word_after.map_or_else(
            || self.end_of(last_word),
            |word| self.nearest_in_word(word, character),
        );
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
            CursorToLandOn::NearestTo(character) => {
                self.nearest_on_page(shown_page_start, character)?
            }
            CursorToLandOn::LastCharacter => self.end_of(last_word),
            CursorToLandOn::LastWordStart => self.start_of(self.first_piece_of(last_word)),
            CursorToLandOn::LastLineStart => self.line_start(last_line),
            CursorToLandOn::LastParagraphStart => self.start_of(self.block_first_word(last_word)),
        };
        Some(self.on_its_page(cursor))
    }

    pub(crate) fn line_holding(&self, character: CharacterCount) -> Option<Range<CharacterCount>> {
        self.line_at(character).map(|line| line.characters.clone())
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
                self.word_after(cursor.word).map(|next| self.start_of(next))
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
            Motion::NextWord => self
                .word_after(self.last_piece_of(cursor.word))
                .map(|next| self.start_of(next)),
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
                self.word_after(end.word)
                    .map(|next| self.end_of(self.last_piece_of(next)))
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
            Motion::LineStart => Some(self.line_start(line)),
            Motion::LineEnd => Some(self.end_of(self.lines[line].last_word())),
            Motion::NextParagraph => (cursor.word + 1..self.words.len())
                .find(|later_word| self.words[*later_word].starts_block)
                .map(|first_word| self.start_of(first_word)),
            Motion::PreviousParagraph => {
                let first_word = self.block_first_word(cursor.word);
                let start = self.start_of(first_word);
                if (cursor.word, cursor.character) != (start.word, start.character) {
                    return Some(start);
                }
                let previous_block_last_word = first_word.checked_sub(1)?;
                Some(self.start_of(self.block_first_word(previous_block_last_word)))
            }
        }
    }

    fn first_cursor_on_page(&self, page_start: CharacterCount) -> Option<Cursor> {
        let first = self
            .lines
            .iter()
            .filter(|line| line.page_start == page_start)
            .flat_map(|line| &line.words)
            .min_by_key(|word| {
                let word = &self.words[**word];
                let line = &self.lines[word.line];
                let edges = (word.left, word.left + word.width);
                (
                    !line.is_cell_shown_whole,
                    line.cut.shown_part_of(edges).is_none(),
                )
            })?;
        Some(self.start_of(*first))
    }

    fn line_at(&self, character: CharacterCount) -> Option<&ShownLine> {
        self.lines
            .iter()
            .filter(|line| line.characters.contains(&character))
            .min_by_key(|line| line.length())
    }

    fn nearest_on_page(
        &self,
        page_start: CharacterCount,
        character: CharacterCount,
    ) -> Option<Cursor> {
        self.lines
            .iter()
            .filter(|line| line.page_start == page_start)
            .flat_map(|line| &line.words)
            .map(|word| self.nearest_in_word(*word, character))
            .min_by_key(|cursor| {
                let line = &self.lines[self.words[cursor.word].line];
                (
                    !line.characters.contains(&character),
                    cursor.character.0.abs_diff(character.0),
                )
            })
    }

    fn nearest_in_word(&self, word: usize, character: CharacterCount) -> Cursor {
        let (first, last) = (self.start_of(word), self.end_of(word));
        Cursor {
            word,
            character: character.clamp(first.character, last.character),
        }
    }

    fn word_holding(&self, character: CharacterCount) -> Option<usize> {
        self.words
            .iter()
            .position(|word| word.characters.contains(&character))
    }

    fn word_after(&self, word: usize) -> Option<usize> {
        Some(word + 1).filter(|next| *next < self.words.len())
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

    fn line_start(&self, line: usize) -> Cursor {
        self.start_of(self.lines[line].first_word())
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
        let word = &self.words[word];
        !word.follows_break && self.words[before].characters.end == word.characters.start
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

    fn block_first_word(&self, word: usize) -> usize {
        (0..=word)
            .rev()
            .find(|word_before| self.words[*word_before].starts_block)
            .unwrap_or(0)
    }

    fn middle_of(&self, cursor: Cursor) -> Pixels {
        let word = &self.words[cursor.word];
        let index_in_word = cursor.character.0 - word.characters.start.0;
        word.left_at((index_in_word as f32 + CHARACTER_MIDDLE) / word.character_count() as f32)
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
        let distance_to = |word: usize| self.words[word].distance_to(left).0;
        let line = &self.lines[line];
        line.words
            .iter()
            .copied()
            .min_by(|one, other| distance_to(*one).total_cmp(&distance_to(*other)))
            .unwrap_or(line.first_word())
    }

    fn nearest_on_line(&self, line: usize, left: Pixels) -> Cursor {
        let nearest = self.nearest_word_on(line, left);
        let word = &self.words[nearest];
        let character_count = word.character_count();
        let share_from_start = word.share_from_start_at(left);
        let index_in_word =
            ((share_from_start * character_count as f32) as usize).min(character_count - 1);
        Cursor {
            word: nearest,
            character: word.characters.start + CharacterCount(index_in_word),
        }
    }
}

fn lines_in_text_order<'a>(pages: &[&'a Page]) -> Vec<(usize, &'a Line)> {
    let mut lines: Vec<(usize, &Line)> = pages
        .iter()
        .enumerate()
        .flat_map(|(page_index, page)| page.lines.iter().map(move |line| (page_index, line)))
        .collect();
    lines.sort_by_key(|(_, line)| line.start);
    lines
}

fn words_on(line: &Line, line_index: usize) -> Vec<ShownWord> {
    let mut words = Vec::new();
    for word in &line.words {
        let Some(characters) = word.characters_in_chapter.clone() else {
            continue;
        };
        let whole = ShownWord {
            line: line_index,
            characters,
            left: word.left,
            width: word.width,
            text_direction: word.style.text_direction,
            follows_break: false,
            starts_block: false,
        };
        if word.text.contains(char::is_whitespace) {
            words.extend(whole.split_at_spaces(&word.text));
        } else if !whole.characters.is_empty() {
            words.push(whole);
        }
    }
    let pictures = line.pictures.iter().filter_map(|picture| {
        let character = picture.character_in_chapter?;
        Some(ShownWord {
            line: line_index,
            characters: character..character + PICTURE_LENGTH,
            left: picture.left,
            width: picture.width,
            text_direction: TextDirection::LeftToRight,
            follows_break: false,
            starts_block: false,
        })
    });
    words.extend(pictures);
    words
}

fn characters_on(line: &Line) -> Range<CharacterCount> {
    let word_ends = line
        .words
        .iter()
        .filter_map(|word| word.characters_in_chapter.as_ref())
        .map(|characters| characters.end);
    let picture_ends = line
        .pictures
        .iter()
        .filter_map(|picture| picture.character_in_chapter)
        .map(|character| character + PICTURE_LENGTH);
    let end = word_ends.chain(picture_ends).max().unwrap_or(line.start);
    line.start..end
}

#[cfg(test)]
mod tests;
