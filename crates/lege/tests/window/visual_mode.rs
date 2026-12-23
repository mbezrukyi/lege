use crate::reference_picture::assert_matches_reference;
use crate::test_window::TestWindow;

const BOOK: &str = "three-chapters";

#[test]
fn v_shows_cursor_on_first_word_on_page() {
    let mut window = TestWindow::open(BOOK);
    assert_eq!(window.word_under_cursor(), None);
    let accent_pixels_while_reading = window.accent_pixel_count();
    window.press("v");
    assert_eq!(window.word_under_cursor().as_deref(), Some("The"));
    assert!(window.accent_pixel_count() > accent_pixels_while_reading);
    window.press("escape");
    assert_eq!(window.word_under_cursor(), None);
    assert_eq!(window.accent_pixel_count(), accent_pixels_while_reading);
}

#[test]
fn y_copies_selection_as_running_text_and_leaves_visual_mode() {
    let mut window = TestWindow::open(BOOK);
    window.type_keys("vjVj");
    window.press("y");
    let copied = window.copied_text().unwrap();
    assert!(
        copied.starts_with("Paragraph 1 of the harbour. A boy sat on a coil of rope"),
        "{copied}"
    );
    assert!(!copied.contains('\n'), "{copied}");
    assert_eq!(window.word_under_cursor(), None);
    assert_eq!(window.selected_words(), None);
}

#[test]
fn selection_runs_into_next_chapter_and_is_copied_whole() {
    let mut window = TestWindow::open(BOOK);
    window.type_keys("vwv999j");
    assert!(window.page_lines().contains("The Crossing\n"));
    assert_eq!(window.selected_words().as_deref(), Some("The"));
    window.press("y");
    let copied = window.copied_text().unwrap();
    assert!(
        copied.starts_with("Harbour\nParagraph 1 of the harbour."),
        "{copied}"
    );
    assert!(copied.ends_with(".\nT"), "{copied}");
}

#[test]
fn double_click_selects_word_as_visual_mode_does() {
    let mut window = TestWindow::open(BOOK);
    window.double_click_on_word("gulls");
    assert_eq!(window.selected_words().as_deref(), Some("gulls"));
    window.press("y");
    assert_eq!(window.copied_text().as_deref(), Some("gulls"));
}

#[test]
fn drag_selects_and_click_outside_selection_drops_it() {
    let mut window = TestWindow::open(BOOK);
    window.drag_from_word_to_word("boy", "rope");
    assert_eq!(
        window.selected_words().as_deref(),
        Some("boy sat on a coil of rope")
    );
    window.click_on_word("coil");
    assert_eq!(
        window.selected_words().as_deref(),
        Some("boy sat on a coil of rope")
    );
    window.click_on_word("masts,");
    assert_eq!(window.selected_words(), None);
    assert_eq!(window.word_under_cursor(), None);
}

#[test]
fn selection_is_drawn_as_its_reference_picture() {
    let mut window = TestWindow::open(BOOK);
    window.type_keys("vj3wv2j5w");
    assert_matches_reference("selection", &window.picture());
}

#[test]
fn selection_over_line_that_picture_made_taller_is_drawn_as_its_reference_picture() {
    let mut window = TestWindow::open(BOOK_WITH_INLINE_PICTURES);
    window.type_keys("v4}vje");
    assert_eq!(
        window.selected_words().as_deref(),
        Some("He marked each rock with and each wreck with nothing at all. The")
    );
    assert_matches_reference("selection-over-picture", &window.picture());
}

const BOOK_WITH_INLINE_PICTURES: &str = "inline-pictures";

#[test]
fn cursor_covers_whole_ligature_from_either_letter() {
    let mut window = TestWindow::open(BOOK);
    window.press("v");
    let cursor_on_first_letter = window.cursor();
    let picture_on_first_letter = window.picture();
    window.press("l");
    assert_ne!(window.cursor(), cursor_on_first_letter);
    assert!(window.picture() == picture_on_first_letter);
    window.press("l");
    assert!(window.picture() != picture_on_first_letter);
}

const BOOK_WITH_TABLE_CELLS: &str = "table-cells";

#[test]
fn selection_in_table_is_drawn_as_its_reference_picture() {
    let mut window = TestWindow::open(BOOK_WITH_TABLE_CELLS);
    window.type_keys("]]]]]]vjwwwwvjjjj");
    assert_matches_reference("selection-in-table", &window.picture());
}
