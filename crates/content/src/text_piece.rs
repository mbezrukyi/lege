use std::ops::Range;

use crate::{
    Block, BlockStyle, Break, BreakInside, Chapter, CharacterCount, Inline, Inside, Length,
    ListItem, Span,
};

struct TextPieceInWork {
    wanted: Range<CharacterCount>,
    characters: CharacterCount,
    has_letters: bool,
}

impl Chapter {
    pub fn text_piece(&self, wanted: Range<CharacterCount>) -> Option<Chapter> {
        let mut in_work = TextPieceInWork {
            wanted,
            characters: CharacterCount(0),
            has_letters: false,
        };
        let blocks = in_work.blocks_in(&self.blocks);
        in_work.has_letters.then(|| Chapter {
            language: self.language.clone(),
            blocks,
            anchors: Vec::new(),
            links: self.links.clone(),
            decorated_runs: self.decorated_runs.clone(),
            painted_pictures: self.painted_pictures.clone(),
            usual_code_typeface: self.usual_code_typeface,
        })
    }
}

impl TextPieceInWork {
    fn blocks_in(&mut self, blocks: &[Block]) -> Vec<Block> {
        blocks
            .iter()
            .filter_map(|block| self.part_of_block(block))
            .collect()
    }

    fn part_of_block(&mut self, block: &Block) -> Option<Block> {
        let start = self.characters;
        if start >= self.wanted.end {
            return None;
        }
        let end = start + block.length();
        if end <= self.wanted.start {
            self.characters = end;
            return None;
        }
        let is_start_cut_off = start < self.wanted.start;
        let inside = match &block.inside {
            Inside::Blocks(blocks) => {
                let inside = self.blocks_in(blocks);
                if inside.is_empty() && !blocks.is_empty() {
                    return None;
                }
                Inside::Blocks(inside)
            }
            Inside::Table(table) => Inside::Blocks(
                table
                    .cells()
                    .flat_map(|cell| self.blocks_in(&cell.blocks))
                    .collect(),
            ),
            Inside::Lines(inlines) => Inside::Lines(self.part_of_inlines(inlines)),
            Inside::ListItem(item) => Inside::ListItem(ListItem {
                outside_marker: item.outside_marker.clone().filter(|_| !is_start_cut_off),
                blocks: self.blocks_in(&item.blocks),
            }),
            Inside::Picture(_) => {
                self.characters = end;
                return None;
            }
        };
        self.has_letters.then_some(Block {
            style: BlockStyle {
                text_indent: match is_start_cut_off {
                    true => Length::ZERO,
                    false => block.style.text_indent,
                },
                break_before: Break::Auto,
                break_after: Break::Auto,
                break_inside: BreakInside::Auto,
                ..block.style
            },
            inside,
        })
    }

    fn part_of_inlines(&mut self, inlines: &[Inline]) -> Vec<Inline> {
        let is_start_cut_off = self.characters < self.wanted.start;
        let mut part = Vec::new();
        for inline in inlines {
            let start = self.characters;
            let end = start + inline.length();
            self.characters = end;
            let is_wanted = match inline {
                Inline::RunStart(_) | Inline::RunEnd(_) => true,
                Inline::Text(span) => {
                    part.extend(self.part_of_span(span, start).map(Inline::Text));
                    continue;
                }
                _ if start >= self.wanted.end => false,
                _ if start == end => !is_start_cut_off || start > self.wanted.start,
                _ => start >= self.wanted.start,
            };
            if is_wanted {
                part.push(inline.clone());
            }
        }
        part
    }

    fn part_of_span(&mut self, span: &Span, start: CharacterCount) -> Option<Span> {
        let distance_to = |character: CharacterCount| character.0.saturating_sub(start.0);
        let first = distance_to(self.wanted.start);
        let end = distance_to(self.wanted.end);
        let text: String = span.text.chars().take(end).skip(first).collect();
        self.has_letters |= !text.trim().is_empty();
        (!text.is_empty()).then(|| Span {
            text,
            ..span.clone()
        })
    }
}

#[cfg(test)]
mod tests;
