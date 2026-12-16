use std::ops::Range;

use content::CharacterCount;
use layout::Page;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Motion {
    PreviousCharacter,
    NextCharacter,
    NextWord,
    PreviousWord,
    EndOfWord,
    NextLine,
    PreviousLine,
    StartOfLine,
    EndOfLine,
    NextParagraph,
    PreviousParagraph,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum CursorToLandOn {
    FirstCharacter,
    FirstCharacterOfTheShownPage,
    LastCharacter,
    StartOfTheLastWord,
    StartOfTheLastLine,
    StartOfTheLastParagraph,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct CursorOnAPage {
    pub(crate) character: CharacterCount,
    pub(crate) start_of_its_page: CharacterCount,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Moved {
    To(CursorOnAPage),
    PastTheEndOfTheChapter,
    BeforeTheStartOfTheChapter,
}

struct ShownWord {
    line: usize,
    characters: Range<usize>,
    left: f32,
    width: f32,
}

struct ShownLine {
    start_of_its_page: CharacterCount,
    words: Range<usize>,
    starts_a_block: bool,
}

pub(crate) struct ShownText {
    words: Vec<ShownWord>,
    lines: Vec<ShownLine>,
}

#[derive(Clone, Copy)]
struct Cursor {
    word: usize,
    character: usize,
}

const MIDDLE_OF_A_CHARACTER: f32 = 0.5;

impl Motion {
    pub(crate) fn cursor_to_land_on_in_the_previous_chapter(self) -> CursorToLandOn {
        match self {
            Motion::PreviousWord => CursorToLandOn::StartOfTheLastWord,
            Motion::PreviousLine => CursorToLandOn::StartOfTheLastLine,
            Motion::PreviousParagraph => CursorToLandOn::StartOfTheLastParagraph,
            Motion::PreviousCharacter
            | Motion::NextCharacter
            | Motion::NextWord
            | Motion::EndOfWord
            | Motion::NextLine
            | Motion::StartOfLine
            | Motion::EndOfLine
            | Motion::NextParagraph => CursorToLandOn::LastCharacter,
        }
    }

    fn goes_forward(self) -> bool {
        match self {
            Motion::NextCharacter
            | Motion::NextWord
            | Motion::EndOfWord
            | Motion::NextLine
            | Motion::EndOfLine
            | Motion::NextParagraph => true,
            Motion::PreviousCharacter
            | Motion::PreviousWord
            | Motion::PreviousLine
            | Motion::StartOfLine
            | Motion::PreviousParagraph => false,
        }
    }

    fn is_repeated_by_a_count(self) -> bool {
        !matches!(self, Motion::StartOfLine | Motion::EndOfLine)
    }
}

impl ShownText {
    pub(crate) fn of(pages: &[Page]) -> ShownText {
        let mut text = ShownText {
            words: Vec::new(),
            lines: Vec::new(),
        };
        let mut does_a_block_start = false;
        for page in pages {
            for line in &page.lines {
                does_a_block_start |= line.starts_a_block;
                let line_index = text.lines.len();
                let mut words: Vec<ShownWord> = line
                    .words
                    .iter()
                    .filter_map(|word| {
                        let of_word = word.characters_of_the_chapter.as_ref()?;
                        (of_word.start < of_word.end).then_some(ShownWord {
                            line: line_index,
                            characters: of_word.start.0..of_word.end.0,
                            left: word.left.0,
                            width: word.width.0,
                        })
                    })
                    .collect();
                if words.is_empty() {
                    continue;
                }
                words.sort_by_key(|word| word.characters.start);
                let first_word = text.words.len();
                text.words.extend(words);
                text.lines.push(ShownLine {
                    start_of_its_page: page.start,
                    words: first_word..text.words.len(),
                    starts_a_block: does_a_block_start,
                });
                does_a_block_start = false;
            }
        }
        text
    }

    pub(crate) fn at_or_after(&self, character: CharacterCount) -> Option<CursorOnAPage> {
        let cursor = self
            .word_holding(character)
            .map(|word| Cursor {
                word,
                character: character.0,
            })
            .or_else(|| {
                self.words
                    .iter()
                    .position(|word| word.characters.start > character.0)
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

    pub(crate) fn first_on_the_page_starting_at(
        &self,
        start_of_the_page: CharacterCount,
    ) -> Option<CursorOnAPage> {
        Some(self.on_its_page(self.first_of_the_page_starting_at(start_of_the_page)?))
    }

    pub(crate) fn landing(
        &self,
        on: CursorToLandOn,
        start_of_the_shown_page: CharacterCount,
    ) -> Option<CursorOnAPage> {
        let last_word = self.words.len().checked_sub(1)?;
        let last_line = self.lines.len().checked_sub(1)?;
        let cursor = match on {
            CursorToLandOn::FirstCharacter => self.start_of(0),
            CursorToLandOn::FirstCharacterOfTheShownPage => {
                self.first_of_the_page_starting_at(start_of_the_shown_page)?
            }
            CursorToLandOn::LastCharacter => self.end_of(last_word),
            CursorToLandOn::StartOfTheLastWord => {
                self.start_of(self.first_piece_of_the_word(last_word))
            }
            CursorToLandOn::StartOfTheLastLine => self.start_of(self.lines[last_line].words.start),
            CursorToLandOn::StartOfTheLastParagraph => self.start_of(
                self.lines[self.first_line_of_the_block(last_line)]
                    .words
                    .start,
            ),
        };
        Some(self.on_its_page(cursor))
    }

    pub(crate) fn line_holding(&self, character: CharacterCount) -> Option<Range<CharacterCount>> {
        let line = &self.lines[self.words[self.word_holding(character)?].line];
        let words = &self.words[line.words.clone()];
        let start = words.iter().map(|word| word.characters.start).min()?;
        let end = words.iter().map(|word| word.characters.end).max()?;
        Some(CharacterCount(start)..CharacterCount(end))
    }

    pub(crate) fn word_around(&self, character: CharacterCount) -> Option<Range<CharacterCount>> {
        let piece = self.word_holding(character)?;
        let first = self.first_piece_of_the_word(piece);
        let last = self.last_piece_of_the_word(piece);
        Some(
            CharacterCount(self.words[first].characters.start)
                ..CharacterCount(self.words[last].characters.end),
        )
    }

    pub(crate) fn moved(&self, from: CharacterCount, motion: Motion, repeats: usize) -> Moved {
        let past_the_chapter = if motion.goes_forward() {
            Moved::PastTheEndOfTheChapter
        } else {
            Moved::BeforeTheStartOfTheChapter
        };
        let Some(word) = self.word_holding(from) else {
            return past_the_chapter;
        };
        let mut cursor = Cursor {
            word,
            character: from.0,
        };
        let steps = if motion.is_repeated_by_a_count() {
            repeats.max(1)
        } else {
            1
        };
        for _ in 0..steps {
            match self.one_step(cursor, motion) {
                Some(after_the_step) => cursor = after_the_step,
                None => return past_the_chapter,
            }
        }
        Moved::To(self.on_its_page(cursor))
    }

    fn one_step(&self, cursor: Cursor, motion: Motion) -> Option<Cursor> {
        let word = &self.words[cursor.word];
        let line = word.line;
        match motion {
            Motion::NextCharacter => {
                if cursor.character + 1 < word.characters.end {
                    return Some(Cursor {
                        character: cursor.character + 1,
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
                        character: cursor.character - 1,
                        ..cursor
                    });
                }
                cursor.word.checked_sub(1).map(|word| self.end_of(word))
            }
            Motion::NextWord => {
                let next = self.last_piece_of_the_word(cursor.word) + 1;
                self.words.get(next).map(|_| self.start_of(next))
            }
            Motion::PreviousWord => {
                let first_piece = self.first_piece_of_the_word(cursor.word);
                if cursor.character > self.words[first_piece].characters.start {
                    return Some(self.start_of(first_piece));
                }
                let last_piece_of_the_word_before = first_piece.checked_sub(1)?;
                Some(self.start_of(self.first_piece_of_the_word(last_piece_of_the_word_before)))
            }
            Motion::EndOfWord => {
                let end = self.end_of(self.last_piece_of_the_word(cursor.word));
                if cursor.character < end.character {
                    return Some(end);
                }
                self.words
                    .get(end.word + 1)
                    .map(|_| self.end_of(self.last_piece_of_the_word(end.word + 1)))
            }
            Motion::NextLine => self
                .lines
                .get(line + 1)
                .map(|_| self.nearest_on_the_line(line + 1, self.middle_of(cursor))),
            Motion::PreviousLine => line
                .checked_sub(1)
                .map(|line_above| self.nearest_on_the_line(line_above, self.middle_of(cursor))),
            Motion::StartOfLine => Some(self.start_of(self.lines[line].words.start)),
            Motion::EndOfLine => Some(self.end_of(self.lines[line].words.end - 1)),
            Motion::NextParagraph => (line + 1..self.lines.len())
                .find(|later_line| self.lines[*later_line].starts_a_block)
                .map(|first_line| self.start_of(self.lines[first_line].words.start)),
            Motion::PreviousParagraph => {
                let first_line = self.first_line_of_the_block(line);
                let start = self.start_of(self.lines[first_line].words.start);
                if (cursor.word, cursor.character) != (start.word, start.character) {
                    return Some(start);
                }
                let last_line_of_the_block_before = first_line.checked_sub(1)?;
                let first_line_before = self.first_line_of_the_block(last_line_of_the_block_before);
                Some(self.start_of(self.lines[first_line_before].words.start))
            }
        }
    }

    fn first_of_the_page_starting_at(&self, start_of_the_page: CharacterCount) -> Option<Cursor> {
        let line = self
            .lines
            .iter()
            .find(|line| line.start_of_its_page == start_of_the_page)?;
        Some(self.start_of(line.words.start))
    }

    fn word_holding(&self, character: CharacterCount) -> Option<usize> {
        self.words
            .iter()
            .position(|word| word.characters.contains(&character.0))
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
            character: self.words[word].characters.end - 1,
        }
    }

    fn on_its_page(&self, cursor: Cursor) -> CursorOnAPage {
        CursorOnAPage {
            character: CharacterCount(cursor.character),
            start_of_its_page: self.lines[self.words[cursor.word].line].start_of_its_page,
        }
    }

    fn continues_the_word_before(&self, word: usize) -> bool {
        let Some(before) = word.checked_sub(1) else {
            return false;
        };
        let line = &self.lines[self.words[word].line];
        let starts_a_block = line.starts_a_block && line.words.start == word;
        !starts_a_block && self.words[before].characters.end == self.words[word].characters.start
    }

    fn first_piece_of_the_word(&self, mut word: usize) -> usize {
        while self.continues_the_word_before(word) {
            word -= 1;
        }
        word
    }

    fn last_piece_of_the_word(&self, mut word: usize) -> usize {
        while word + 1 < self.words.len() && self.continues_the_word_before(word + 1) {
            word += 1;
        }
        word
    }

    fn first_line_of_the_block(&self, line: usize) -> usize {
        (0..=line)
            .rev()
            .find(|line_above| self.lines[*line_above].starts_a_block)
            .unwrap_or(0)
    }

    fn middle_of(&self, cursor: Cursor) -> f32 {
        let word = &self.words[cursor.word];
        let characters_before = (cursor.character - word.characters.start) as f32;
        word.left
            + word.width * (characters_before + MIDDLE_OF_A_CHARACTER)
                / word.characters.len() as f32
    }

    fn nearest_on_the_line(&self, line: usize, left: f32) -> Cursor {
        let words = self.lines[line].words.clone();
        let distance_to = |word: &ShownWord| {
            if left < word.left {
                word.left - left
            } else {
                (left - word.left - word.width).max(0.0)
            }
        };
        let nearest = words
            .clone()
            .min_by(|one, other| {
                distance_to(&self.words[*one]).total_cmp(&distance_to(&self.words[*other]))
            })
            .unwrap_or(words.start);
        let word = &self.words[nearest];
        let character_count = word.characters.len();
        let share_of_the_word = ((left - word.left) / word.width.max(f32::EPSILON)).clamp(0.0, 1.0);
        let characters_before =
            ((share_of_the_word * character_count as f32) as usize).min(character_count - 1);
        Cursor {
            word: nearest,
            character: word.characters.start + characters_before,
        }
    }
}

#[cfg(test)]
mod tests;
