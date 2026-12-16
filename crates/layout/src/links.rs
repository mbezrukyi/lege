use std::ops::Range;

use content::{CharacterCount, LinkTarget, Span};

use crate::Pixels;
use crate::pages::Page;

#[derive(Debug, Clone, PartialEq)]
pub struct LinkOfThePage {
    pub characters: Range<CharacterCount>,
    pub target: LinkTarget,
}

pub fn link_at(page: &Page, left: Pixels, top: Pixels) -> Option<&LinkOfThePage> {
    let line = page
        .lines
        .iter()
        .find(|line| line.top <= top && top < line.top + line.height)?;
    page.links.iter().find(|link| {
        let mut edges: Option<(Pixels, Pixels)> = None;
        for word in &line.words {
            let is_of_the_link = word
                .characters_of_the_chapter
                .as_ref()
                .is_some_and(|of_word| intersect(of_word, &link.characters));
            if !is_of_the_link {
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

pub(crate) fn add_links_of(
    spans: &[Span],
    start: CharacterCount,
    links_of_the_chapter: &mut Vec<LinkOfThePage>,
) {
    let mut characters_before_the_span = start.0;
    for span in spans {
        let characters_after_the_span = characters_before_the_span + span.text.chars().count();
        if let Some(target) = &span.link {
            match links_of_the_chapter.last_mut() {
                Some(last)
                    if last.characters.end.0 == characters_before_the_span
                        && last.target == *target =>
                {
                    last.characters.end = CharacterCount(characters_after_the_span);
                }
                _ => links_of_the_chapter.push(LinkOfThePage {
                    characters: CharacterCount(characters_before_the_span)
                        ..CharacterCount(characters_after_the_span),
                    target: target.clone(),
                }),
            }
        }
        characters_before_the_span = characters_after_the_span;
    }
}

pub(crate) fn put_links_on_their_pages(pages: &mut [Page], links_of_the_chapter: &[LinkOfThePage]) {
    for page in pages {
        let mut characters_of_the_page: Option<Range<CharacterCount>> = None;
        let characters_of_the_words = page
            .lines
            .iter()
            .flat_map(|line| &line.words)
            .filter_map(|word| word.characters_of_the_chapter.as_ref());
        for of_word in characters_of_the_words {
            characters_of_the_page = Some(match characters_of_the_page {
                None => of_word.clone(),
                Some(of_page) => of_page.start.min(of_word.start)..of_page.end.max(of_word.end),
            });
        }
        let Some(characters_of_the_page) = characters_of_the_page else {
            continue;
        };
        page.links = links_of_the_chapter
            .iter()
            .filter(|link| intersect(&link.characters, &characters_of_the_page))
            .cloned()
            .collect();
    }
}

fn intersect(one: &Range<CharacterCount>, other: &Range<CharacterCount>) -> bool {
    one.start < other.end && other.start < one.end
}

#[cfg(test)]
mod tests;
