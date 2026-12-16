use crate::{ChapterIndex, CharacterCount, Place};

#[test]
fn places_order_by_chapter_and_then_by_characters() {
    let place = |chapter, characters| Place {
        chapter: ChapterIndex(chapter),
        characters_from_chapter_start: CharacterCount(characters),
    };
    assert!(place(0, 900) < place(1, 0));
    assert!(place(1, 3) < place(1, 4));
}
