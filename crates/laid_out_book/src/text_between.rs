use std::ops::Range;
use std::sync::Arc;

use content::{Chapter, ChapterIndex, CharacterCount, Place};

const BREAK_BETWEEN_BLOCKS: &str = "\n";

pub(crate) struct ContentOfAChapter {
    pub(crate) chapter: ChapterIndex,
    pub(crate) content: Arc<Chapter>,
}

pub(crate) fn text_between(places: &Range<Place>, contents: &[ContentOfAChapter]) -> String {
    let texts_of_the_blocks: Vec<String> = contents
        .iter()
        .flat_map(|of_a_chapter| {
            let first = if of_a_chapter.chapter == places.start.chapter {
                places.start.characters_from_chapter_start
            } else {
                CharacterCount(0)
            };
            let after_the_last = if of_a_chapter.chapter == places.end.chapter {
                places.end.characters_from_chapter_start
            } else {
                CharacterCount(usize::MAX)
            };
            of_a_chapter
                .content
                .block_texts()
                .into_iter()
                .map(move |block| {
                    let first_in_the_block = first.max(block.start);
                    block
                        .text
                        .chars()
                        .skip(first_in_the_block.0 - block.start.0)
                        .take(after_the_last.0.saturating_sub(first_in_the_block.0))
                        .collect::<String>()
                })
        })
        .filter(|text| !text.is_empty())
        .collect();
    texts_of_the_blocks.join(BREAK_BETWEEN_BLOCKS)
}
