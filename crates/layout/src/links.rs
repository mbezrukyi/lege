use std::ops::Range;

use content::{CharacterCount, LinkTarget, Span};

use crate::Pixels;
use crate::pages::Page;

#[derive(Debug, Clone, PartialEq)]
pub struct Link {
    pub characters: Range<CharacterCount>,
    pub target: LinkTarget,
}

pub fn link_at(page: &Page, left: Pixels, top: Pixels) -> Option<&Link> {
    let line = page
        .lines
        .iter()
        .find(|line| line.top <= top && top < line.top + line.height)?;
    page.links.iter().find(|link| {
        let mut edges: Option<(Pixels, Pixels)> = None;
        for word in &line.words {
            let is_in_link = word
                .characters_in_chapter
                .as_ref()
                .is_some_and(|word_characters| intersect(word_characters, &link.characters));
            if !is_in_link {
                continue;
            }
            let right = word.left + word.width;
            edges = Some(match edges {
                None => (word.left, right),
                Some((leftmost, rightmost)) => (leftmost.min(word.left), rightmost.max(right)),
            });
        }
        edges.is_some_and(|(leftmost, rightmost)| leftmost <= left && left < rightmost)
    })
}

pub(crate) fn add_links_of(spans: &[Span], start: CharacterCount, chapter_links: &mut Vec<Link>) {
    let mut characters_before_span = start.0;
    for span in spans {
        let characters_after_span = characters_before_span + span.text.chars().count();
        if let Some(target) = &span.link {
            match chapter_links.last_mut() {
                Some(last)
                    if last.characters.end.0 == characters_before_span
                        && last.target == *target =>
                {
                    last.characters.end = CharacterCount(characters_after_span);
                }
                _ => chapter_links.push(Link {
                    characters: CharacterCount(characters_before_span)
                        ..CharacterCount(characters_after_span),
                    target: target.clone(),
                }),
            }
        }
        characters_before_span = characters_after_span;
    }
}

pub(crate) fn put_links_on_their_pages(pages: &mut [Page], chapter_links: &[Link]) {
    for page in pages {
        let mut page_characters: Option<Range<CharacterCount>> = None;
        let characters_by_word = page
            .lines
            .iter()
            .flat_map(|line| &line.words)
            .filter_map(|word| word.characters_in_chapter.as_ref());
        for word_characters in characters_by_word {
            page_characters = Some(match page_characters {
                None => word_characters.clone(),
                Some(characters) => {
                    characters.start.min(word_characters.start)
                        ..characters.end.max(word_characters.end)
                }
            });
        }
        let Some(page_characters) = page_characters else {
            continue;
        };
        page.links = chapter_links
            .iter()
            .filter(|link| intersect(&link.characters, &page_characters))
            .cloned()
            .collect();
    }
}

fn intersect(one: &Range<CharacterCount>, other: &Range<CharacterCount>) -> bool {
    one.start < other.end && other.start < one.end
}

#[cfg(test)]
mod tests;
