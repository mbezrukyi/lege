use content::{
    Description, DirectedRun, Inline, Picture, PictureDisplay, PictureStyle, Size, Span,
    TextDirection,
};
use unicode_bidi::{BidiInfo, Level};

use super::{
    first_letter_direction, levels_by_inline, levels_in, order_from_left, text_direction_at,
};
use crate::hebrew_letters::{from_capitals, to_capitals};

const LEFT_TO_RIGHT: TextDirection = TextDirection::LeftToRight;
const RIGHT_TO_LEFT: TextDirection = TextDirection::RightToLeft;
const PICTURE_SIGN: &str = "#";

fn text(text: &str) -> Inline {
    Inline::Text(Span {
        text: from_capitals(text),
        is_italic: false,
        is_bold: false,
        is_monospace: false,
        size: Size::TEXT_SIZE,
        link: None,
        decorated_run: None,
    })
}

fn missing_picture(description: &str, display: PictureDisplay) -> Inline {
    Inline::Picture(Box::new(Picture {
        file: None,
        description: Description::Words(from_capitals(description)),
        style: PictureStyle {
            display,
            ..PictureStyle::default()
        },
        link: None,
        decorated_run: None,
    }))
}

fn in_run(run: DirectedRun, words: &str) -> Vec<Inline> {
    vec![Inline::RunStart(run), text(words), Inline::RunEnd(run)]
}

fn between(before: &str, run: Vec<Inline>, after: &str) -> Vec<Inline> {
    let mut inlines = vec![text(before)];
    inlines.extend(run);
    inlines.push(text(after));
    inlines
}

fn shown_text_of(inline: &Inline) -> String {
    match inline {
        Inline::Text(span) => span.text.clone(),
        Inline::Picture(picture) => picture.words_in_line().unwrap_or(PICTURE_SIGN).to_string(),
        _ => String::new(),
    }
}

fn shown_from_left(inlines: &[Inline], text_direction: TextDirection) -> String {
    let characters: Vec<(char, Level)> = inlines
        .iter()
        .zip(levels_by_inline(inlines, text_direction))
        .flat_map(|(inline, levels)| {
            shown_text_of(inline)
                .char_indices()
                .map(|(offset, character)| (character, levels[offset]))
                .collect::<Vec<_>>()
        })
        .collect();
    let levels: Vec<Level> = characters.iter().map(|(_, level)| *level).collect();
    let shown: String = order_from_left(&levels)
        .into_iter()
        .map(|index| characters[index].0)
        .collect();
    to_capitals(&shown)
}

#[test]
fn words_and_numbers_stand_in_order_that_block_direction_gives() {
    let inlines = [text("see ABC 12 DEF, there")];
    assert_eq!(
        shown_from_left(&inlines, LEFT_TO_RIGHT),
        "see FED 12 CBA, there"
    );
    assert_eq!(
        shown_from_left(&inlines, RIGHT_TO_LEFT),
        "there ,FED 12 CBA see"
    );
}

#[test]
fn text_with_any_character_stands_in_order_that_unicode_algorithm_gives() {
    let order_and_directions = |levels: &[Level]| {
        let directions: Vec<TextDirection> =
            levels.iter().copied().map(text_direction_at).collect();
        (order_from_left(levels), directions)
    };
    for character in '\0'..='\u{ffff}' {
        let text = format!("a{character}-{character}1");
        assert_eq!(
            order_and_directions(&levels_in(&text, LEFT_TO_RIGHT)),
            order_and_directions(&BidiInfo::new(&text, Some(Level::ltr())).levels),
            "{character:?}"
        );
    }
}

#[test]
fn isolated_run_leaves_number_after_it_alone_and_embedded_run_draws_it_in() {
    let shown = |run: DirectedRun| {
        shown_from_left(
            &between("by ", in_run(run, "ABC"), " 3 times"),
            LEFT_TO_RIGHT,
        )
    };
    assert_eq!(
        shown(DirectedRun::Isolated(RIGHT_TO_LEFT)),
        "by CBA 3 times"
    );
    assert_eq!(
        shown(DirectedRun::Embedded(RIGHT_TO_LEFT)),
        "by 3 CBA times"
    );
}

#[test]
fn brackets_after_isolated_run_follow_word_before_it() {
    let inlines = between(
        "AB cd ",
        in_run(DirectedRun::Isolated(LEFT_TO_RIGHT), "ef"),
        " (gh)",
    );
    assert_eq!(shown_from_left(&inlines, RIGHT_TO_LEFT), "cd ef (gh) BA");
}

#[test]
fn run_orders_its_own_words_by_its_own_direction() {
    let shown = |run: DirectedRun| {
        shown_from_left(
            &between("one ", in_run(run, "ABC, two."), " three"),
            LEFT_TO_RIGHT,
        )
    };
    assert_eq!(
        shown(DirectedRun::Isolated(RIGHT_TO_LEFT)),
        "one .two ,CBA three"
    );
    assert_eq!(
        shown(DirectedRun::Isolated(LEFT_TO_RIGHT)),
        "one CBA, two. three"
    );
    assert_eq!(
        shown(DirectedRun::Embedded(RIGHT_TO_LEFT)),
        "one .two ,CBA three"
    );
    assert_eq!(
        shown(DirectedRun::IsolatedByFirstLetter),
        "one .two ,CBA three"
    );
}

#[test]
fn overridden_run_shows_every_character_in_its_direction() {
    let shown = |run: DirectedRun, words: &str| {
        shown_from_left(&between("a ", in_run(run, words), " z"), LEFT_TO_RIGHT)
    };
    assert_eq!(
        shown(DirectedRun::Overridden(RIGHT_TO_LEFT), "one 2, B"),
        "a B ,2 eno z"
    );
    assert_eq!(
        shown(DirectedRun::Overridden(LEFT_TO_RIGHT), "ABC, 2"),
        "a ABC, 2 z"
    );
}

#[test]
fn picture_stands_among_words_as_sign_with_no_direction() {
    let inlines = |display: PictureDisplay| {
        between("see ABC ", vec![missing_picture("DEF", display)], " GHI.")
    };
    assert_eq!(
        shown_from_left(&inlines(PictureDisplay::InlineBlock), LEFT_TO_RIGHT),
        "see IHG # CBA."
    );
    assert_eq!(
        shown_from_left(&inlines(PictureDisplay::Inline), LEFT_TO_RIGHT),
        "see IHG FED CBA."
    );
}

#[test]
fn first_letter_outside_isolated_runs_gives_direction() {
    let isolated = in_run(DirectedRun::Isolated(LEFT_TO_RIGHT), "one");
    assert_eq!(
        first_letter_direction(&between("12. ", isolated.clone(), " ABC two")),
        Some(RIGHT_TO_LEFT)
    );
    assert_eq!(
        first_letter_direction(&between("(", isolated.clone(), " two ABC)")),
        Some(LEFT_TO_RIGHT)
    );
    assert_eq!(
        first_letter_direction(&between("12. ", isolated, " 34")),
        None
    );
}
