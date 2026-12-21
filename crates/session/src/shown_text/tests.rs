use content::{
    Block, Chapter, CharacterCount, Inline, Inside, Size, Span, Table, TableCell, TableRow,
};
use layout::pages::{Column, Dimensions, Lane, Line, LineKind, Page, Word, lay_out};
use layout::{FixedWidthMeasurer, LineHeights, Pixels, TextStyle};

use super::{CursorToLandOn, Motion, Moved, PageCursor, ShownText};

const BLOCK_START_SIGN: char = '>';
const LINE_BREAK_SIGN: char = '|';
const HYPHEN_THAT_LAYOUT_ADDED: char = '-';
const CHARACTER_WIDTH: Pixels = Pixels(5.0);
const COLUMN_LEFT: Pixels = Pixels(100.0);
const COLUMN: Lane = Lane {
    left: COLUMN_LEFT,
    right: Pixels(300.0),
};
const LINE_HEIGHT: Pixels = Pixels(20.0);
const BASELINE_IN_LINE: Pixels = Pixels(13.0);

fn pages_of(drawn_pages: &[&[&str]]) -> Vec<Page> {
    let mut characters = 0;
    let mut does_hyphen_end_previous_line = false;
    let mut is_first_line = true;
    let mut pages = Vec::new();
    for drawn_lines in drawn_pages {
        let mut lines = Vec::new();
        for (row, drawn_line) in drawn_lines.iter().enumerate() {
            let kind = match drawn_line.chars().next() {
                Some(BLOCK_START_SIGN) => LineKind::FirstInBlock,
                Some(LINE_BREAK_SIGN) => LineKind::AfterLineBreak,
                _ => LineKind::Wrapped,
            };
            let is_joined_to_previous_line =
                is_first_line || kind != LineKind::Wrapped || does_hyphen_end_previous_line;
            if !is_joined_to_previous_line {
                characters += 1;
            }
            is_first_line = false;
            let mut left = COLUMN_LEFT;
            let mut words = Vec::new();
            let start = CharacterCount(characters);
            for (index, text) in drawn_line
                .trim_start_matches([BLOCK_START_SIGN, LINE_BREAK_SIGN])
                .split(' ')
                .enumerate()
            {
                if index > 0 {
                    characters += 1;
                    left += CHARACTER_WIDTH;
                }
                let character_count = text
                    .trim_end_matches(HYPHEN_THAT_LAYOUT_ADDED)
                    .chars()
                    .count();
                let width = CHARACTER_WIDTH * text.chars().count() as f32;
                words.push(Word {
                    left,
                    width,
                    text: text.to_string(),
                    style: TextStyle::reading(Pixels(10.0)),
                    characters_in_chapter: Some(
                        CharacterCount(characters)..CharacterCount(characters + character_count),
                    ),
                });
                characters += character_count;
                left += width;
            }
            does_hyphen_end_previous_line = drawn_line.ends_with(HYPHEN_THAT_LAYOUT_ADDED);
            lines.push(Line {
                top: LINE_HEIGHT * row as f32,
                height: LINE_HEIGHT,
                baseline: LINE_HEIGHT * row as f32 + BASELINE_IN_LINE,
                text_top: LINE_HEIGHT * row as f32,
                text_height: LINE_HEIGHT,
                start,
                kind,
                lane: COLUMN,
                words,
                pictures: Vec::new(),
            });
        }
        pages.push(Page {
            start: lines
                .first()
                .map_or(CharacterCount(characters), |line: &Line| line.start),
            lines,
            ..Page::default()
        });
    }
    pages
}

const CHAPTER: &[&[&str]] = &[
    &[
        ">The Harbour",
        ">The gulls walked",
        "along the har-",
        "bour wall.",
    ],
    &[">Nobody minded", "them at all."],
];

const LAST_CHARACTER: CharacterCount = CharacterCount(76);

fn chapter() -> ShownText {
    ShownText::of(&pages_of(CHAPTER))
}

fn character_of(word: &str) -> CharacterCount {
    let text = [
        "The Harbour",
        "The gulls walked along the harbour wall.",
        "Nobody minded them at all.",
    ]
    .concat();
    CharacterCount(text.find(word).unwrap())
}

fn moved(from: &str, motion: Motion, repeats: usize) -> Moved {
    chapter().moved(character_of(from), motion, repeats)
}

fn page_start(page: usize) -> CharacterCount {
    pages_of(CHAPTER)[page].start
}

fn to(word: &str, page: usize) -> Moved {
    to_character(character_of(word).0, page)
}

#[test]
fn l_and_h_step_over_shown_characters_and_skip_spaces() {
    assert_eq!(moved("gulls", Motion::NextCharacter, 1), to("ulls", 0));
    assert_eq!(moved("s walked", Motion::NextCharacter, 1), to("walked", 0));
    assert_eq!(
        moved("walked", Motion::PreviousCharacter, 1),
        to("s walked", 0)
    );
    assert_eq!(moved("gulls", Motion::NextCharacter, 3), to("ls", 0));
}

#[test]
fn w_b_and_e_take_word_split_by_hyphen_as_one_word() {
    assert_eq!(moved("the har", Motion::NextWord, 1), to("harbour wall", 0));
    assert_eq!(moved("harbour wall", Motion::NextWord, 1), to("wall.", 0));
    assert_eq!(moved("harbour wall", Motion::WordEnd, 1), to("r wall", 0));
    assert_eq!(
        moved("bour wall", Motion::PreviousWord, 1),
        to("harbour wall", 0)
    );
    assert_eq!(
        moved("wall.", Motion::PreviousWord, 1),
        to("harbour wall", 0)
    );
    assert_eq!(moved("r wall", Motion::WordEnd, 1), to(".Nobody", 0));
}

#[test]
fn last_word_in_block_is_not_joined_to_first_word_in_next() {
    assert_eq!(moved("wall.", Motion::NextWord, 1), to("Nobody", 1));
    assert_eq!(moved("Nobody", Motion::PreviousWord, 1), to("wall.", 0));
    assert_eq!(moved("Harbour", Motion::WordEnd, 1), to("rThe gulls", 0));
}

#[test]
fn word_before_line_break_is_not_joined_to_word_after_it() {
    let text = ShownText::of(&pages_of(&[&[">Rope", "|Sail"]]));
    let rope = CharacterCount(0)..CharacterCount(4);
    assert_eq!(text.word_around(rope.start), Some(rope.clone()));
    assert_eq!(
        text.moved(rope.start, Motion::NextWord, 1),
        Moved::To(PageCursor {
            character: rope.end,
            page_start: rope.start,
        })
    );
}

#[test]
fn j_and_k_move_cursor_to_nearest_character_in_line() {
    assert_eq!(moved("walked", Motion::NextLine, 1), to("harbour wall", 0));
    assert_eq!(
        moved("harbour wall", Motion::PreviousLine, 1),
        to("walked", 0)
    );
    assert_eq!(moved("walked", Motion::NextLine, 2), to(".Nobody", 0));
}

#[test]
fn motion_past_last_line_on_page_lands_on_next_page() {
    assert_eq!(moved("bour wall", Motion::NextLine, 1), to("Nobody", 1));
    assert_eq!(moved("Nobody", Motion::PreviousLine, 1), to("bour wall", 0));
    assert_eq!(moved(".Nobody", Motion::NextCharacter, 1), to("Nobody", 1));
}

#[test]
fn zero_and_dollar_go_to_line_ends_whatever_count() {
    assert_eq!(moved("the har", Motion::LineStart, 4), to("along", 0));
    assert_eq!(moved("the har", Motion::LineEnd, 4), to("rbour wall", 0));
}

fn to_character(character: usize, page: usize) -> Moved {
    Moved::To(PageCursor {
        character: CharacterCount(character),
        page_start: page_start(page),
    })
}

#[test]
fn braces_go_to_paragraph_starts() {
    let second_block_start = character_of("The gulls");
    assert_eq!(
        moved("Harbour", Motion::NextParagraph, 1),
        to_character(second_block_start.0, 0)
    );
    assert_eq!(moved("Harbour", Motion::NextParagraph, 2), to("Nobody", 1));
    assert_eq!(
        moved("wall.", Motion::PreviousParagraph, 1),
        to_character(second_block_start.0, 0)
    );
    assert_eq!(
        moved("The gulls", Motion::PreviousParagraph, 1),
        to_character(0, 0)
    );
}

#[test]
fn motion_past_either_chapter_end_says_so() {
    assert_eq!(moved("at all.", Motion::NextLine, 1), Moved::PastChapterEnd);
    assert_eq!(
        moved("Nobody", Motion::NextParagraph, 1),
        Moved::PastChapterEnd
    );
    assert_eq!(
        moved("The Harbour", Motion::PreviousCharacter, 1),
        Moved::BeforeChapterStart
    );
    assert_eq!(
        moved("walked", Motion::PreviousLine, 9),
        Moved::BeforeChapterStart
    );
    let no_text = ShownText::of(&[Page::default()]);
    assert_eq!(
        no_text.moved(CharacterCount(0), Motion::NextWord, 1),
        Moved::PastChapterEnd
    );
}

#[test]
fn cursor_lands_where_motion_that_left_next_chapter_asks() {
    let landed = |on: CursorToLandOn| {
        chapter()
            .landing(on, page_start(0))
            .map(|cursor| cursor.character)
    };
    assert_eq!(
        landed(CursorToLandOn::FirstCharacter),
        Some(CharacterCount(0))
    );
    assert_eq!(landed(CursorToLandOn::LastCharacter), Some(LAST_CHARACTER));
    assert_eq!(
        landed(CursorToLandOn::LastWordStart),
        Some(CharacterCount(LAST_CHARACTER.0 - 3))
    );
    assert_eq!(
        landed(CursorToLandOn::LastLineStart),
        Some(character_of("them"))
    );
    assert_eq!(
        landed(CursorToLandOn::LastParagraphStart),
        Some(character_of("Nobody"))
    );
    assert_eq!(
        ShownText::of(&[]).landing(CursorToLandOn::FirstCharacter, CharacterCount(0)),
        None
    );
}

#[test]
fn cursor_lands_on_first_character_on_page_that_wheel_turned_to() {
    let landed_on_page = |page: usize| {
        chapter()
            .landing(CursorToLandOn::FirstShownCharacter, page_start(page))
            .map(|cursor| (cursor.character, cursor.page_start))
    };
    assert_eq!(landed_on_page(0), Some((CharacterCount(0), page_start(0))));
    assert_eq!(
        landed_on_page(1),
        Some((character_of("Nobody"), page_start(1)))
    );
}

#[test]
fn place_between_two_words_rests_on_word_after_it() {
    let space_after_gulls = CharacterCount(character_of("gulls").0 + 5);
    assert_eq!(
        chapter().at_or_after(space_after_gulls),
        Some(PageCursor {
            character: character_of("walked"),
            page_start: page_start(0)
        })
    );
    assert_eq!(
        chapter().at_or_after(CharacterCount(5000)),
        Some(PageCursor {
            character: LAST_CHARACTER,
            page_start: page_start(1)
        })
    );
}

#[test]
fn line_and_word_give_their_characters() {
    let text = chapter();
    assert_eq!(
        text.line_holding(character_of("the har")),
        Some(character_of("along")..character_of("bour wall"))
    );
    assert_eq!(
        text.word_around(character_of("bour wall")),
        Some(character_of("harbour")..character_of(" wall"))
    );
    assert_eq!(
        text.first_on_page(page_start(1))
            .map(|cursor| cursor.character),
        Some(character_of("Nobody"))
    );
}

const LINES_IN_CELL: usize = 3;
const LETTERS_ON_LINE: usize = 2;

fn cell(name: char) -> TableCell {
    let line = |number: usize| Block {
        inside: Inside::Lines(vec![Inline::Text(Span {
            text: format!("{name}{number}"),
            is_italic: false,
            is_bold: false,
            is_monospace: false,
            size: Size::TEXT_SIZE,
            link: None,
        })]),
        ..Block::default()
    };
    TableCell {
        blocks: (0..LINES_IN_CELL).map(line).collect(),
    }
}

fn pages_with_row_cut_after_two_lines() -> Vec<Page> {
    let row = TableRow {
        cells: vec![cell('a'), cell('b')],
    };
    let chapter = Chapter {
        blocks: vec![Block {
            inside: Inside::Table(Table { rows: vec![row] }),
            ..Block::default()
        }],
        ..Chapter::default()
    };
    let column = Column {
        width: Pixels(300.0),
        text_size: Pixels(10.0),
    };
    let dimensions = Dimensions {
        window_width: Pixels(400.0),
        window_height: Pixels(60.0),
        line_spacing: 2.0,
        vertical_margin: LineHeights(0.5),
    };
    lay_out(&chapter, column, &dimensions, &FixedWidthMeasurer)
}

#[test]
fn motions_follow_each_cell_of_cut_row_to_next_page_and_back() {
    let pages = pages_with_row_cut_after_two_lines();
    assert_eq!(pages.len(), 2);
    let text = ShownText::of(&pages);
    let line_start =
        |cell: usize, line: usize| CharacterCount((cell * LINES_IN_CELL + line) * LETTERS_ON_LINE);
    let on_page = |character: CharacterCount, page: usize| {
        Moved::To(PageCursor {
            character,
            page_start: pages[page].start,
        })
    };
    for cell in 0..2 {
        let (last_on_first_page, first_on_next_page) = (line_start(cell, 1), line_start(cell, 2));
        assert_eq!(
            text.moved(last_on_first_page, Motion::NextLine, 1),
            on_page(first_on_next_page, 1)
        );
        assert_eq!(
            text.moved(first_on_next_page, Motion::PreviousLine, 1),
            on_page(last_on_first_page, 0)
        );
    }
    let (first_cell_end, second_cell_start) = (line_start(0, 2), line_start(1, 0));
    assert_eq!(
        text.moved(first_cell_end, Motion::NextWord, 1),
        on_page(second_cell_start, 0)
    );
    assert_eq!(
        text.moved(second_cell_start, Motion::PreviousWord, 1),
        on_page(first_cell_end, 1)
    );
}
