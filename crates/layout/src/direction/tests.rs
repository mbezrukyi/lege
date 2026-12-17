use super::{Direction, block_direction, order_from_left, word_direction};

const HEBREW_WORD: &str = "\u{5e9}\u{5dc}\u{5d5}\u{5dd}";
const ARABIC_WORD: &str = "\u{633}\u{644}\u{627}\u{645}";

fn order_of(words: &[&str], base: Direction) -> Vec<usize> {
    let directions: Vec<Option<Direction>> =
        words.iter().map(|word| word_direction(word)).collect();
    order_from_left(&directions, base)
}

#[test]
fn block_takes_direction_from_first_letter() {
    assert_eq!(block_direction(["Hello"]), Direction::LeftToRight);
    assert_eq!(
        block_direction(["\u{201c}12 ", HEBREW_WORD, " abc"]),
        Direction::RightToLeft
    );
    assert_eq!(block_direction([ARABIC_WORD]), Direction::RightToLeft);
    assert_eq!(block_direction(["1984 \u{2014}"]), Direction::LeftToRight);
}

#[test]
fn word_with_no_letter_and_no_digit_has_no_direction() {
    assert_eq!(word_direction("\u{2014}"), None);
    assert_eq!(word_direction("1984"), Some(Direction::LeftToRight));
    assert_eq!(
        word_direction(&format!("({HEBREW_WORD})")),
        Some(Direction::RightToLeft)
    );
}

#[test]
fn words_from_left_to_right_keep_their_order() {
    assert_eq!(
        order_of(&["one", "two", "three"], Direction::LeftToRight),
        vec![0, 1, 2]
    );
}

#[test]
fn words_from_right_to_left_start_at_right() {
    assert_eq!(
        order_of(
            &[HEBREW_WORD, ARABIC_WORD, HEBREW_WORD],
            Direction::RightToLeft
        ),
        vec![2, 1, 0]
    );
}

#[test]
fn consecutive_foreign_words_keep_their_own_order() {
    assert_eq!(
        order_of(
            &[HEBREW_WORD, "New", "York", HEBREW_WORD],
            Direction::RightToLeft
        ),
        vec![3, 1, 2, 0]
    );
    assert_eq!(
        order_of(
            &["the", HEBREW_WORD, ARABIC_WORD, "word"],
            Direction::LeftToRight
        ),
        vec![0, 2, 1, 3]
    );
}

#[test]
fn dash_between_two_foreign_words_goes_with_them() {
    assert_eq!(
        order_of(
            &["see", HEBREW_WORD, "\u{2014}", HEBREW_WORD, "there"],
            Direction::LeftToRight
        ),
        vec![0, 3, 2, 1, 4]
    );
    assert_eq!(
        order_of(
            &["see", HEBREW_WORD, "\u{2014}", "there"],
            Direction::LeftToRight
        ),
        vec![0, 1, 2, 3]
    );
}
