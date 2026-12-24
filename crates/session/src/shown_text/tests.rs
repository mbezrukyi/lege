use content::{
    Block, BlockStyle, Chapter, CharacterCount, Font, Inline, Inside, Length, LineHeight, RowGroup,
    Sides, Span, Table, TableCell, TableRow, TextDirection, TextSide, WhiteSpace,
};
use layout::pages::{Column, Dimensions, Lane, Line, LineKind, Page, Word, lay_out};
use layout::{FixedWidthMeasurer, LineHeights, LineSpacing, LongWords, Pixels, TextStyle};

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
                text_size: Pixels(10.0),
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
                wide_table_cell: None,
                floated_line_starts: Vec::new(),
                borders: Vec::new(),
                grounds: Vec::new(),
            });
        }
        let page_start = lines
            .first()
            .map_or(CharacterCount(characters), |line: &Line| line.start);
        pages.push(Page {
            characters: vec![page_start..CharacterCount(characters)],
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
    pages_of(CHAPTER)[page].start()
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

fn lines_of(text: String) -> Inside {
    Inside::Lines(vec![Inline::Text(Span {
        line_height: LineHeight::Normal,
        text,
        font: Font::default(),
        link: None,
        decorated_run: None,
    })])
}

fn cell(name: char) -> TableCell {
    let line = |number: usize| Block {
        inside: lines_of(format!("{name}{number}")),
        ..Block::default()
    };
    TableCell {
        blocks: (0..LINES_IN_CELL).map(line).collect(),
        ..TableCell::default()
    }
}

fn pages_with_row_cut_after_two_lines() -> Vec<Page> {
    let row = TableRow {
        cells: vec![cell('a'), cell('b')],
        ..TableRow::default()
    };
    pages_with(vec![Block {
        inside: Inside::Table(Table {
            bodies: vec![RowGroup {
                rows: vec![row],
                ..RowGroup::default()
            }],
            ..Table::default()
        }),
        ..Block::default()
    }])
}

fn pages_with(blocks: Vec<Block>) -> Vec<Page> {
    let chapter = Chapter {
        blocks,
        ..Chapter::default()
    };
    let column = Column {
        width: Pixels(300.0),
        text_size: Pixels(10.0),
    };
    let dimensions = Dimensions {
        window_width: Pixels(400.0),
        window_height: Pixels(60.0),
        line_spacing: LineSpacing::WhereBookSetsNone(2.0),
        picked_alignment: None,
        long_words: LongWords::Split,
        vertical_margin: LineHeights(0.5),
    };
    lay_out(&chapter, column, &dimensions, &FixedWidthMeasurer)
}

#[test]
fn motions_follow_each_cut_row_cell_to_next_page_and_back() {
    let pages = pages_with_row_cut_after_two_lines();
    assert_eq!(pages.len(), 2);
    let text = ShownText::of(&pages);
    let line_start =
        |cell: usize, line: usize| CharacterCount((cell * LINES_IN_CELL + line) * LETTERS_ON_LINE);
    let on_page = |character: CharacterCount, page: usize| {
        Moved::To(PageCursor {
            character,
            page_start: pages[page].start(),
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

const NOTE_START: CharacterCount = CharacterCount(2);
const NOTE_END: CharacterCount = CharacterCount(11);

fn note_beside_floated_number(
    number_margin_below: Pixels,
    note_padding_above: Pixels,
) -> ShownText {
    let number = Block {
        style: BlockStyle {
            floated_at: Some(TextSide::Left),
            margin: Sides {
                bottom: Length::Pixels(number_margin_below),
                ..BlockStyle::default().margin
            },
            ..BlockStyle::default()
        },
        inside: lines_of("12".to_string()),
    };
    let note = Block {
        style: BlockStyle {
            padding: Sides {
                top: Length::Pixels(note_padding_above),
                ..BlockStyle::default().padding
            },
            ..BlockStyle::default()
        },
        inside: lines_of("The lamps".to_string()),
    };
    ShownText::of(&pages_with(vec![number, note]))
}

#[test]
fn floated_block_with_one_line_is_word_of_its_own_on_line_beside_it() {
    let text = note_beside_floated_number(Pixels::ZERO, Pixels::ZERO);
    assert_eq!(
        text.line_holding(NOTE_START),
        Some(CharacterCount(0)..NOTE_END)
    );
    assert_eq!(
        text.word_around(NOTE_START),
        Some(NOTE_START..CharacterCount(5))
    );
    assert_eq!(
        text.word_around(CharacterCount(0)),
        Some(CharacterCount(0)..NOTE_START)
    );
}

#[test]
fn floated_line_does_not_belong_to_line_beside_its_margin_alone() {
    let text = note_beside_floated_number(Pixels(35.0), Pixels(25.0));
    assert_eq!(text.line_holding(NOTE_START), Some(NOTE_START..NOTE_END));
    assert_eq!(
        text.line_holding(CharacterCount(0)),
        Some(CharacterCount(0)..NOTE_START)
    );
}

const CODE: &str = "let tide  = high; \n    let boats\u{a0}= 3;";

fn shown_code(code: &str) -> ShownText {
    shown_code_running(code, TextDirection::LeftToRight)
}

fn shown_code_running(code: &str, text_direction: TextDirection) -> ShownText {
    ShownText::of(&pages_with(vec![Block {
        style: BlockStyle {
            white_space: WhiteSpace::Kept,
            text_direction,
            ..BlockStyle::default()
        },
        inside: lines_of(code.to_string()),
    }]))
}

fn place_in_code(text: &str) -> CharacterCount {
    let before = &CODE[..CODE.find(text).unwrap()];
    CharacterCount(before.chars().count())
}

fn letters_in_code() -> Vec<CharacterCount> {
    CODE.chars()
        .enumerate()
        .filter(|(_, character)| !character.is_whitespace())
        .map(|(index, _)| CharacterCount(index))
        .collect()
}

fn word_starting_at(place: CharacterCount) -> String {
    CODE.chars()
        .skip(place.0)
        .take_while(|character| !character.is_whitespace())
        .collect()
}

fn word_ending_at(place: CharacterCount) -> String {
    let text: String = CODE.chars().take(place.0 + 1).collect();
    text.rsplit(char::is_whitespace).next().unwrap().to_string()
}

fn moved_in_code(from: CharacterCount, motion: Motion) -> Option<CharacterCount> {
    match shown_code(CODE).moved(from, motion, 1) {
        Moved::To(cursor) => Some(cursor.character),
        Moved::PastChapterEnd | Moved::BeforeChapterStart => None,
    }
}

fn reached_in_code(from: CharacterCount, motion: Motion) -> Vec<CharacterCount> {
    std::iter::successors(Some(from), |from| moved_in_code(*from, motion))
        .skip(1)
        .collect()
}

#[test]
fn w_b_and_e_take_each_word_between_spaces_in_code() {
    let letters = letters_in_code();
    let (first, last) = (letters[0], letters[letters.len() - 1]);
    let words = |places: Vec<CharacterCount>, word_at: fn(CharacterCount) -> String| {
        places.into_iter().map(word_at).collect::<Vec<String>>()
    };
    assert_eq!(
        words(reached_in_code(first, Motion::NextWord), word_starting_at),
        ["tide", "=", "high;", "let", "boats", "=", "3;"]
    );
    assert_eq!(
        words(
            reached_in_code(last, Motion::PreviousWord),
            word_starting_at
        ),
        ["3;", "=", "boats", "let", "high;", "=", "tide", "let"]
    );
    assert_eq!(
        words(reached_in_code(first, Motion::WordEnd), word_ending_at),
        ["let", "tide", "=", "high;", "let", "boats", "=", "3;"]
    );
}

#[test]
fn l_and_h_step_over_letters_in_code_and_skip_its_spaces() {
    let letters = letters_in_code();
    let (first, last) = (letters[0], letters[letters.len() - 1]);
    assert_eq!(reached_in_code(first, Motion::NextCharacter), letters[1..]);
    let mut stepped_back = reached_in_code(last, Motion::PreviousCharacter);
    stepped_back.reverse();
    assert_eq!(stepped_back, letters[..letters.len() - 1]);
}

#[test]
fn line_motions_rest_on_letter_in_code() {
    let moved = |from: &str, motion: Motion| moved_in_code(place_in_code(from), motion);
    assert_eq!(
        moved("boats", Motion::LineStart),
        Some(place_in_code("let boats"))
    );
    assert_eq!(moved("tide", Motion::LineEnd), Some(place_in_code("; \n")));
    assert_eq!(
        moved("let tide", Motion::NextLine),
        Some(place_in_code("let boats"))
    );
    assert_eq!(
        moved("boats", Motion::PreviousLine),
        Some(place_in_code("e  = high"))
    );
}

#[test]
fn j_and_k_go_straight_between_words_with_kept_spaces_from_right_to_left() {
    let upper_line = "אבגד  הו";
    let lower_line = "זחטיכלמנ";
    let text = shown_code_running(
        &format!("{upper_line}\n{lower_line}"),
        TextDirection::RightToLeft,
    );
    let letters = upper_line
        .chars()
        .enumerate()
        .filter(|(_, character)| *character != ' ');
    for (index, _) in letters {
        let above = CharacterCount(index);
        let below = CharacterCount(upper_line.chars().count() + 1 + index);
        for (from, motion, to) in [
            (above, Motion::NextLine, below),
            (below, Motion::PreviousLine, above),
        ] {
            assert_eq!(
                text.moved(from, motion, 1),
                Moved::To(PageCursor {
                    character: to,
                    page_start: CharacterCount(0),
                })
            );
        }
    }
}

#[test]
fn word_in_code_is_around_its_letters_and_around_no_space() {
    let text = shown_code(CODE);
    let boats = place_in_code("boats")..place_in_code("\u{a0}=");
    assert_eq!(text.word_around(place_in_code("ats")), Some(boats.clone()));
    assert_eq!(text.word_around(boats.end), None);
    assert_eq!(text.word_around(place_in_code("    let")), None);
}

#[test]
fn line_in_code_holds_its_spaces() {
    let text = shown_code(CODE);
    let line_break = place_in_code("\n");
    let second_line = place_in_code("    let")..CharacterCount(CODE.chars().count());
    assert_eq!(
        text.line_holding(place_in_code("tide")),
        Some(CharacterCount(0)..line_break)
    );
    for place in [second_line.start, place_in_code("boats")] {
        assert_eq!(text.line_holding(place), Some(second_line.clone()));
    }
}

#[test]
fn place_on_space_in_code_rests_on_letter_on_its_line() {
    let text = shown_code(CODE);
    let after = |place: &str| {
        text.at_or_after(place_in_code(place))
            .map(|cursor| cursor.character)
    };
    let nearest = |place: &str| {
        text.landing(
            CursorToLandOn::NearestTo(place_in_code(place)),
            CharacterCount(0),
        )
        .map(|cursor| cursor.character)
    };
    for (space, letter_after, nearest_letter) in [
        ("    let", "let boats", "let boats"),
        ("  = high", "= high", "e  = high"),
        (" = high", "= high", "= high"),
        (" boats", "boats", "t boats"),
        (" \n", "; \n", "; \n"),
    ] {
        assert_eq!(after(space), Some(place_in_code(letter_after)), "{space:?}");
        assert_eq!(
            nearest(space),
            Some(place_in_code(nearest_letter)),
            "{space:?}"
        );
    }
    assert_eq!(nearest("high"), Some(place_in_code("high")));
}

#[test]
fn nearest_letter_to_line_with_spaces_alone_is_on_shown_page() {
    let pages = pages_of(&[&[">Rope"], &[">\u{a0}", ">Sail", ">\u{a0}", ">Mast"]]);
    let text = ShownText::of(&pages);
    let shown_page_start = pages[1].start();
    let nearest = |space: usize| {
        text.landing(
            CursorToLandOn::NearestTo(CharacterCount(space)),
            shown_page_start,
        )
        .map(|cursor| (cursor.character, cursor.page_start))
    };
    let (space_before_sail, sail) = (4, 5..9);
    let space_after_sail = sail.end;
    assert_eq!(
        nearest(space_before_sail),
        Some((CharacterCount(sail.start), shown_page_start))
    );
    assert_eq!(
        nearest(space_after_sail),
        Some((CharacterCount(sail.end - 1), shown_page_start))
    );
}

#[test]
fn line_with_spaces_alone_is_passed_over() {
    let text = ShownText::of(&pages_of(&[&[">Rope", ">\u{a0}", ">Sail"]]));
    let (rope, space, sail) = (CharacterCount(0), CharacterCount(4), CharacterCount(5));
    for motion in [Motion::NextLine, Motion::NextWord, Motion::NextParagraph] {
        assert_eq!(
            text.moved(rope, motion, 1),
            Moved::To(PageCursor {
                character: sail,
                page_start: rope,
            }),
            "{motion:?}"
        );
    }
    assert_eq!(
        text.at_or_after(space).map(|cursor| cursor.character),
        Some(sail)
    );
}

#[test]
fn non_breaking_space_ends_word() {
    let text = ShownText::of(&pages_of(&[&[">Rope\u{a0}Sail"]]));
    let sail = CharacterCount(5)..CharacterCount(9);
    assert_eq!(text.word_around(sail.start), Some(sail));
}

#[test]
fn b_from_next_chapter_lands_on_last_word_in_code() {
    let landed = shown_code(CODE)
        .landing(CursorToLandOn::LastWordStart, CharacterCount(0))
        .unwrap();
    assert_eq!(word_starting_at(landed.character), "3;");
}

#[test]
fn code_word_cut_by_line_end_is_one_word() {
    let (word_longer_than_line, next_word) = ("a".repeat(70), "b".repeat(50));
    let text = shown_code(&format!("{word_longer_than_line} {next_word}"));
    let first = CharacterCount(0)..CharacterCount(70);
    let next = CharacterCount(71)..CharacterCount(121);
    assert_eq!(text.word_around(first.start), Some(first));
    assert_eq!(text.word_around(next.start), Some(next));
}
