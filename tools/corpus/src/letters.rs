use std::collections::BTreeMap;

use content::{Block, Chapter, Span};
use layout::pages::Page;

#[derive(Debug, Default, PartialEq, Eq)]
pub struct Letters {
    count_of_each: BTreeMap<char, usize>,
}

impl Letters {
    pub fn of_content(chapter: &Chapter) -> Letters {
        let mut letters = Letters::default();
        letters.add_blocks(&chapter.blocks);
        letters
    }

    pub fn of_pages(pages: &[Page]) -> Letters {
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
            .count_of_each
            .keys()
            .chain(other.count_of_each.keys())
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
        self.count_of_each.get(&letter).copied().unwrap_or(0)
    }

    fn add_text(&mut self, text: &str) {
        for letter in text.chars().filter(|character| character.is_alphabetic()) {
            *self.count_of_each.entry(letter).or_default() += 1;
        }
    }

    fn add_spans(&mut self, spans: &[Span]) {
        for span in spans {
            self.add_text(&span.text);
        }
    }

    fn add_blocks(&mut self, blocks: &[Block]) {
        for block in blocks {
            match block {
                Block::Heading(heading) => self.add_spans(&heading.spans),
                Block::Paragraph(paragraph) => self.add_spans(&paragraph.spans),
                Block::BlockQuote(block_quote) => self.add_blocks(&block_quote.blocks),
                Block::List(list) => {
                    for item in &list.items {
                        self.add_blocks(&item.blocks);
                    }
                }
                Block::CodeBlock(code_block) => self.add_text(&code_block.text),
                Block::Table(table) => {
                    for cell in table.rows.iter().flat_map(|row| &row.cells) {
                        self.add_spans(&cell.spans);
                    }
                }
                Block::Picture(picture) => {
                    if picture.file.is_none()
                        && let Some(description) = &picture.description
                    {
                        self.add_text(description);
                    }
                }
                Block::BlankLine | Block::HorizontalRule | Block::PageBreak => {}
            }
        }
    }
}

#[cfg(test)]
mod tests;
