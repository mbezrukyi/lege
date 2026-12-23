use crate::{
    Block, Chapter, Description, Font, Inline, Inside, LineHeight, ListItem, Picture, PictureFile,
    PictureHref, PictureSize, PictureStyle, RowGroup, Span, Table, TableCell, TableRow,
};

fn picture(name: &str) -> Picture {
    Picture {
        file: Some(PictureFile {
            href: PictureHref(name.to_string()),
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

fn block(inside: Inside) -> Block {
    Block {
        inside,
        ..Block::default()
    }
}

fn picture_in_line(name: &str) -> Inline {
    Inline::Picture(Box::new(picture(name)))
}

fn text(words: &str) -> Inline {
    Inline::Text(Span {
        line_height: LineHeight::Normal,
        text: words.to_string(),
        font: Font::default(),
        link: None,
        decorated_run: None,
    })
}

fn table_with(blocks: Vec<Block>) -> Table {
    let cell = TableCell {
        blocks,
        ..TableCell::default()
    };
    Table {
        bodies: vec![RowGroup {
            rows: vec![TableRow {
                cells: vec![cell],
                ..TableRow::default()
            }],
            ..RowGroup::default()
        }],
        ..Table::default()
    }
}

#[test]
fn chapter_gives_every_picture_file_with_its_place() {
    let floated = Inline::Floated(Box::new(block(Inside::Picture(picture("floated")))));
    let without_file = Picture {
        file: None,
        description: Description::Words("lamp".to_string()),
        ..picture("missing")
    };
    let chapter = Chapter {
        blocks: vec![
            block(Inside::Lines(vec![
                text("tide"),
                picture_in_line("in line"),
                floated,
                text("rope"),
            ])),
            block(Inside::Picture(without_file)),
            block(Inside::Blocks(vec![block(Inside::Picture(picture(
                "in box",
            )))])),
            block(Inside::ListItem(ListItem {
                outside_marker: None,
                blocks: vec![block(Inside::Picture(picture("in item")))],
            })),
            block(Inside::Table(table_with(vec![block(Inside::Lines(vec![
                picture_in_line("in cell"),
            ]))]))),
        ],
        ..Chapter::default()
    };
    let pictures: Vec<(usize, &str)> = chapter
        .pictures()
        .iter()
        .map(|picture| {
            (
                picture.distance_from_chapter_start.0,
                picture.file.href.0.as_str(),
            )
        })
        .collect();
    assert_eq!(
        pictures,
        [
            (4, "in line"),
            (5, "floated"),
            (14, "in box"),
            (15, "in item"),
            (16, "in cell"),
        ]
    );
}
