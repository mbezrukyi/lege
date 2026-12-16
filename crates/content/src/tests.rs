use crate::{Block, Chapter, ChapterIndex, CharacterCount, Picture, Place};

#[test]
fn places_order_by_chapter_and_then_by_characters() {
    let place = |chapter, characters| Place {
        chapter: ChapterIndex(chapter),
        characters_from_chapter_start: CharacterCount(characters),
    };
    assert!(place(0, 900) < place(1, 0));
    assert!(place(1, 3) < place(1, 4));
}

#[test]
fn a_chapter_with_nothing_to_read_has_no_length() {
    let chapter = Chapter {
        blocks: vec![
            Block::Picture(Picture {
                file: None,
                description: None,
            }),
            Block::BlankLine,
            Block::PageBreak,
        ],
        ..Chapter::default()
    };
    assert_eq!(chapter.length(), CharacterCount(0));
}
