use content::{
    Block, BlockStyle, Chapter, DecoratedRun, DecoratedRunIndex, Decoration, Inline, Length,
    Picture, PictureStyle, Sides, Size, Span, TextDirection,
};

use super::decorated_blocks::{FRAME, GROUND, drawn_on};
use super::{COLUMN, TALL_WINDOW, english, lines_with, picture_of, px, span};
use crate::FixedWidthMeasurer;
use crate::pages::lay_out;

const OUTER: DecoratedRunIndex = DecoratedRunIndex(0);
const INNER: DecoratedRunIndex = DecoratedRunIndex(1);

fn run(decoration: Decoration, padding: f32, margin: f32) -> DecoratedRun {
    let at_left_and_right = |length: f32| Sides {
        left: px(length),
        right: px(length),
        ..Sides::all(Length::ZERO)
    };
    DecoratedRun {
        decoration,
        margin: at_left_and_right(margin),
        padding: at_left_and_right(padding),
        text_direction: TextDirection::LeftToRight,
        is_italic: false,
        is_bold: false,
        is_monospace: false,
        size: Size::TEXT_SIZE,
        outer: None,
    }
}

fn text_in(run: Option<DecoratedRunIndex>, text: &str) -> Inline {
    Inline::Text(Span {
        decorated_run: run,
        ..span(text)
    })
}

fn drawn(runs: Vec<DecoratedRun>, block: Block) -> Vec<String> {
    let chapter = Chapter {
        decorated_runs: runs,
        ..english(vec![block])
    };
    let pages = lay_out(&chapter, COLUMN, &TALL_WINDOW, &FixedWidthMeasurer);
    assert_eq!(pages.len(), 1);
    drawn_on(&pages[0])
}

fn drawn_in_line(runs: Vec<DecoratedRun>, inlines: Vec<Inline>) -> Vec<String> {
    drawn(runs, lines_with(BlockStyle::default(), inlines))
}

fn in_frame(text: &str) -> Inline {
    text_in(Some(OUTER), text)
}

fn beside(text: &str) -> Inline {
    text_in(None, text)
}

fn framed_picture(width: u32, height: u32) -> Inline {
    Inline::Picture(Box::new(Picture {
        style: PictureStyle {
            decoration: FRAME,
            padding: Sides::all(px(3.0)),
            margin: Sides::all(px(4.0)),
            ..PictureStyle::default()
        },
        ..picture_of(width, height)
    }))
}

#[test]
fn frame_goes_around_its_words_in_line() {
    assert_eq!(
        drawn_in_line(
            vec![run(FRAME, 3.0, 4.0)],
            vec![beside("At "), in_frame("low tide"), beside(", go")]
        ),
        [
            "0,0 0x20 At low tide , go",
            "19,3 50x2 top",
            "19,15 50x2 bottom",
            "19,3 2x14 left",
            "67,3 2x14 right"
        ]
    );
}

#[test]
fn frame_is_open_where_line_ends() {
    let words = in_frame("low tide the harbour empties at once");
    assert_eq!(
        drawn_in_line(
            vec![run(FRAME, 3.0, 4.0)],
            vec![beside("At "), words, beside(" go")]
        ),
        [
            "0,0 0x20 At low tide the harbour emp-",
            "0,20 0x20 ties at once go",
            "19,3 130x2 top",
            "19,15 130x2 bottom",
            "19,3 2x14 left",
            "0,23 65x2 top",
            "0,35 65x2 bottom",
            "63,23 2x14 right"
        ]
    );
}

#[test]
fn frame_goes_on_after_line_break() {
    assert_eq!(
        drawn_in_line(
            vec![run(FRAME, 3.0, 4.0)],
            vec![in_frame("low"), Inline::LineBreak, in_frame("tide")]
        ),
        [
            "9,0 0x20 low",
            "0,20 0x20 tide",
            "4,3 20x2 top",
            "4,15 20x2 bottom",
            "4,3 2x14 left",
            "0,23 25x2 top",
            "0,35 25x2 bottom",
            "23,23 2x14 right"
        ]
    );
}

#[test]
fn frame_stands_in_ground_around_it() {
    let inner = DecoratedRun {
        outer: Some(OUTER),
        ..run(FRAME, 1.0, 0.0)
    };
    let inlines = vec![
        in_frame("low "),
        text_in(Some(INNER), "tide"),
        beside(" go"),
    ];
    assert_eq!(
        drawn_in_line(vec![run(GROUND, 3.0, 0.0), inner], inlines),
        [
            "3,0 0x20 low tide go",
            "0,5 52x10 ground",
            "23,3 26x2 top",
            "23,15 26x2 bottom",
            "23,3 2x14 left",
            "47,3 2x14 right"
        ]
    );
}

#[test]
fn space_at_ground_edge_stands_outside_it() {
    assert_eq!(
        drawn_in_line(
            vec![run(GROUND, 0.0, 0.0)],
            vec![beside("a"), in_frame(" low tide "), beside("go")]
        ),
        ["0,0 0x20 a low tide go", "10,5 40x10 ground"]
    );
}

#[test]
fn ground_with_no_words_shows_nothing() {
    assert_eq!(
        drawn_in_line(
            vec![run(GROUND, 9.0, 9.0)],
            vec![beside("a"), in_frame(" "), beside("go")]
        ),
        ["0,0 0x20 a go"]
    );
}

#[test]
fn ground_of_hebrew_words_keeps_its_left_and_right() {
    let ground = DecoratedRun {
        padding: Sides {
            left: px(3.0),
            right: px(9.0),
            ..Sides::all(Length::ZERO)
        },
        text_direction: TextDirection::RightToLeft,
        ..run(GROUND, 0.0, 0.0)
    };
    let words = in_frame("\u{5d0}\u{5d1} \u{5d2}");
    assert_eq!(
        drawn_in_line(vec![ground], vec![beside("At "), words, beside(" go")]),
        ["0,0 0x20 At ג אב go", "15,5 32x10 ground"]
    );
}

#[test]
fn frame_around_picture_makes_line_higher() {
    assert_eq!(
        drawn_in_line(
            Vec::new(),
            vec![beside("At "), framed_picture(30, 30), beside(" go")]
        ),
        [
            "24,9 30x30 picture",
            "0,0 0x55 At go",
            "19,4 40x2 top",
            "19,42 40x2 bottom",
            "19,4 2x40 left",
            "57,4 2x40 right"
        ]
    );
}

#[test]
fn wide_picture_shrinks_with_room_for_its_frame() {
    assert_eq!(
        drawn_in_line(Vec::new(), vec![framed_picture(300, 300)]),
        [
            "9,9 132x132 picture",
            "4,4 142x2 top",
            "4,144 142x2 bottom",
            "4,4 2x142 left",
            "144,4 2x142 right"
        ]
    );
}

#[test]
fn frame_around_link_with_picture_is_as_high_as_its_letters() {
    let picture = Inline::Picture(Box::new(Picture {
        decorated_run: Some(OUTER),
        ..picture_of(30, 30)
    }));
    assert_eq!(
        drawn_in_line(vec![run(FRAME, 0.0, 0.0)], vec![picture]),
        [
            "2,0 30x30 picture",
            "0,20 34x2 top",
            "0,32 34x2 bottom",
            "0,20 2x14 left",
            "32,20 2x14 right"
        ]
    );
}
