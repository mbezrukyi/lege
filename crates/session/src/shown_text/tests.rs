use content::CharacterCount;
use layout::pages::{Line, Page, Word};
use layout::{Pixels, TextStyle};

use super::{CursorOnAPage, CursorToLandOn, Motion, Moved, ShownText};

const SIGN_OF_A_BLOCK_START: char = '>';
const HYPHEN_THAT_THE_LAYOUT_ADDED: char = '-';
const CHARACTER_WIDTH: f32 = 5.0;
const COLUMN_LEFT: f32 = 100.0;
const LINE_HEIGHT: f32 = 20.0;

fn pages_of(lines_of_pages: &[&[&str]]) -> Vec<Page> {
    let mut characters = 0;
    let mut does_a_hyphen_end_the_line_before = false;
    let mut is_first_line = true;
    let mut pages = Vec::new();
    for lines_of_page in lines_of_pages {
        let mut lines = Vec::new();
        for (row, drawn_line) in lines_of_page.iter().enumerate() {
            let starts_block = drawn_line.starts_with(SIGN_OF_A_BLOCK_START);
            let is_joined_to_the_line_before =
                is_first_line || starts_block || does_a_hyphen_end_the_line_before;
            if !is_joined_to_the_line_before {
                characters += 1;
            }
            is_first_line = false;
            let mut left = COLUMN_LEFT;
            let mut words = Vec::new();
            let start = CharacterCount(characters);
            for (index, text) in drawn_line
                .trim_start_matches(SIGN_OF_A_BLOCK_START)
                .split(' ')
                .enumerate()
            {
                if index > 0 {
                    characters += 1;
                    left += CHARACTER_WIDTH;
                }
                let character_count = text
                    .trim_end_matches(HYPHEN_THAT_THE_LAYOUT_ADDED)
                    .chars()
                    .count();
                let width = text.chars().count() as f32 * CHARACTER_WIDTH;
                words.push(Word {
                    left: Pixels(left),
                    width: Pixels(width),
                    text: text.to_string(),
                    style: TextStyle::reading(Pixels(10.0)),
                    characters_in_chapter: Some(
                        CharacterCount(characters)..CharacterCount(characters + character_count),
                    ),
                });
                characters += character_count;
                left += width;
            }
            does_a_hyphen_end_the_line_before = drawn_line.ends_with(HYPHEN_THAT_THE_LAYOUT_ADDED);
            lines.push(Line {
                top: Pixels(row as f32 * LINE_HEIGHT),
                height: Pixels(LINE_HEIGHT),
                start,
                starts_block,
                highlight_height: Pixels(LINE_HEIGHT),
                words,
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
    let text = "The HarbourThe gulls walked along the harbour wall.Nobody minded them at all.";
    CharacterCount(text.find(word).unwrap())
}

fn moved(from: &str, motion: Motion, repeats: usize) -> Moved {
    chapter().moved(character_of(from), motion, repeats)
}

fn start_of_page(page: usize) -> CharacterCount {
    pages_of(CHAPTER)[page].start
}

fn to(word: &str, page: usize) -> Moved {
    to_character(character_of(word).0, page)
}

#[test]
fn l_and_h_step_over_the_characters_that_show_and_skip_the_spaces() {
    assert_eq!(moved("gulls", Motion::NextCharacter, 1), to("ulls", 0));
    assert_eq!(moved("s walked", Motion::NextCharacter, 1), to("walked", 0));
    assert_eq!(
        moved("walked", Motion::PreviousCharacter, 1),
        to("s walked", 0)
    );
    assert_eq!(moved("gulls", Motion::NextCharacter, 3), to("ls", 0));
}

#[test]
fn w_b_and_e_take_a_word_split_by_a_hyphen_as_one_word() {
    assert_eq!(moved("the har", Motion::NextWord, 1), to("harbour wall", 0));
    assert_eq!(moved("harbour wall", Motion::NextWord, 1), to("wall.", 0));
    assert_eq!(moved("harbour wall", Motion::EndOfWord, 1), to("r wall", 0));
    assert_eq!(
        moved("bour wall", Motion::PreviousWord, 1),
        to("harbour wall", 0)
    );
    assert_eq!(
        moved("wall.", Motion::PreviousWord, 1),
        to("harbour wall", 0)
    );
    assert_eq!(moved("r wall", Motion::EndOfWord, 1), to(".Nobody", 0));
}

#[test]
fn the_last_word_of_a_block_is_not_joined_to_the_first_word_of_the_next() {
    assert_eq!(moved("wall.", Motion::NextWord, 1), to("Nobody", 1));
    assert_eq!(moved("Nobody", Motion::PreviousWord, 1), to("wall.", 0));
    assert_eq!(moved("Harbour", Motion::EndOfWord, 1), to("rThe gulls", 0));
}

#[test]
fn j_and_k_keep_the_cursor_near_its_place_in_the_line() {
    assert_eq!(moved("walked", Motion::NextLine, 1), to("harbour wall", 0));
    assert_eq!(
        moved("harbour wall", Motion::PreviousLine, 1),
        to("walked", 0)
    );
    assert_eq!(moved("walked", Motion::NextLine, 2), to(".Nobody", 0));
}

#[test]
fn a_motion_past_the_last_line_of_a_page_lands_on_the_next_page() {
    assert_eq!(moved("bour wall", Motion::NextLine, 1), to("Nobody", 1));
    assert_eq!(moved("Nobody", Motion::PreviousLine, 1), to("bour wall", 0));
    assert_eq!(moved(".Nobody", Motion::NextCharacter, 1), to("Nobody", 1));
}

#[test]
fn zero_and_dollar_go_to_the_ends_of_the_line_whatever_the_count() {
    assert_eq!(moved("the har", Motion::StartOfLine, 4), to("along", 0));
    assert_eq!(moved("the har", Motion::EndOfLine, 4), to("rbour wall", 0));
}

fn to_character(character: usize, page: usize) -> Moved {
    Moved::To(CursorOnAPage {
        character: CharacterCount(character),
        start_of_its_page: start_of_page(page),
    })
}

#[test]
fn the_braces_go_to_the_starts_of_the_paragraphs() {
    let start_of_the_second_block = character_of("The gulls");
    assert_eq!(
        moved("Harbour", Motion::NextParagraph, 1),
        to_character(start_of_the_second_block.0, 0)
    );
    assert_eq!(moved("Harbour", Motion::NextParagraph, 2), to("Nobody", 1));
    assert_eq!(
        moved("wall.", Motion::PreviousParagraph, 1),
        to_character(start_of_the_second_block.0, 0)
    );
    assert_eq!(
        moved("The gulls", Motion::PreviousParagraph, 1),
        to_character(0, 0)
    );
}

#[test]
fn a_motion_past_an_end_of_the_chapter_says_so() {
    assert_eq!(
        moved("at all.", Motion::NextLine, 1),
        Moved::PastTheEndOfTheChapter
    );
    assert_eq!(
        moved("Nobody", Motion::NextParagraph, 1),
        Moved::PastTheEndOfTheChapter
    );
    assert_eq!(
        moved("The Harbour", Motion::PreviousCharacter, 1),
        Moved::BeforeTheStartOfTheChapter
    );
    assert_eq!(
        moved("walked", Motion::PreviousLine, 9),
        Moved::BeforeTheStartOfTheChapter
    );
    let no_text = ShownText::of(&[Page::default()]);
    assert_eq!(
        no_text.moved(CharacterCount(0), Motion::NextWord, 1),
        Moved::PastTheEndOfTheChapter
    );
}

#[test]
fn the_cursor_lands_where_the_motion_that_left_the_next_chapter_asks() {
    let landed = |on: CursorToLandOn| {
        chapter()
            .landing(on, start_of_page(0))
            .map(|cursor| cursor.character)
    };
    assert_eq!(
        landed(CursorToLandOn::FirstCharacter),
        Some(CharacterCount(0))
    );
    assert_eq!(landed(CursorToLandOn::LastCharacter), Some(LAST_CHARACTER));
    assert_eq!(
        landed(CursorToLandOn::StartOfTheLastWord),
        Some(CharacterCount(LAST_CHARACTER.0 - 3))
    );
    assert_eq!(
        landed(CursorToLandOn::StartOfTheLastLine),
        Some(character_of("them"))
    );
    assert_eq!(
        landed(CursorToLandOn::StartOfTheLastParagraph),
        Some(character_of("Nobody"))
    );
    assert_eq!(
        ShownText::of(&[]).landing(CursorToLandOn::FirstCharacter, CharacterCount(0)),
        None
    );
}

#[test]
fn the_cursor_lands_on_the_first_character_of_the_page_that_the_wheel_turned_to() {
    let landed_on_the_page = |page: usize| {
        chapter()
            .landing(
                CursorToLandOn::FirstCharacterOfTheShownPage,
                start_of_page(page),
            )
            .map(|cursor| (cursor.character, cursor.start_of_its_page))
    };
    assert_eq!(
        landed_on_the_page(0),
        Some((CharacterCount(0), start_of_page(0)))
    );
    assert_eq!(
        landed_on_the_page(1),
        Some((character_of("Nobody"), start_of_page(1)))
    );
}

#[test]
fn a_place_between_two_words_rests_on_the_word_after_it() {
    let space_after_gulls = CharacterCount(character_of("gulls").0 + 5);
    assert_eq!(
        chapter().at_or_after(space_after_gulls),
        Some(CursorOnAPage {
            character: character_of("walked"),
            start_of_its_page: start_of_page(0)
        })
    );
    assert_eq!(
        chapter().at_or_after(CharacterCount(5000)),
        Some(CursorOnAPage {
            character: LAST_CHARACTER,
            start_of_its_page: start_of_page(1)
        })
    );
}

#[test]
fn a_line_and_a_word_give_their_characters() {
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
        text.first_on_the_page_starting_at(start_of_page(1))
            .map(|cursor| cursor.character),
        Some(character_of("Nobody"))
    );
}
