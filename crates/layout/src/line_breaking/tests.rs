mod text_direction;

use content::{
    CharacterCount, Description, Font, Inline, LanguageTag, LineHeight, Picture, PictureFile,
    PictureHref, PictureSize, PictureStyle, Span, TextDirection, TextDirectionSource, WhiteSpace,
};

use super::{LineBreaker, LineWidths, PictureRoom, Segment, segments_of};
use crate::content_width::ContentWidth;
use crate::decorated_runs::RunsAround;
use crate::hyphenation::Hyphenator;
use crate::line_box::Strut;
use crate::{FixedWidthMeasurer, LineSpacing, Pixels, TextStyle};

const SIZE: Pixels = Pixels(10.0);
const SPACE_WIDTH: Pixels = Pixels(5.0);
const WIDE_ROOM: PictureRoom = PictureRoom {
    block_line_height: LineHeight::Normal,
    widths: LineWidths {
        first: Pixels(1000.0),
        rest: Pixels(1000.0),
    },
    height: Pixels(1000.0),
    strut: NO_STRUT,
    percent_base: Some(Pixels(1000.0)),
    content_width: ContentWidth::Natural,
};
const NO_STRUT: Strut = Strut {
    above_baseline: Pixels::ZERO,
    below_baseline: Pixels::ZERO,
};
const LINE_SPACING: f32 = 1.5;
const WORD_JOINER: char = '\u{2060}';
const NON_BREAKING_SPACE: char = '\u{a0}';

fn span(text: &str, is_italic: bool) -> Inline {
    Inline::Text(Span {
        line_height: LineHeight::Normal,
        text: text.to_string(),
        font: Font {
            is_italic,
            ..Font::default()
        },
        link: None,
        decorated_run: None,
    })
}

fn plain(text: &str) -> Inline {
    span(text, false)
}

fn italic(text: &str) -> Inline {
    span(text, true)
}

fn sign(width: u32, height: u32) -> Inline {
    Inline::Picture(Box::new(Picture {
        file: Some(PictureFile {
            href: PictureHref(format!("{width}x{height}.png")),
            size: PictureSize { width, height },
        }),
        description: Description::Absent,
        style: PictureStyle::default(),
        link: None,
        decorated_run: None,
    }))
}

fn english() -> Hyphenator {
    Hyphenator::for_language(Some(&LanguageTag("en".to_string())))
}

fn no_language() -> Hyphenator {
    Hyphenator::for_language(None)
}

fn line_breaker(hyphenator: Hyphenator) -> LineBreaker<'static> {
    LineBreaker {
        measurer: &FixedWidthMeasurer,
        hyphenator,
        text_size: SIZE,
        line_spacing: LineSpacing::WhereBookSetsNone(LINE_SPACING),
        decorated_runs: &[],
    }
}

fn segment_of(inlines: &[Inline], text_direction: TextDirection) -> Segment {
    Segment {
        inlines: inlines.to_vec(),
        start: CharacterCount(0),
        ends_in_line_break: false,
        text_direction,
        runs_around: RunsAround::default(),
    }
}

fn lines_of(inlines: &[Inline], widths: LineWidths, hyphenator: Hyphenator) -> Vec<String> {
    lines_in_room(inlines, widths, hyphenator, WIDE_ROOM)
}

fn lines_in_room(
    inlines: &[Inline],
    widths: LineWidths,
    hyphenator: Hyphenator,
    picture_room: PictureRoom,
) -> Vec<String> {
    lines_with_white_space(
        inlines,
        widths,
        hyphenator,
        picture_room,
        WhiteSpace::Collapsed,
    )
}

fn lines_with_white_space(
    inlines: &[Inline],
    widths: LineWidths,
    hyphenator: Hyphenator,
    picture_room: PictureRoom,
    white_space: WhiteSpace,
) -> Vec<String> {
    let line_breaker = line_breaker(hyphenator);
    let segment = segment_of(inlines, TextDirection::LeftToRight);
    let words = line_breaker.words_of(
        &segment,
        TextStyle::reading(SIZE),
        picture_room,
        white_space,
    );
    line_breaker
        .break_into_lines(words.words, widths, SPACE_WIDTH, white_space)
        .into_iter()
        .map(|line| {
            let mut text = String::new();
            for (index, word) in line.words.iter().enumerate() {
                if index > 0 {
                    text.push_str(if word.space_before.is_some() {
                        " "
                    } else {
                        " | "
                    });
                }
                let pieces: Vec<String> = word
                    .pieces
                    .iter()
                    .map(|piece| match (&piece.picture, piece.style.is_italic) {
                        (Some(picture), _) => {
                            format!("[picture {}x{}]", piece.width.0, picture.height.0)
                        }
                        (None, true) => format!("_{}_", piece.text),
                        (None, false) => piece.text.clone(),
                    })
                    .collect();
                text.push_str(&format!("{}@{}", pieces.join(""), word.start.0));
            }
            let end = if line.is_last_in_block { " <end>" } else { "" };
            format!("{text}{end}")
        })
        .collect()
}

fn every_line(width: f32) -> LineWidths {
    LineWidths {
        first: Pixels(width),
        rest: Pixels(width),
    }
}

#[test]
fn word_that_does_not_fit_starts_next_line() {
    insta::assert_debug_snapshot!(lines_of(
        &[plain("one two three four five")],
        every_line(60.0),
        no_language()
    ));
}

#[test]
fn first_line_has_its_own_width() {
    insta::assert_debug_snapshot!(lines_of(
        &[plain("one two three four five")],
        LineWidths {
            first: Pixels(30.0),
            rest: Pixels(60.0),
        },
        no_language()
    ));
}

#[test]
fn spans_with_no_space_between_them_stay_one_word() {
    insta::assert_debug_snapshot!(lines_of(
        &[plain("an un"), italic("break"), plain("able word")],
        every_line(70.0),
        no_language()
    ));
}

#[test]
fn word_wider_than_column_gets_its_own_line() {
    insta::assert_debug_snapshot!(lines_of(
        &[plain("a extraordinarily b")],
        every_line(40.0),
        no_language()
    ));
}

#[test]
fn word_at_line_end_is_hyphenated_as_far_as_it_fits() {
    insta::assert_debug_snapshot!(lines_of(
        &[plain("the captain sailed extraordinarily far")],
        every_line(80.0),
        english()
    ));
}

#[test]
fn word_wider_than_column_is_hyphenated_over_several_lines() {
    insta::assert_debug_snapshot!(lines_of(
        &[plain("a extraordinarily b")],
        every_line(40.0),
        english()
    ));
}

#[test]
fn hyphenated_word_keeps_piece_styles() {
    insta::assert_debug_snapshot!(lines_of(
        &[plain("so extra"), italic("ordinarily"), plain(" far")],
        every_line(50.0),
        english()
    ));
}

#[test]
fn compound_breaks_after_its_own_hyphen_and_gets_no_second_one() {
    insta::assert_debug_snapshot!(lines_of(
        &[plain("the old sea-dog")],
        every_line(60.0),
        no_language()
    ));
}

#[test]
fn line_can_break_before_and_after_picture_with_no_space_added() {
    assert_eq!(
        lines_of(
            &[plain("(a"), sign(10, 12), plain("b), c")],
            every_line(200.0),
            no_language()
        ),
        ["(a@0 | [picture 10x12]@2 | b),@3 c@7 <end>"]
    );
}

#[test]
fn comma_after_picture_starts_next_line_when_it_does_not_fit() {
    assert_eq!(
        lines_of(
            &[plain("x "), sign(10, 12), plain(", y")],
            every_line(22.0),
            no_language()
        ),
        ["x@0 [picture 10x12]@2", ",@3 y@5 <end>"]
    );
}

#[test]
fn pictures_side_by_side_break_between_them() {
    assert_eq!(
        lines_of(
            &[sign(30, 10), sign(30, 10)],
            every_line(50.0),
            no_language()
        ),
        ["[picture 30x10]@0", "[picture 30x10]@1 <end>"]
    );
}

#[test]
fn word_joiner_holds_picture_to_letters_and_no_break_space_does_not() {
    assert_eq!(
        lines_of(
            &[
                plain(&format!("a{WORD_JOINER}")),
                sign(10, 12),
                plain(&format!("{NON_BREAKING_SPACE}b"))
            ],
            every_line(200.0),
            no_language()
        ),
        [format!(
            "a{WORD_JOINER}[picture 10x12]@0 | {NON_BREAKING_SPACE}b@3 <end>"
        )]
    );
}

#[test]
fn picture_larger_than_its_room_shrinks_to_it_and_keeps_its_shape() {
    let room = PictureRoom {
        widths: every_line(40.0),
        height: Pixels(100.0),
        percent_base: Some(Pixels(40.0)),
        ..WIDE_ROOM
    };
    assert_eq!(
        lines_in_room(
            &[plain("a "), sign(80, 20), plain(" b")],
            every_line(200.0),
            no_language(),
            room
        ),
        ["a@0 [picture 40x10]@2 b@4 <end>"]
    );
}

#[test]
fn picture_that_opens_block_shrinks_to_first_line_and_later_one_to_other_lines() {
    let widths = LineWidths {
        first: Pixels(30.0),
        rest: Pixels(40.0),
    };
    let room = PictureRoom {
        widths,
        height: Pixels(100.0),
        percent_base: Some(Pixels(40.0)),
        ..WIDE_ROOM
    };
    assert_eq!(
        lines_in_room(
            &[sign(80, 40), plain(" b "), sign(80, 40)],
            widths,
            no_language(),
            room
        ),
        ["[picture 30x15]@0", "b@2", "[picture 40x20]@4 <end>"]
    );
}

#[test]
fn kept_spaces_stay_in_words_and_line_breaks_only_where_space_ends() {
    let widths = LineWidths {
        first: Pixels(60.0),
        rest: Pixels(60.0),
    };
    assert_eq!(
        lines_with_white_space(
            &[plain("    let tide = high;")],
            widths,
            english(),
            WIDE_ROOM,
            WhiteSpace::Kept
        ),
        ["    let @0 | tide @8", "= @13 | high;@15 <end>"]
    );
}

#[test]
fn kept_word_wider_than_line_is_cut_where_line_ends_with_no_hyphen() {
    let widths = LineWidths {
        first: Pixels(40.0),
        rest: Pixels(40.0),
    };
    assert_eq!(
        lines_with_white_space(
            &[plain("harbourmaster")],
            widths,
            english(),
            WIDE_ROOM,
            WhiteSpace::Kept
        ),
        ["harbourm@0", "aster@8 <end>"]
    );
}

#[test]
fn line_break_and_kept_newline_cut_inlines_into_segments() {
    let segments = segments_of(
        &[
            plain("one\ntwo"),
            Inline::LineBreak,
            Inline::LineBreak,
            plain("three"),
        ],
        CharacterCount(10),
        TextDirection::LeftToRight,
        TextDirectionSource::Block,
    );
    let described: Vec<(usize, usize, bool)> = segments
        .iter()
        .map(|segment: &Segment| {
            (
                segment.start.0,
                segment.inlines.len(),
                segment.ends_in_line_break,
            )
        })
        .collect();
    assert_eq!(
        described,
        [(10, 1, true), (14, 1, true), (17, 0, true), (17, 1, false)]
    );
}
