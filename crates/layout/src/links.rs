use std::ops::Range;

use content::{CharacterCount, Inline, LinkIndex, LinkTarget, PICTURE_LENGTH};

use crate::highlights::{Highlight, letters_highlight_in, whole_letters_highlight_in};
use crate::pages::{Line, Page, Word};
use crate::wide_tables::past_signs_beside;
use crate::{Measurer, Pixels};

const OPENING_BRACKETS: [char; 3] = ['(', '[', '{'];
const CLOSING_BRACKETS: [char; 3] = [')', ']', '}'];

#[derive(Debug, Clone, PartialEq)]
pub struct Link {
    pub characters: Range<CharacterCount>,
    pub target: LinkTarget,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LinkEnd {
    pub last_part: LastPart,
    pub label_side: LabelSide,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum LastPart {
    Letters(Highlight),
    Picture {
        picture: Highlight,
        line_height: Pixels,
    },
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum LabelSide {
    LeftOf(Pixels),
    RightOf(Pixels),
}

pub(crate) struct ChapterLinks<'a> {
    targets: &'a [LinkTarget],
    links: Vec<Link>,
    last_index: Option<LinkIndex>,
}

pub fn link_at(page: &Page, left: Pixels, top: Pixels) -> Option<&Link> {
    let picture_link = page
        .lines
        .iter()
        .filter(|line| line.cut().shows(left))
        .flat_map(|line| &line.pictures)
        .filter(|picture| {
            picture.left <= left
                && left < picture.left + picture.width
                && picture.top <= top
                && top < picture.top + picture.height
        })
        .find_map(|picture| {
            page.links
                .iter()
                .find(|link| picture.is_among(&link.characters))
        });
    if picture_link.is_some() {
        return picture_link;
    }
    let lines: Vec<&Line> = page
        .lines
        .iter()
        .filter(|line| line.is_at_height(top) && line.cut().shows(left))
        .collect();
    page.links.iter().find(|link| {
        lines.iter().any(|line| {
            words_edges(line, link)
                .is_some_and(|(leftmost, rightmost)| leftmost <= left && left < rightmost)
        })
    })
}

pub fn underlines_of(page: &Page, link: &Link, measurer: &dyn Measurer) -> Vec<Highlight> {
    page.lines
        .iter()
        .flat_map(|line| {
            underlined_characters(line, link)
                .into_iter()
                .filter_map(move |characters| letters_highlight_in(line, &characters, measurer))
        })
        .collect()
}

pub fn end_of(
    page: &Page,
    characters: &Range<CharacterCount>,
    measurer: &dyn Measurer,
) -> Option<LinkEnd> {
    let mut end: Option<(CharacterCount, LastPart, &Line)> = None;
    for line in &page.lines {
        let last_letter = line
            .words
            .iter()
            .flat_map(Word::chapter_characters)
            .map(|(distance, _)| distance)
            .filter(|distance| characters.contains(distance))
            .max();
        if let Some(last_letter) = last_letter
            && end.is_none_or(|(last, _, _)| last < last_letter)
            && let Some(highlight) = whole_letters_highlight_in(line, characters, measurer)
        {
            end = Some((last_letter, LastPart::Letters(highlight), line));
        }
        let last_picture = line
            .pictures
            .iter()
            .filter_map(|picture| Some((picture.character_in_chapter?, picture)))
            .filter(|(character, _)| characters.contains(character))
            .max_by_key(|(character, _)| *character);
        if let Some((character, picture)) = last_picture
            && end.is_none_or(|(last, _, _)| last < character)
        {
            let picture_end = LastPart::Picture {
                picture: Highlight::over(picture),
                line_height: line.text_height,
            };
            end = Some((character, picture_end, line));
        }
    }
    end.map(|(_, last_part, line)| LinkEnd {
        last_part,
        label_side: label_side_of(&last_part, line, page),
    })
}

fn label_side_of(last_part: &LastPart, line: &Line, page: &Page) -> LabelSide {
    let (LastPart::Letters(highlight)
    | LastPart::Picture {
        picture: highlight, ..
    }) = last_part;
    let right = highlight.right();
    if line.cut().is_at_left(right) {
        LabelSide::LeftOf(past_signs_beside(line, page).left)
    } else if line.cut().is_at_right(right) {
        LabelSide::RightOf(past_signs_beside(line, page).right)
    } else {
        LabelSide::RightOf(right)
    }
}

fn words_edges(line: &Line, link: &Link) -> Option<(Pixels, Pixels)> {
    line.words
        .iter()
        .filter(|word| {
            word.characters_in_chapter
                .as_ref()
                .is_some_and(|word_characters| intersect(word_characters, &link.characters))
        })
        .map(Word::edges)
        .reduce(|(leftmost, rightmost), (left, right)| (leftmost.min(left), rightmost.max(right)))
}

fn underlined_characters(line: &Line, link: &Link) -> Vec<Range<CharacterCount>> {
    let underlined = characters_between_brackets(line, link);
    let mut pictures: Vec<CharacterCount> = line
        .pictures
        .iter()
        .filter_map(|picture| picture.character_in_chapter)
        .filter(|character| underlined.contains(character))
        .collect();
    pictures.sort();
    let mut pieces = Vec::new();
    let mut start = underlined.start;
    for picture in pictures {
        if start < picture {
            pieces.push(start..picture);
        }
        start = CharacterCount(picture.0 + 1);
    }
    if start < underlined.end {
        pieces.push(start..underlined.end);
    }
    pieces
}

fn characters_between_brackets(line: &Line, link: &Link) -> Range<CharacterCount> {
    let link_characters = || {
        line.words
            .iter()
            .flat_map(Word::chapter_characters)
            .filter(|(distance, _)| link.characters.contains(distance))
    };
    let first = link_characters()
        .filter(|(_, character)| !OPENING_BRACKETS.contains(character))
        .map(|(distance, _)| distance)
        .min();
    let last = link_characters()
        .filter(|(_, character)| !CLOSING_BRACKETS.contains(character))
        .map(|(distance, _)| distance)
        .max();
    match (first, last) {
        (Some(first), Some(last)) if first <= last => first..CharacterCount(last.0 + 1),
        _ => link.characters.clone(),
    }
}

impl<'a> ChapterLinks<'a> {
    pub(crate) fn of(targets: &'a [LinkTarget]) -> ChapterLinks<'a> {
        ChapterLinks {
            targets,
            links: Vec::new(),
            last_index: None,
        }
    }

    pub(crate) fn add_inlines(&mut self, inlines: &[Inline], start: CharacterCount) {
        let mut characters_before = start;
        for inline in inlines {
            let characters_after = characters_before + inline.length();
            let link = match inline {
                Inline::Text(span) => span.link,
                Inline::Picture(picture) => picture.link,
                Inline::LineBreak | Inline::Marker(_) | Inline::AddedText(_) => None,
            };
            self.add(link, characters_before..characters_after);
            characters_before = characters_after;
        }
    }

    pub(crate) fn add(&mut self, link: Option<LinkIndex>, characters: Range<CharacterCount>) {
        let Some(index) = link else {
            return;
        };
        let Some(target) = self.targets.get(index.0) else {
            return;
        };
        if characters.is_empty() {
            return;
        }
        match self.links.last_mut() {
            Some(last)
                if last.characters.end == characters.start && self.last_index == Some(index) =>
            {
                last.characters.end = characters.end;
            }
            _ => {
                self.links.push(Link {
                    characters,
                    target: target.clone(),
                });
                self.last_index = Some(index);
            }
        }
    }

    pub(crate) fn put_on_their_pages(&self, pages: &mut [Page]) {
        for page in pages {
            let shown = characters_shown_on(page);
            page.links = self
                .links
                .iter()
                .filter(|link| holds_any_of(&shown, &link.characters))
                .cloned()
                .collect();
        }
    }
}

pub(crate) fn drop_hidden_links(page: &mut Page) {
    let shown = characters_shown_on(page);
    page.links
        .retain(|link| holds_any_of(&shown, &link.characters));
}

fn characters_shown_on(page: &Page) -> Vec<Range<CharacterCount>> {
    let mut shown: Vec<Range<CharacterCount>> = page
        .lines
        .iter()
        .flat_map(|line| {
            let word_characters = line
                .words
                .iter()
                .filter(|word| line.shows(word.edges()))
                .filter_map(|word| word.characters_in_chapter.clone());
            let picture_characters = line
                .pictures
                .iter()
                .filter(|picture| line.shows(picture.edges()))
                .filter_map(|picture| picture.character_in_chapter)
                .map(|character| character..character + PICTURE_LENGTH);
            word_characters.chain(picture_characters)
        })
        .filter(|characters| !characters.is_empty())
        .collect();
    shown.sort_by_key(|characters| characters.start);
    shown
}

fn holds_any_of(
    sorted_characters: &[Range<CharacterCount>],
    characters: &Range<CharacterCount>,
) -> bool {
    let first_after = sorted_characters.partition_point(|shown| shown.end <= characters.start);
    sorted_characters
        .get(first_after)
        .is_some_and(|shown| intersect(shown, characters))
}

pub(crate) fn intersect(one: &Range<CharacterCount>, other: &Range<CharacterCount>) -> bool {
    one.start < other.end && other.start < one.end
}

#[cfg(test)]
mod tests;
