use content::{
    CharacterCount, DirectedRun, Inline, Marker, TextDirection, TextDirectionSource, WhiteSpace,
};

use super::{
    LineWidths, SIZE, SPACE_WIDTH, WIDE_ROOM, english, every_line, line_breaker, no_language,
    segment_of, sign,
};
use crate::TextStyle;
use crate::hebrew_letters::{from_capitals, to_capitals};
use crate::hyphenation::Hyphenator;
use crate::line_breaking::segments_of;

const LEFT_TO_RIGHT: TextDirection = TextDirection::LeftToRight;
const RIGHT_TO_LEFT: TextDirection = TextDirection::RightToLeft;
const HEBREW_RUN: DirectedRun = DirectedRun::Isolated(RIGHT_TO_LEFT);

fn text(words: &str) -> Inline {
    super::plain(&from_capitals(words))
}

fn marker(words: &str) -> Inline {
    let Inline::Text(span) = text(words) else {
        panic!("text is no span");
    };
    Inline::Marker(Marker::Text(span))
}

fn lines_with_levels(
    inlines: &[Inline],
    text_direction: TextDirection,
    widths: LineWidths,
    hyphenator: Hyphenator,
    white_space: WhiteSpace,
) -> Vec<String> {
    let line_breaker = line_breaker(hyphenator);
    let style = TextStyle {
        text_direction,
        ..TextStyle::reading(SIZE)
    };
    let segment = segment_of(inlines, text_direction);
    let words = line_breaker.words_of(&segment, style, WIDE_ROOM, white_space);
    line_breaker
        .break_into_lines(words.words, widths, SPACE_WIDTH, white_space)
        .into_iter()
        .map(|line| {
            let words: Vec<String> = line
                .words
                .iter()
                .map(|word| {
                    let pieces: Vec<String> = word
                        .pieces
                        .iter()
                        .map(|piece| {
                            assert_eq!(
                                piece.style.text_direction == RIGHT_TO_LEFT,
                                piece.picture.is_none() && piece.level.is_rtl()
                            );
                            format!("{}:{}", to_capitals(&piece.text), piece.level.number())
                        })
                        .collect();
                    let space = word
                        .space_before
                        .map_or(String::new(), |level| format!("({}) ", level.number()));
                    format!("{space}{}", pieces.join("+"))
                })
                .collect();
            words.join(" ")
        })
        .collect()
}

fn on_one_line(inlines: &[Inline], text_direction: TextDirection) -> String {
    let widths = every_line(1000.0);
    let white_space = WhiteSpace::Collapsed;
    lines_with_levels(inlines, text_direction, widths, no_language(), white_space).remove(0)
}

fn described_segments(inlines: &[Inline], source: TextDirectionSource) -> Vec<String> {
    segments_of(inlines, CharacterCount(0), LEFT_TO_RIGHT, source)
        .iter()
        .map(|segment| {
            let inlines: Vec<String> = segment
                .inlines
                .iter()
                .map(|inline| match inline {
                    Inline::Text(span) => to_capitals(&span.text),
                    Inline::RunStart(_) => "[".to_string(),
                    Inline::RunEnd(_) => "]".to_string(),
                    _ => "#".to_string(),
                })
                .collect();
            let side = match segment.text_direction {
                TextDirection::LeftToRight => "from left",
                TextDirection::RightToLeft => "from right",
            };
            format!("{} {side} @{}", inlines.join(""), segment.start.0)
        })
        .collect()
}

#[test]
fn word_is_cut_into_pieces_where_level_changes_and_stays_one_word() {
    let inlines = [text("say ABC, de-F")];
    assert_eq!(
        on_one_line(&inlines, LEFT_TO_RIGHT),
        "say:0 (0) ABC:1+,:0 (0) de-:0+F:1"
    );
    assert_eq!(
        on_one_line(&inlines, RIGHT_TO_LEFT),
        "say:2 (1) ABC,:1 (1) de:2+-F:1"
    );
}

#[test]
fn space_between_words_has_its_own_level() {
    assert_eq!(
        on_one_line(&[text("one ABC DEF two")], LEFT_TO_RIGHT),
        "one:0 (0) ABC:1 (1) DEF:1 (0) two:0"
    );
}

#[test]
fn run_breaks_no_word_and_gives_its_words_its_level() {
    let inlines = [
        text("(ab"),
        Inline::RunStart(HEBREW_RUN),
        text("c d"),
        Inline::RunEnd(HEBREW_RUN),
        text("ef)"),
    ];
    assert_eq!(
        on_one_line(&inlines, LEFT_TO_RIGHT),
        "(ab:0+c:2 (2) d:2+ef):0"
    );
}

#[test]
fn inside_marker_stands_first_with_its_run_level() {
    let run = DirectedRun::Isolated(RIGHT_TO_LEFT);
    let inlines = [
        Inline::RunStart(run),
        marker("12. "),
        Inline::RunEnd(run),
        text("ABC"),
    ];
    assert_eq!(on_one_line(&inlines, RIGHT_TO_LEFT), "12:4+.:3 (3) ABC:1");
}

#[test]
fn picture_takes_level_that_its_neighbours_give_it() {
    let inlines = [text("one ABC "), sign(10, 10), text(" DEF two")];
    assert_eq!(
        on_one_line(&inlines, LEFT_TO_RIGHT),
        "one:0 (0) ABC:1 (1) \u{fffc}:1 (1) DEF:1 (0) two:0"
    );
}

#[test]
fn hyphenated_word_parts_keep_its_level() {
    assert_eq!(
        lines_with_levels(
            &[text("ABC extraordinarily DEF")],
            RIGHT_TO_LEFT,
            every_line(70.0),
            english(),
            WhiteSpace::Collapsed
        ),
        ["ABC:1 (1) extraordi-:2", "narily:2 (1) DEF:1"]
    );
}

#[test]
fn kept_spaces_with_other_level_than_block_are_their_own_piece() {
    let shown = |text_direction: TextDirection| {
        lines_with_levels(
            &[text("ABC  DEF  ")],
            text_direction,
            every_line(1000.0),
            no_language(),
            WhiteSpace::Kept,
        )
    };
    assert_eq!(shown(LEFT_TO_RIGHT), ["ABC:1+  :1 DEF:1+  :0"]);
    assert_eq!(shown(RIGHT_TO_LEFT), ["ABC  :1 DEF  :1"]);
}

#[test]
fn line_break_closes_open_runs_and_next_line_opens_them_again() {
    let inlines = [
        text("one "),
        Inline::RunStart(HEBREW_RUN),
        text("AB\nCD"),
        Inline::LineBreak,
        text("EF"),
        Inline::RunEnd(HEBREW_RUN),
        Inline::LineBreak,
        text("two"),
    ];
    assert_eq!(
        described_segments(&inlines, TextDirectionSource::Block),
        [
            "one [AB] from left @0",
            "[CD] from left @7",
            "[EF] from left @9",
            "two from left @11",
        ]
    );
}

#[test]
fn run_that_ends_after_line_break_opens_no_line() {
    let inlines = [
        Inline::RunStart(HEBREW_RUN),
        text("AB"),
        Inline::LineBreak,
        Inline::RunEnd(HEBREW_RUN),
    ];
    assert_eq!(
        described_segments(&inlines, TextDirectionSource::Block),
        ["[AB] from left @0"]
    );
}

#[test]
fn first_letter_gives_direction_to_each_line_and_line_with_none_follows_line_before() {
    let inlines = [text("1.\nABC one\n2.\ntwo ABC\n3.")];
    assert_eq!(
        described_segments(&inlines, TextDirectionSource::FirstLetter),
        [
            "1. from left @0",
            "ABC one from right @3",
            "2. from right @11",
            "two ABC from left @14",
            "3. from left @22",
        ]
    );
}
