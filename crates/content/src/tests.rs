use crate::{
    Block, BlockStyle, Chapter, ChapterIndex, CharacterCount, Description, Inline, Inside,
    LanguageTag, Length, Picture, PictureFile, PictureHref, PictureSize, PictureStyle, Pixels,
    Place, RowGroup, Size, Span, Table, TableCell, TableRow, TextSide,
};

const SIGN_SIZE: PictureSize = PictureSize {
    width: 9,
    height: 12,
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
        decorated_run: None,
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
                    description: Description::Empty,
                    style: PictureStyle::default(),
                    link: None,
                    decorated_run: None,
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
        .map(|block_text| (block_text.start.0, block_text.searched()))
        .collect();
    assert_eq!(texts, [(0, "Rope".to_string()), (4, "Sail".to_string())]);
    assert_eq!(chapter.length(), CharacterCount(8));
}

fn picture(description: Description) -> Picture {
    Picture {
        file: Some(PictureFile {
            href: PictureHref("sign.png".to_string()),
            size: SIGN_SIZE,
        }),
        description,
        style: PictureStyle::default(),
        link: None,
        decorated_run: None,
    }
}

fn words(words: &str) -> Description {
    Description::Words(words.to_string())
}

fn missing_picture(description: Description, style: PictureStyle) -> Picture {
    Picture {
        file: None,
        description,
        style,
        link: None,
        decorated_run: None,
    }
}

fn whole_copy(chapter: &Chapter) -> Vec<String> {
    let whole = CharacterCount(0)..chapter.length();
    chapter
        .block_texts()
        .iter()
        .map(|block_text| block_text.copied(&whole))
        .collect()
}

#[test]
fn picture_is_one_character_that_search_holds_as_object_replacement_character() {
    let chapter = Chapter {
        blocks: vec![lines(vec![
            text("a"),
            Inline::Picture(Box::new(picture(Description::Empty))),
            text("b"),
        ])],
        ..Chapter::default()
    };
    assert_eq!(chapter.length(), CharacterCount(3));
    let searched: Vec<String> = chapter
        .block_texts()
        .iter()
        .map(|block_text| block_text.searched())
        .collect();
    assert_eq!(searched, ["a\u{fffc}b"]);
}

#[test]
fn copy_holds_nothing_for_picture_with_no_description() {
    for description in [Description::Empty, Description::Absent] {
        let chapter = Chapter {
            blocks: vec![lines(vec![
                text("a"),
                Inline::Picture(Box::new(picture(description))),
                text("b"),
            ])],
            ..Chapter::default()
        };
        assert_eq!(whole_copy(&chapter), ["ab"]);
    }
}

#[test]
fn copy_holds_picture_description_where_picture_stands() {
    let chapter = Chapter {
        blocks: vec![lines(vec![
            text("maintained through "),
            Inline::Picture(Box::new(picture(words("terra over terror")))),
            text(", a reality"),
        ])],
        ..Chapter::default()
    };
    assert_eq!(
        whole_copy(&chapter),
        ["maintained through terra over terror, a reality"]
    );
}

#[test]
fn copy_holds_picture_only_when_its_character_is_copied() {
    let chapter = Chapter {
        blocks: vec![lines(vec![
            text("ab"),
            Inline::Picture(Box::new(picture(words("or")))),
            text("cd"),
        ])],
        ..Chapter::default()
    };
    let block_text = &chapter.block_texts()[0];
    let copy_of = |characters: std::ops::Range<usize>| {
        block_text.copied(&(CharacterCount(characters.start)..CharacterCount(characters.end)))
    };
    assert_eq!(copy_of(1..2), "b");
    assert_eq!(copy_of(1..3), "bor");
    assert_eq!(copy_of(3..5), "cd");
}

#[test]
fn picture_that_book_makes_block_gives_its_own_block_text() {
    let chapter = Chapter {
        blocks: vec![
            lines(vec![text("Rope")]),
            Block {
                style: BlockStyle::default(),
                inside: Inside::Picture(picture(words("A coil of rope"))),
            },
            lines(vec![text("Sail")]),
        ],
        ..Chapter::default()
    };
    assert_eq!(whole_copy(&chapter), ["Rope", "A coil of rope", "Sail"]);
    let starts: Vec<usize> = chapter
        .block_texts()
        .iter()
        .map(|block_text| block_text.start.0)
        .collect();
    assert_eq!(starts, [0, 4, 5]);
}

#[test]
fn each_block_in_table_cell_gives_its_own_block_text() {
    let cell = |blocks: Vec<Block>| TableCell {
        blocks,
        ..TableCell::default()
    };
    let one_row_group = |cells: Vec<TableCell>| RowGroup {
        rows: vec![TableRow {
            cells,
            ..TableRow::default()
        }],
        ..RowGroup::default()
    };
    let picture_block = Block {
        style: BlockStyle::default(),
        inside: Inside::Picture(picture(words("A coil of rope"))),
    };
    let chapter = Chapter {
        blocks: vec![Block {
            style: BlockStyle::default(),
            inside: Inside::Table(Table {
                head: Some(one_row_group(vec![
                    cell(vec![lines(vec![text("Rope")]), lines(vec![text("Sail")])]),
                    cell(vec![picture_block]),
                ])),
                bodies: vec![
                    one_row_group(vec![cell(vec![lines(vec![text("Quay")])])]),
                    one_row_group(vec![cell(vec![lines(vec![text("Pier")])])]),
                ],
                foot: Some(one_row_group(vec![cell(vec![lines(vec![text("Lamp")])])])),
                ..Table::default()
            }),
        }],
        ..Chapter::default()
    };
    assert_eq!(
        whole_copy(&chapter),
        ["Rope", "Sail", "A coil of rope", "Quay", "Pier", "Lamp"]
    );
    let starts: Vec<usize> = chapter
        .block_texts()
        .iter()
        .map(|block_text| block_text.start.0)
        .collect();
    assert_eq!(starts, [0, 4, 8, 9, 13, 17]);
    assert_eq!(chapter.length(), CharacterCount(21));
}

#[test]
fn missing_picture_description_is_ordinary_text_for_search_and_copy() {
    let chapter = Chapter {
        blocks: vec![lines(vec![
            text("a"),
            Inline::Picture(Box::new(missing_picture(
                words("xor"),
                PictureStyle::default(),
            ))),
            text("b"),
        ])],
        ..Chapter::default()
    };
    assert_eq!(chapter.length(), CharacterCount(5));
    let block_text = &chapter.block_texts()[0];
    assert_eq!(block_text.searched(), "axorb");
    assert_eq!(whole_copy(&chapter), ["axorb"]);
}

#[test]
fn frame_and_rectangle_are_one_character_and_empty_space_is_none() {
    let both_sides = PictureStyle {
        width: Length::Pixels(Pixels(40.0)),
        height: Length::Pixels(Pixels(20.0)),
        ..PictureStyle::default()
    };
    let width_alone = PictureStyle {
        width: Length::Pixels(Pixels(40.0)),
        ..PictureStyle::default()
    };
    let cases = [
        (
            missing_picture(Description::Empty, both_sides),
            "a\u{fffc}b",
        ),
        (
            missing_picture(Description::Absent, both_sides),
            "a\u{fffc}b",
        ),
        (
            missing_picture(Description::Absent, width_alone),
            "a\u{fffc}b",
        ),
        (
            missing_picture(Description::Absent, PictureStyle::default()),
            "a\u{fffc}b",
        ),
        (missing_picture(Description::Empty, width_alone), "ab"),
        (
            missing_picture(Description::Empty, PictureStyle::default()),
            "ab",
        ),
    ];
    for (missing, searched) in cases {
        let chapter = Chapter {
            blocks: vec![lines(vec![
                text("a"),
                Inline::Picture(Box::new(missing.clone())),
                text("b"),
            ])],
            ..Chapter::default()
        };
        assert_eq!(chapter.block_texts()[0].searched(), searched, "{missing:?}");
        assert_eq!(whole_copy(&chapter), ["ab"], "{missing:?}");
    }
}

fn added(text: &str) -> Inline {
    Inline::AddedText(Span {
        text: text.to_string(),
        is_italic: false,
        is_bold: false,
        is_monospace: false,
        size: Size::TEXT_SIZE,
        link: None,
        decorated_run: None,
    })
}

#[test]
fn text_holds_no_added_text() {
    let chapter = Chapter {
        blocks: vec![lines(vec![
            added("("),
            text("aside"),
            added(")"),
            text(" more"),
        ])],
        ..Chapter::default()
    };
    let whole_text = "aside more";
    assert_eq!(chapter.length(), CharacterCount(whole_text.len()));
    let texts = chapter.block_texts();
    assert_eq!(texts.len(), 1);
    assert_eq!(texts[0].searched(), whole_text);
    let every_character = CharacterCount(0)..CharacterCount(whole_text.len());
    assert_eq!(texts[0].copied(&every_character), whole_text);
}

fn floated(inside: Inside) -> Inline {
    Inline::Floated(Box::new(Block {
        style: BlockStyle {
            floated_at: Some(TextSide::Left),
            ..BlockStyle::default()
        },
        inside,
    }))
}

fn drawn_letter() -> Picture {
    picture(words("W"))
}

#[test]
fn picture_floated_in_paragraph_is_one_character_in_its_text() {
    for letter in [
        Inside::Picture(drawn_letter()),
        Inside::Lines(vec![Inline::Picture(Box::new(drawn_letter()))]),
    ] {
        let chapter = Chapter {
            blocks: vec![lines(vec![floated(letter), text("hen I showed up")])],
            ..Chapter::default()
        };
        assert_eq!(chapter.length(), CharacterCount(16));
        assert_eq!(whole_copy(&chapter), ["When I showed up"]);
        assert_eq!(
            chapter.block_texts()[0].searched(),
            "\u{fffc}hen I showed up"
        );
    }
}

#[test]
fn blocks_floated_in_paragraph_keep_their_own_texts() {
    let figure = Inside::Blocks(vec![
        Block {
            style: BlockStyle::default(),
            inside: Inside::Picture(picture(words("A gull"))),
        },
        lines(vec![text("Figure 1")]),
    ]);
    let chapter = Chapter {
        blocks: vec![lines(vec![text("Before "), floated(figure), text("after")])],
        ..Chapter::default()
    };
    let texts: Vec<(usize, String)> = chapter
        .block_texts()
        .into_iter()
        .map(|block_text| (block_text.start.0, block_text.searched()))
        .collect();
    assert_eq!(
        texts,
        [
            (0, "Before ".to_string()),
            (7, "\u{fffc}".to_string()),
            (8, "Figure 1".to_string()),
            (16, "after".to_string()),
        ]
    );
    assert_eq!(chapter.length(), CharacterCount(21));
    assert_eq!(
        whole_copy(&chapter),
        ["Before ", "A gull", "Figure 1", "after"]
    );
}

#[test]
fn letter_floated_in_paragraph_belongs_to_its_text() {
    let letter = floated(Inside::Lines(vec![text("C")]));
    let chapter = Chapter {
        blocks: vec![lines(vec![letter, text("all me Ishmael.")])],
        ..Chapter::default()
    };
    assert_eq!(chapter.length(), CharacterCount(16));
    assert_eq!(whole_copy(&chapter), ["Call me Ishmael."]);
    assert_eq!(chapter.block_texts()[0].searched(), "Call me Ishmael.");
}

#[test]
fn box_with_no_words_floated_in_paragraph_leaves_its_text_whole() {
    let icon = floated(Inside::Blocks(Vec::new()));
    let chapter = Chapter {
        blocks: vec![lines(vec![text("Watch "), icon, text("the sea")])],
        ..Chapter::default()
    };
    assert_eq!(whole_copy(&chapter), ["Watch the sea"]);
}

#[test]
fn space_between_floated_blocks_is_no_text() {
    let note = |words: &str| floated(Inside::Blocks(vec![lines(vec![text(words)])]));
    let chapter = Chapter {
        blocks: vec![lines(vec![note("Lamp"), text(" "), note("Sea")])],
        ..Chapter::default()
    };
    assert_eq!(whole_copy(&chapter), ["Lamp", "Sea"]);
}

#[test]
fn language_is_first_tag_part_in_lower_case() {
    let language_of = |tag: &str| LanguageTag(tag.to_string()).language();
    assert_eq!(language_of("nl-BE"), "nl");
    assert_eq!(language_of("EN_us"), "en");
    assert_eq!(language_of("de"), "de");
}
