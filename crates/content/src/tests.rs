use crate::{
    Block, BlockStyle, Chapter, ChapterIndex, CharacterCount, Inline, Inside, Picture,
    PictureStyle, Place, Size, Span,
};

#[test]
fn places_order_by_chapter_and_then_by_characters() {
    let place = |chapter, characters| Place {
        chapter: ChapterIndex(chapter),
        distance_from_chapter_start: CharacterCount(characters),
    };
    assert!(place(0, 900) < place(1, 0));
    assert!(place(1, 3) < place(1, 4));
}

fn lines(inlines: Vec<Inline>) -> Block {
    Block {
        style: BlockStyle::default(),
        inside: Inside::Lines(inlines),
    }
}

fn text(text: &str) -> Inline {
    Inline::Text(Span {
        text: text.to_string(),
        is_italic: false,
        is_bold: false,
        is_monospace: false,
        size: Size::TEXT_SIZE,
        link: None,
    })
}

#[test]
fn chapter_with_nothing_to_read_has_no_length() {
    let chapter = Chapter {
        blocks: vec![
            Block {
                style: BlockStyle::default(),
                inside: Inside::Picture(Picture {
                    file: None,
                    description: None,
                    style: PictureStyle::default(),
                }),
            },
            lines(vec![Inline::LineBreak]),
            Block::default(),
        ],
        ..Chapter::default()
    };
    assert_eq!(chapter.length(), CharacterCount(0));
}

#[test]
fn line_break_counts_nothing_and_ends_its_block_text() {
    let chapter = Chapter {
        blocks: vec![lines(vec![text("Rope"), Inline::LineBreak, text("Sail")])],
        ..Chapter::default()
    };
    let texts: Vec<(usize, String)> = chapter
        .block_texts()
        .into_iter()
        .map(|block_text| (block_text.start.0, block_text.text))
        .collect();
    assert_eq!(texts, [(0, "Rope".to_string()), (4, "Sail".to_string())]);
    assert_eq!(chapter.length(), CharacterCount(8));
}
