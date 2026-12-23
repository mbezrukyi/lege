use std::collections::BTreeMap;
use std::slice;

use content::{Block, Chapter, Inline, Inside, Marker, Picture, Shown};
use layout::pages::Page;

#[derive(Debug, Default, PartialEq, Eq)]
pub struct Letters {
    counts: BTreeMap<char, usize>,
}

impl Letters {
    pub fn in_content(chapter: &Chapter) -> Letters {
        let mut letters = Letters::default();
        letters.add_blocks(&chapter.blocks);
        letters
    }

    pub fn in_pages(pages: &[Page]) -> Letters {
        let mut letters = Letters::default();
        for word in pages
            .iter()
            .flat_map(|page| &page.lines)
            .flat_map(|line| &line.words)
        {
            letters.add_text(&word.text);
        }
        letters
    }

    pub fn difference_from(&self, other: &Letters) -> String {
        let letters_with_another_count: Vec<String> = self
            .counts
            .keys()
            .chain(other.counts.keys())
            .collect::<std::collections::BTreeSet<_>>()
            .into_iter()
            .filter_map(|letter| {
                let count = self.count_of(*letter);
                let other_count = other.count_of(*letter);
                (count != other_count).then(|| format!("{letter} {count}/{other_count}"))
            })
            .collect();
        letters_with_another_count.join(", ")
    }

    fn count_of(&self, letter: char) -> usize {
        self.counts.get(&letter).copied().unwrap_or(0)
    }

    fn add_text(&mut self, text: &str) {
        for letter in text.chars().filter(|character| character.is_alphabetic()) {
            *self.counts.entry(letter).or_default() += 1;
        }
    }

    fn add_inlines(&mut self, inlines: &[Inline]) {
        for inline in inlines {
            match inline {
                Inline::Text(span) | Inline::AddedText(span) => self.add_text(&span.text),
                Inline::Picture(picture) => self.add_shown_description(picture),
                Inline::Floated(block) => self.add_blocks(slice::from_ref(block)),
                Inline::Marker(marker) => self.add_marker(marker),
                Inline::EmptyBlock(_)
                | Inline::LineBreak
                | Inline::RunStart(_)
                | Inline::RunEnd(_) => {}
            }
        }
    }

    fn add_marker(&mut self, marker: &Marker) {
        match marker {
            Marker::Text(span) => self.add_text(&span.text),
            Marker::Picture(_) => {}
        }
    }

    fn add_shown_description(&mut self, picture: &Picture) {
        if let Shown::Words(words) = picture.shown() {
            self.add_text(words);
        }
    }

    fn add_blocks(&mut self, blocks: &[Block]) {
        for block in blocks {
            match &block.inside {
                Inside::Blocks(blocks) => self.add_blocks(blocks),
                Inside::Lines(inlines) => self.add_inlines(inlines),
                Inside::ListItem(item) => {
                    if let Some(marker) = &item.outside_marker {
                        self.add_marker(marker);
                    }
                    self.add_blocks(&item.blocks);
                }
                Inside::Table(table) => {
                    for cell in table.rows().flat_map(|row| &row.cells) {
                        self.add_blocks(&cell.blocks);
                    }
                }
                Inside::Picture(picture) => self.add_shown_description(picture),
            }
        }
    }
}

#[cfg(test)]
mod tests;
