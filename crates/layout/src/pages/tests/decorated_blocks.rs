use content::TextSide::Left;
use content::{Block, BlockStyle, Border, BorderStyle, Break, Decoration, Length, Sides, Size};

use super::floated_pictures::{floated_block, floating};
use super::{
    COLUMN, COLUMN_LEFT, DIMENSIONS, TALL_WINDOW, above_and_below, centred_picture, empty_block,
    english, first_row_top, holding, lines_with, plain, px, table_of, text,
};
use crate::pages::{Page, Side, lay_out};
use crate::{FixedWidthMeasurer, Pixels};

const SOLID: Border = Border {
    width: Size::Pixels(Pixels(2.0)),
    style: BorderStyle::Solid,
};
pub(super) const FRAME: Decoration = Decoration {
    border: Sides {
        top: SOLID,
        right: SOLID,
        bottom: SOLID,
        left: SOLID,
    },
    has_ground: false,
    painted_pictures: None,
};
pub(super) const GROUND: Decoration = Decoration {
    border: Sides {
        top: Border::NONE,
        right: Border::NONE,
        bottom: Border::NONE,
        left: Border::NONE,
    },
    has_ground: true,
    painted_pictures: None,
};

pub(super) fn drawn_on(page: &Page) -> Vec<String> {
    let area = |left: Pixels, top: Pixels, width: Pixels, height: Pixels| {
        format!(
            "{},{} {}x{}",
            (left - COLUMN_LEFT).0,
            top.0 - first_row_top(),
            width.0,
            height.0
        )
    };
    let mut drawn = Vec::new();
    for line in &page.lines {
        for picture in &line.pictures {
            let area = area(picture.left, picture.top, picture.width, picture.height);
            drawn.push(format!("{area} picture"));
        }
        if let Some(word) = line.words.first() {
            let words: Vec<&str> = line.words.iter().map(|word| word.text.as_str()).collect();
            let place = area(word.left, line.top, Pixels::ZERO, line.height);
            drawn.push(format!("{place} {}", words.join(" ")));
        }
    }
    for (ground, _) in page.drawn_grounds() {
        let area = area(ground.left, ground.top, ground.width, ground.height);
        drawn.push(format!("{area} ground"));
    }
    for (border, _) in page.drawn_borders() {
        let area = area(border.left, border.top, border.width, border.height);
        let side = match border.side {
            Side::Top => "top",
            Side::Right => "right",
            Side::Bottom => "bottom",
            Side::Left => "left",
        };
        drawn.push(format!("{area} {side}"));
    }
    drawn
}

fn drawn(blocks: Vec<Block>) -> Vec<String> {
    let pages = lay_out(&english(blocks), COLUMN, &TALL_WINDOW, &FixedWidthMeasurer);
    assert_eq!(pages.len(), 1);
    drawn_on(&pages[0])
}

fn drawn_on_pages(blocks: Vec<Block>) -> Vec<String> {
    lay_out(&english(blocks), COLUMN, &DIMENSIONS, &FixedWidthMeasurer)
        .iter()
        .enumerate()
        .flat_map(|(index, page)| [vec![format!("page {index}")], drawn_on(page)].concat())
        .collect()
}

fn decorated(decoration: Decoration) -> BlockStyle {
    BlockStyle {
        decoration,
        ..BlockStyle::default()
    }
}

fn padded(decoration: Decoration, padding: f32) -> BlockStyle {
    BlockStyle {
        padding: Sides::all(px(padding)),
        ..decorated(decoration)
    }
}

fn tide(style: BlockStyle) -> Block {
    lines_with(style, vec![text("Tide")])
}

fn tide_with_margins() -> Block {
    tide(BlockStyle {
        margin: above_and_below(px(10.0)),
        ..BlockStyle::default()
    })
}

fn half_wide_frame(margin: Sides<Length>) -> Block {
    tide(BlockStyle {
        width: Length::Percent(0.5),
        margin,
        ..padded(FRAME, 5.0)
    })
}

fn lines_then(count: usize, block: Block) -> Vec<Block> {
    let mut blocks = numbered_lines(count);
    blocks.push(block);
    blocks
}

fn numbered_lines(count: usize) -> Vec<Block> {
    (1..=count).map(|line| plain(&line.to_string())).collect()
}

#[test]
fn frame_takes_room_around_its_words() {
    assert_eq!(
        drawn(vec![
            plain("Before"),
            tide(padded(FRAME, 5.0)),
            plain("After")
        ]),
        [
            "0,0 0x20 Before",
            "7,27 0x20 Tide",
            "0,54 0x20 After",
            "0,20 150x2 top",
            "0,52 150x2 bottom",
            "0,20 2x34 left",
            "148,20 2x34 right"
        ]
    );
}

#[test]
fn margins_inside_ground_go_through_it() {
    let ground = holding(decorated(GROUND), vec![tide_with_margins()]);
    assert_eq!(
        drawn(vec![plain("Before"), ground, plain("After")]),
        [
            "0,0 0x20 Before",
            "0,30 0x20 Tide",
            "0,60 0x20 After",
            "0,30 150x20 ground"
        ]
    );
}

#[test]
fn margins_inside_frame_stay_in_it() {
    let frame = holding(decorated(FRAME), vec![tide_with_margins()]);
    assert_eq!(
        drawn(vec![frame, plain("After")]),
        [
            "2,12 0x20 Tide",
            "0,44 0x20 After",
            "0,0 150x2 top",
            "0,42 150x2 bottom",
            "0,0 2x44 left",
            "148,0 2x44 right"
        ]
    );
}

#[test]
fn frame_takes_its_width() {
    assert_eq!(
        drawn(vec![half_wide_frame(Sides::all(Length::ZERO))]),
        [
            "7,7 0x20 Tide",
            "0,0 89x2 top",
            "0,32 89x2 bottom",
            "0,0 2x34 left",
            "87,0 2x34 right"
        ]
    );
}

#[test]
fn frame_with_width_stands_where_its_margins_put_it() {
    let centred = half_wide_frame(Sides {
        left: Length::Auto,
        right: Length::Auto,
        ..Sides::all(Length::ZERO)
    });
    assert_eq!(
        drawn(vec![centred]),
        [
            "37.5,7 0x20 Tide",
            "30.5,0 89x2 top",
            "30.5,32 89x2 bottom",
            "30.5,0 2x34 left",
            "117.5,0 2x34 right"
        ]
    );
}

#[test]
fn block_that_shows_nothing_keeps_whole_room_whatever_its_width() {
    let style = BlockStyle {
        width: px(20.0),
        ..BlockStyle::default()
    };
    assert_eq!(
        drawn(vec![lines_with(style, vec![text("Tide goes out")])]),
        ["0,0 0x20 Tide goes out"]
    );
}

#[test]
fn empty_block_shows_ground_over_its_height() {
    let ground = Block {
        style: BlockStyle {
            height: px(30.0),
            ..decorated(GROUND)
        },
        ..empty_block(Length::Auto)
    };
    assert_eq!(
        drawn(vec![ground, plain("After")]),
        ["0,30 0x20 After", "0,0 150x30 ground"]
    );
}

#[test]
fn empty_block_with_no_height_shows_no_ground() {
    let ground = Block {
        style: decorated(GROUND),
        ..empty_block(Length::Auto)
    };
    assert_eq!(drawn(vec![ground, plain("After")]), ["0,0 0x20 After"]);
}

#[test]
fn frame_in_frame_stands_inside_its_padding() {
    assert_eq!(
        drawn(vec![holding(
            padded(FRAME, 5.0),
            vec![tide(padded(FRAME, 5.0))]
        )]),
        [
            "14,14 0x20 Tide",
            "7,7 136x2 top",
            "7,39 136x2 bottom",
            "7,7 2x34 left",
            "141,7 2x34 right",
            "0,0 150x2 top",
            "0,46 150x2 bottom",
            "0,0 2x48 left",
            "148,0 2x48 right"
        ]
    );
}

#[test]
fn floated_picture_in_frame_makes_it_no_higher() {
    let blocks = vec![floated_block(Left, 30, 30), plain("Tide")];
    assert_eq!(
        drawn(vec![holding(padded(FRAME, 5.0), blocks)]),
        [
            "7,7 30x30 picture",
            "37,7 0x20 Tide",
            "0,0 150x2 top",
            "0,32 150x2 bottom",
            "0,0 2x34 left",
            "148,0 2x34 right"
        ]
    );
}

#[test]
fn frame_goes_under_floated_picture_and_its_words_go_beside() {
    assert_eq!(
        drawn(vec![floated_block(Left, 30, 30), tide(padded(FRAME, 5.0))]),
        [
            "0,0 30x30 picture",
            "30,7 0x20 Tide",
            "0,0 150x2 top",
            "0,32 150x2 bottom",
            "0,0 2x34 left",
            "148,0 2x34 right"
        ]
    );
}

#[test]
fn floated_frame_is_as_wide_as_its_words() {
    let floated_frame = tide(BlockStyle {
        margin: Sides::all(px(4.0)),
        padding: Sides::all(px(5.0)),
        decoration: FRAME,
        ..floating(Left)
    });
    assert_eq!(
        drawn(vec![floated_frame, plain("Beside")]),
        [
            "11,11 0x20 Tide",
            "42,0 0x20 Beside",
            "4,4 34x2 top",
            "4,36 34x2 bottom",
            "4,4 2x34 left",
            "36,4 2x34 right"
        ]
    );
}

#[test]
fn frame_goes_around_picture() {
    let framed = Block {
        style: padded(FRAME, 5.0),
        ..centred_picture(30, 30)
    };
    assert_eq!(
        drawn(vec![framed, plain("After")]),
        [
            "7,7 30x30 picture",
            "0,44 0x20 After",
            "0,0 44x2 top",
            "0,42 44x2 bottom",
            "0,0 2x44 left",
            "42,0 2x44 right"
        ]
    );
}

#[test]
fn frame_goes_with_its_table_cell() {
    let cell = vec![tide(padded(FRAME, 5.0))];
    assert_eq!(
        drawn(vec![table_of(vec![vec![
            cell,
            vec![plain("a"), plain("b"), plain("c")]
        ]])]),
        [
            "17,20 0x20 Tide",
            "54,0 0x20 a",
            "54,20 0x20 b",
            "54,40 0x20 c",
            "10,13 34x2 top",
            "10,45 34x2 bottom",
            "10,13 2x34 left",
            "42,13 2x34 right"
        ]
    );
}

#[test]
fn frame_goes_to_next_page_with_its_first_line() {
    assert_eq!(
        drawn_on_pages(lines_then(7, tide(padded(FRAME, 5.0)))),
        [
            "page 0",
            "0,0 0x20 1",
            "0,20 0x20 2",
            "0,40 0x20 3",
            "0,60 0x20 4",
            "0,80 0x20 5",
            "0,100 0x20 6",
            "0,120 0x20 7",
            "page 1",
            "7,7 0x20 Tide",
            "0,0 150x2 top",
            "0,32 150x2 bottom",
            "0,0 2x34 left",
            "148,0 2x34 right"
        ]
    );
}

#[test]
fn frame_is_open_where_page_ends() {
    assert_eq!(
        drawn_on_pages(vec![holding(padded(FRAME, 4.0), numbered_lines(16))]),
        [
            "page 0",
            "6,6 0x20 1",
            "6,26 0x20 2",
            "6,46 0x20 3",
            "6,66 0x20 4",
            "6,86 0x20 5",
            "6,106 0x20 6",
            "6,126 0x20 7",
            "0,0 150x2 top",
            "0,0 2x160 left",
            "148,0 2x160 right",
            "page 1",
            "6,0 0x20 8",
            "6,20 0x20 9",
            "6,40 0x20 10",
            "6,60 0x20 11",
            "6,80 0x20 12",
            "6,100 0x20 13",
            "6,120 0x20 14",
            "6,140 0x20 15",
            "0,0 2x160 left",
            "148,0 2x160 right",
            "page 2",
            "6,0 0x20 16",
            "0,24 150x2 bottom",
            "0,0 2x26 left",
            "148,0 2x26 right"
        ]
    );
}

#[test]
fn last_line_goes_to_next_page_with_frame_bottom() {
    assert_eq!(
        drawn_on_pages(lines_then(
            4,
            holding(padded(FRAME, 9.0), numbered_lines(3))
        )),
        [
            "page 0",
            "0,0 0x20 1",
            "0,20 0x20 2",
            "0,40 0x20 3",
            "0,60 0x20 4",
            "11,91 0x20 1",
            "11,111 0x20 2",
            "0,80 150x2 top",
            "0,80 2x80 left",
            "148,80 2x80 right",
            "page 1",
            "11,0 0x20 3",
            "0,29 150x2 bottom",
            "0,0 2x31 left",
            "148,0 2x31 right"
        ]
    );
}

#[test]
fn ground_ends_before_page_break_inside_it() {
    let breaking = Block {
        style: BlockStyle {
            break_after: Break::Page,
            ..BlockStyle::default()
        },
        ..plain("b")
    };
    let ground = holding(padded(GROUND, 4.0), vec![plain("a"), breaking]);
    assert_eq!(
        drawn_on_pages(vec![ground, plain("After")]),
        [
            "page 0",
            "4,4 0x20 a",
            "4,24 0x20 b",
            "0,0 150x48 ground",
            "page 1",
            "0,0 0x20 After"
        ]
    );
}

#[test]
fn moved_page_moves_its_words_pictures_grounds_and_borders_together() {
    let style = BlockStyle {
        decoration: Decoration {
            has_ground: true,
            ..FRAME
        },
        ..BlockStyle::default()
    };
    let chapter = english(vec![
        lines_with(style, vec![text("The gulls walked along.")]),
        centred_picture(40, 30),
    ]);
    let page = lay_out(&chapter, COLUMN, &DIMENSIONS, &FixedWidthMeasurer).remove(0);
    let (right, down) = (Pixels(30.0), Pixels(-5.0));
    let moved = page.moved_by(right, down);
    let places_on = |page: &Page| -> Vec<(Pixels, Pixels)> {
        let lines = page.lines.iter().flat_map(|line| {
            let words = line.words.iter().map(|word| (word.left, line.top));
            let pictures = line
                .pictures
                .iter()
                .map(|picture| (picture.left, picture.top));
            words.chain(pictures)
        });
        let grounds = page
            .drawn_grounds()
            .map(|(ground, _)| (ground.left, ground.top));
        let borders = page
            .drawn_borders()
            .map(|(border, _)| (border.left, border.top));
        lines.chain(grounds).chain(borders).collect()
    };
    let expected: Vec<(Pixels, Pixels)> = places_on(&page)
        .into_iter()
        .map(|(left, top)| (left + right, top + down))
        .collect();
    assert_eq!(expected.len(), 4 + 1 + 1 + 4);
    assert_eq!(places_on(&moved), expected);
}

#[test]
fn small_drawing_shrinks_lengths_and_places_of_everything_drawn() {
    let style = BlockStyle {
        decoration: Decoration {
            has_ground: true,
            ..FRAME
        },
        ..BlockStyle::default()
    };
    let chapter = english(vec![
        lines_with(style, vec![text("The gulls walked along.")]),
        centred_picture(40, 30),
    ]);
    let page = lay_out(&chapter, COLUMN, &DIMENSIONS, &FixedWidthMeasurer).remove(0);
    let lengths_on = |page: &Page| -> Vec<Pixels> {
        let lines = page.lines.iter().flat_map(|line| {
            let words = line
                .words
                .iter()
                .flat_map(|word| [word.left, word.width, word.style.size]);
            let pictures = line
                .pictures
                .iter()
                .flat_map(|picture| [picture.left, picture.top, picture.width, picture.height]);
            [line.top, line.height, line.baseline]
                .into_iter()
                .chain(words)
                .chain(pictures)
        });
        let grounds = page
            .drawn_grounds()
            .flat_map(|(ground, _)| [ground.left, ground.top, ground.width, ground.height]);
        let borders = page
            .drawn_borders()
            .flat_map(|(border, _)| [border.left, border.top, border.width, border.height]);
        lines.chain(grounds).chain(borders).collect()
    };
    let halves: Vec<Pixels> = lengths_on(&page)
        .into_iter()
        .map(|length| length * 0.5)
        .collect();
    assert_eq!(lengths_on(&page.small_drawing(0.5)), halves);
}
