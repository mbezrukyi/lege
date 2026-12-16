use crate::reference_picture::assert_matches_reference;
use crate::test_reader::TestReader;

const BOOK: &str = "three-chapters";

#[test]
fn v_shows_the_cursor_on_the_first_word_of_the_page() {
    let mut reader = TestReader::open(BOOK);
    assert_eq!(reader.word_under_the_cursor(), None);
    let accent_pixels_while_reading = reader.pixel_count_of_the_accent();
    reader.press("v");
    assert_eq!(reader.word_under_the_cursor().as_deref(), Some("The"));
    assert!(reader.pixel_count_of_the_accent() > accent_pixels_while_reading);
    reader.press("escape");
    assert_eq!(reader.word_under_the_cursor(), None);
    assert_eq!(
        reader.pixel_count_of_the_accent(),
        accent_pixels_while_reading
    );
}

#[test]
fn y_copies_the_selection_as_running_text_and_leaves_visual_mode() {
    let mut reader = TestReader::open(BOOK);
    reader.type_keys("vjVj");
    reader.press("y");
    let copied = reader.copied_text().unwrap();
    assert!(
        copied.starts_with("Paragraph 1 of the harbour. A boy sat on a coil of rope"),
        "{copied}"
    );
    assert!(!copied.contains('\n'), "{copied}");
    assert_eq!(reader.word_under_the_cursor(), None);
    assert_eq!(reader.selected_words(), None);
}

#[test]
fn a_selection_runs_into_the_next_chapter_and_is_copied_whole() {
    let mut reader = TestReader::open(BOOK);
    reader.type_keys("vwv999j");
    assert!(reader.lines_of_the_page().contains("The Crossing\n"));
    assert_eq!(reader.selected_words().as_deref(), Some("The"));
    reader.press("y");
    let copied = reader.copied_text().unwrap();
    assert!(
        copied.starts_with("Harbour\nParagraph 1 of the harbour."),
        "{copied}"
    );
    assert!(copied.ends_with(".\nT"), "{copied}");
}

#[test]
fn a_double_click_selects_the_word_as_visual_mode_does() {
    let mut reader = TestReader::open(BOOK);
    reader.double_click_on_the_word("gulls");
    assert_eq!(reader.selected_words().as_deref(), Some("gulls"));
    reader.press("y");
    assert_eq!(reader.copied_text().as_deref(), Some("gulls"));
}

#[test]
fn a_drag_selects_and_a_click_outside_the_selection_drops_it() {
    let mut reader = TestReader::open(BOOK);
    reader.drag_from_the_word_to_the_word("boy", "rope");
    assert_eq!(
        reader.selected_words().as_deref(),
        Some("boy sat on a coil of rope")
    );
    reader.click_on_the_word("coil");
    assert_eq!(
        reader.selected_words().as_deref(),
        Some("boy sat on a coil of rope")
    );
    reader.click_on_the_word("masts,");
    assert_eq!(reader.selected_words(), None);
    assert_eq!(reader.word_under_the_cursor(), None);
}

#[test]
fn a_selection_is_drawn_as_its_reference_image() {
    let mut reader = TestReader::open(BOOK);
    reader.type_keys("vj3wv2j5w");
    assert_matches_reference("a-selection", &reader.picture_of_the_window());
}

#[test]
fn the_cursor_covers_a_whole_ligature_from_either_of_its_letters() {
    let mut reader = TestReader::open(BOOK);
    reader.press("v");
    let cursor_on_the_first_letter = reader.cursor();
    let picture_on_the_first_letter = reader.picture_of_the_window();
    reader.press("l");
    assert_ne!(reader.cursor(), cursor_on_the_first_letter);
    assert!(reader.picture_of_the_window() == picture_on_the_first_letter);
    reader.press("l");
    assert!(reader.picture_of_the_window() != picture_on_the_first_letter);
}
