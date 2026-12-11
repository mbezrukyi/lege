use content::CharacterCount;

use super::{character_at, word_at, word_nearest_to};
use crate::pages::{Line, Page, Word};
use crate::{FixedWidthMeasurer, Pixels, TextStyle};

const STYLE: TextStyle = TextStyle::reading(Pixels(10.0));

fn word(left: f32, text: &str, first_character: usize) -> Word {
    Word {
        left: Pixels(left),
        width: Pixels(text.chars().count() as f32 * 5.0),
        text: text.to_string(),
        style: STYLE,
        characters_of_the_chapter: Some(
            CharacterCount(first_character)..CharacterCount(first_character + text.chars().count()),
        ),
    }
}

fn page() -> Page {
    Page {
        lines: vec![
            Line {
                top: Pixels(20.0),
                height: Pixels(20.0),
                start: CharacterCount(0),
                starts_a_block: true,
                height_of_a_mark: Pixels(20.0),
                words: vec![word(100.0, "The", 0), word(120.0, "gulls", 4)],
            },
            Line {
                top: Pixels(40.0),
                height: Pixels(20.0),
                start: CharacterCount(10),
                starts_a_block: false,
                height_of_a_mark: Pixels(20.0),
                words: vec![word(100.0, "walked", 10)],
            },
        ],
        ..Page::default()
    }
}

#[test]
fn the_word_at_a_point_is_the_one_whose_box_holds_it() {
    let page = page();
    let found = word_at(&page, Pixels(130.0), Pixels(30.0)).unwrap();
    assert_eq!(found.text, "gulls");
    assert_eq!(word_at(&page, Pixels(117.0), Pixels(30.0)), None);
    assert_eq!(word_at(&page, Pixels(130.0), Pixels(90.0)), None);
}

#[test]
fn the_nearest_word_is_found_for_a_point_off_the_text() {
    let page = page();
    let below_the_text = word_nearest_to(&page, Pixels(400.0), Pixels(300.0)).unwrap();
    assert_eq!(below_the_text.text, "walked");
    let left_of_the_first_line = word_nearest_to(&page, Pixels(0.0), Pixels(0.0)).unwrap();
    assert_eq!(left_of_the_first_line.text, "The");
    assert_eq!(
        word_nearest_to(&Page::default(), Pixels(0.0), Pixels(0.0)),
        None
    );
}

#[test]
fn the_character_at_a_point_is_measured_inside_its_word() {
    let gulls = word(120.0, "gulls", 4);
    let at = |left: f32| character_at(&gulls, Pixels(left), &FixedWidthMeasurer);
    assert_eq!(at(121.0), Some(CharacterCount(4)));
    assert_eq!(at(131.0), Some(CharacterCount(6)));
    assert_eq!(at(0.0), Some(CharacterCount(4)));
    assert_eq!(at(900.0), Some(CharacterCount(8)));
}

#[test]
fn a_hyphen_that_the_layout_added_is_no_character_of_the_chapter() {
    let mut first_half = word(100.0, "be-", 20);
    first_half.characters_of_the_chapter = Some(CharacterCount(20)..CharacterCount(22));
    let at_the_hyphen = character_at(&first_half, Pixels(112.0), &FixedWidthMeasurer);
    assert_eq!(at_the_hyphen, Some(CharacterCount(21)));
}
