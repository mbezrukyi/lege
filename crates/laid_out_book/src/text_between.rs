use std::ops::Range;
use std::sync::Arc;

use content::{Chapter, ChapterIndex, CharacterCount, Place};

const BREAK_BETWEEN_BLOCKS: &str = "\n";

pub(crate) struct ChapterContent {
    pub(crate) chapter: ChapterIndex,
    pub(crate) content: Arc<Chapter>,
}

pub(crate) fn text_between(places: &Range<Place>, contents: &[ChapterContent]) -> String {
    let block_texts: Vec<String> = contents
        .iter()
        .flat_map(|chapter_content| {
            let first = if chapter_content.chapter == places.start.chapter {
                places.start.distance_from_chapter_start
            } else {
                CharacterCount(0)
            };
            let after_last = if chapter_content.chapter == places.end.chapter {
                places.end.distance_from_chapter_start
            } else {
                CharacterCount(usize::MAX)
            };
            chapter_content
                .content
                .block_texts()
                .into_iter()
                .map(move |block| {
                    let first_in_block = first.max(block.start);
                    block
                        .text
                        .chars()
                        .skip(first_in_block.0 - block.start.0)
                        .take(after_last.0.saturating_sub(first_in_block.0))
                        .collect::<String>()
                })
        })
        .filter(|text| !text.is_empty())
        .collect();
    block_texts.join(BREAK_BETWEEN_BLOCKS)
}
