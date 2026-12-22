const FIRST_CAPITAL: u32 = 'A' as u32;
const FIRST_HEBREW_LETTER: u32 = '\u{5d0}' as u32;
const LAST_HEBREW_LETTER: u32 = '\u{5ea}' as u32;

pub(crate) fn from_capitals(text: &str) -> String {
    text.chars()
        .map(|character| match character {
            'A'..='Z' => shifted(character, FIRST_CAPITAL, FIRST_HEBREW_LETTER),
            _ => character,
        })
        .collect()
}

pub(crate) fn to_capitals(text: &str) -> String {
    text.chars()
        .map(|character| match character as u32 {
            FIRST_HEBREW_LETTER..=LAST_HEBREW_LETTER => {
                shifted(character, FIRST_HEBREW_LETTER, FIRST_CAPITAL)
            }
            _ => character,
        })
        .collect()
}

fn shifted(letter: char, first: u32, other_first: u32) -> char {
    char::from_u32(letter as u32 - first + other_first).unwrap()
}
