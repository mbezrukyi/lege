use crate::{
    Block, BlockStyle, Break, Chapter, CharacterCount, Description, Font, Inline, Inside,
    LanguageTag, Length, LineHeight, ListItem, Marker, Picture, PictureFile, PictureHref,
    PictureSize, PictureStyle, RowGroup, Span, Table, TableCell, TableRow, TextSizes,
};

fn span(text: &str) -> Span {
    Span {
        line_height: LineHeight::Normal,
        text: text.to_string(),
        font: Font::default(),
        link: None,
        decorated_run: None,
    }
}

fn text(text: &str) -> Inline {
    Inline::Text(span(text))
}

fn lines(inlines: Vec<Inline>) -> Block {
    Block {
        inside: Inside::Lines(inlines),
        ..Block::default()
    }
}

fn paragraph(words: &str) -> Block {
    lines(vec![text(words)])
}

fn picture() -> Picture {
    Picture {
        file: Some(PictureFile {
            href: PictureHref("lamp.png".to_string()),
            size: PictureSize {
                width: 10,
                height: 10,
            },
        }),
        description: Description::Absent,
        style: PictureStyle::default(),
        link: None,
        decorated_run: None,
    }
}

fn table(words_in_cells: &[&str]) -> Block {
    let row = TableRow {
        cells: words_in_cells
            .iter()
            .map(|words| TableCell {
                blocks: vec![paragraph(words)],
                ..TableCell::default()
            })
            .collect(),
        ..TableRow::default()
    };
    Block {
        inside: Inside::Table(Table {
            bodies: vec![RowGroup {
                rows: vec![row],
                ..RowGroup::default()
            }],
            ..Table::default()
        }),
        ..Block::default()
    }
}

fn chapter(blocks: Vec<Block>) -> Chapter {
    Chapter {
        blocks,
        ..Chapter::default()
    }
}

fn piece_blocks(blocks: Vec<Block>, start: usize, end: usize) -> Option<Vec<Block>> {
    let wanted = CharacterCount(start)..CharacterCount(end);
    chapter(blocks).text_piece(wanted).map(|piece| piece.blocks)
}

#[test]
fn piece_holds_wanted_characters_and_nothing_before_or_after_them() {
    let blocks = vec![paragraph("harbour"), paragraph("lamp"), paragraph("tide")];
    assert_eq!(
        piece_blocks(blocks.clone(), 7, 11),
        Some(vec![paragraph("lamp")])
    );
    assert_eq!(
        piece_blocks(blocks, 4, 13),
        Some(vec![paragraph("our"), paragraph("lamp"), paragraph("ti")])
    );
}

#[test]
fn piece_keeps_boxes_language_and_look_around_its_text() {
    let style = BlockStyle {
        text_indent: Length::TextSizes(TextSizes(1.5)),
        ..BlockStyle::default()
    };
    let indented = |words: &str| Block {
        style,
        ..paragraph(words)
    };
    let box_around = |blocks: Vec<Block>| Block {
        style,
        inside: Inside::Blocks(blocks),
    };
    let whole = Chapter {
        language: Some(LanguageTag("en".to_string())),
        ..chapter(vec![
            box_around(vec![paragraph("before")]),
            box_around(vec![paragraph("harbour"), indented("lamp")]),
        ])
    };
    let piece = whole
        .text_piece(CharacterCount(13)..CharacterCount(17))
        .unwrap();
    assert_eq!(piece.language, whole.language);
    let Inside::Blocks(inside) = &piece.blocks[0].inside else {
        panic!("the box around the text is gone");
    };
    assert_eq!(piece.blocks.len(), 1);
    assert_eq!(inside, &[indented("lamp")]);
}

#[test]
fn block_with_cut_off_start_goes_on_as_after_its_first_line() {
    let indented = Block {
        style: BlockStyle {
            text_indent: Length::TextSizes(TextSizes(1.5)),
            ..BlockStyle::default()
        },
        ..lines(vec![
            text("harbour"),
            Inline::LineBreak,
            text("lamp"),
            Inline::LineBreak,
            text("tide"),
        ])
    };
    assert_eq!(
        piece_blocks(vec![indented], 7, 15),
        Some(vec![lines(vec![
            text("lamp"),
            Inline::LineBreak,
            text("tide")
        ])])
    );
}

#[test]
fn list_item_keeps_its_marker_only_with_its_start() {
    let item = |marker: Option<Marker>, words: &str| Block {
        inside: Inside::ListItem(ListItem {
            outside_marker: marker,
            blocks: vec![paragraph(words)],
        }),
        ..Block::default()
    };
    let marker = || Some(Marker::Text(span("1.")));
    let blocks = vec![item(marker(), "harbour"), item(marker(), "lamp")];
    assert_eq!(
        piece_blocks(blocks, 4, 11),
        Some(vec![item(None, "our"), item(marker(), "lamp")])
    );
}

#[test]
fn piece_starts_at_first_letters_and_leaves_out_pictures_between_texts() {
    let picture_block = || Block {
        inside: Inside::Picture(picture()),
        ..Block::default()
    };
    let picture_in_line = || Inline::Picture(Box::new(picture()));
    let with_sign = || lines(vec![picture_in_line(), text("lamp")]);
    let blocks = vec![
        picture_block(),
        lines(vec![picture_in_line()]),
        Block::default(),
        paragraph("  "),
        with_sign(),
        picture_block(),
        paragraph("tide"),
    ];
    assert_eq!(
        piece_blocks(blocks, 0, 100),
        Some(vec![with_sign(), paragraph("tide")])
    );
}

#[test]
fn page_breaks_of_book_are_no_part_of_piece() {
    let broken = Block {
        style: BlockStyle {
            break_before: Break::Page,
            break_after: Break::Page,
            ..BlockStyle::default()
        },
        ..paragraph("harbour")
    };
    assert_eq!(
        piece_blocks(vec![broken], 0, 7),
        Some(vec![paragraph("harbour")])
    );
}

#[test]
fn chapter_with_no_letters_in_wanted_characters_gives_no_piece() {
    let blocks = vec![
        paragraph("harbour"),
        Block {
            inside: Inside::Picture(picture()),
            ..Block::default()
        },
    ];
    assert_eq!(piece_blocks(blocks, 7, 100), None);
    assert_eq!(piece_blocks(Vec::new(), 0, 100), None);
}

#[test]
fn text_of_table_stands_cell_after_cell() {
    let blocks = vec![table(&["harbour", "lamp", "tide"]), paragraph("rope")];
    let cells = |words: &[&str]| Block {
        inside: Inside::Blocks(words.iter().map(|words| paragraph(words)).collect()),
        ..Block::default()
    };
    assert_eq!(
        piece_blocks(blocks.clone(), 7, 17),
        Some(vec![cells(&["lamp", "tide"]), paragraph("ro")])
    );
    assert_eq!(piece_blocks(blocks, 15, 19), Some(vec![paragraph("rope")]));
}
