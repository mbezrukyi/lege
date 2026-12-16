use crate::test_reader::TestReader;

#[test]
fn capital_f_toggles_fullscreen() {
    let mut reader = TestReader::open("three-chapters");
    assert!(!reader.is_fullscreen());
    reader.press("shift-f");
    assert!(reader.is_fullscreen());
    reader.press("shift-f");
    assert!(!reader.is_fullscreen());
}

#[test]
fn the_fullscreen_command_toggles_fullscreen() {
    let mut reader = TestReader::open("three-chapters");
    reader.type_keys(":fullscreen");
    reader.press("enter");
    assert!(reader.is_fullscreen());
}
