use gpui::Modifiers;

use crate::test_reader::TestReader;

const ONE_NOTCH_TOWARDS_THE_USER: f32 = -1.0;
const ONE_NOTCH_AWAY_FROM_THE_USER: f32 = 1.0;
const HALF_A_NOTCH_TOWARDS_THE_USER: f32 = -0.5;

#[test]
fn one_notch_of_the_wheel_turns_one_page() {
    let mut reader = TestReader::open("three-chapters");
    let first_page = reader.lines_of_the_page();
    reader.press("j");
    let second_page = reader.lines_of_the_page();
    reader.press("k");

    reader.turn_the_wheel(ONE_NOTCH_TOWARDS_THE_USER, Modifiers::default());
    assert_eq!(reader.lines_of_the_page(), second_page);
    reader.turn_the_wheel(ONE_NOTCH_AWAY_FROM_THE_USER, Modifiers::default());
    assert_eq!(reader.lines_of_the_page(), first_page);
}

#[test]
fn two_halves_of_a_notch_turn_one_page() {
    let mut reader = TestReader::open("three-chapters");
    let first_page = reader.lines_of_the_page();

    reader.turn_the_wheel(HALF_A_NOTCH_TOWARDS_THE_USER, Modifiers::default());
    assert_eq!(reader.lines_of_the_page(), first_page);
    reader.turn_the_wheel(HALF_A_NOTCH_TOWARDS_THE_USER, Modifiers::default());
    assert_ne!(reader.lines_of_the_page(), first_page);
}

#[test]
fn control_with_the_wheel_changes_the_text_size() {
    let mut reader = TestReader::open("three-chapters");
    let height = reader.height_of_the_tallest_line();

    reader.turn_the_wheel(ONE_NOTCH_AWAY_FROM_THE_USER, Modifiers::control());
    let taller_line = reader.height_of_the_tallest_line();
    assert!(taller_line > height);
    reader.turn_the_wheel(ONE_NOTCH_TOWARDS_THE_USER, Modifiers::control());
    assert_eq!(reader.height_of_the_tallest_line(), height);
}
