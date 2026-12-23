use std::time::Duration;

use gpui::{px, size};
use image::RgbaImage;
use session::Start;

use crate::reference_picture::assert_matches_reference;
use crate::test_window::TestWindow;

const BOOK: &str = "three-chapters";
const WRITE_WAIT: Duration = Duration::from_secs(1);
const SPECIMEN_LEFT: u32 = 364;
const SPECIMEN_TOP: u32 = 440;
const SPECIMEN_WIDTH: u32 = 1072;
const SPECIMEN_HEIGHT: u32 = 432;
const PAGE_ABOVE_BOX_HEIGHT: u32 = 400;

fn specimen_picture(window: &mut TestWindow) -> RgbaImage {
    let picture = window.picture();
    image::imageops::crop_imm(
        &picture,
        SPECIMEN_LEFT,
        SPECIMEN_TOP,
        SPECIMEN_WIDTH,
        SPECIMEN_HEIGHT,
    )
    .to_image()
}

fn page_above_box(window: &mut TestWindow) -> RgbaImage {
    let picture = window.picture();
    image::imageops::crop_imm(&picture, 0, 0, picture.width(), PAGE_ABOVE_BOX_HEIGHT).to_image()
}

#[test]
fn specimen_and_dimmed_page_change_at_each_key() {
    let mut window = TestWindow::open(BOOK);
    window.press("s");
    assert_eq!(
        window.words(),
        "a page\nsettings box\nSize 14 16 [18] 20 22\n"
    );
    for key in ["l", "l", "h", "h", "h"] {
        let specimen_before = specimen_picture(&mut window);
        let page_before = page_above_box(&mut window);
        window.press(key);
        assert!(specimen_picture(&mut window) != specimen_before);
        assert!(page_above_box(&mut window) != page_before);
    }
}

#[test]
fn settings_box_is_drawn_as_its_reference_picture() {
    let mut window = TestWindow::open(BOOK);
    window.press("j");
    window.press("s");
    assert_matches_reference("settings-box", &window.picture());
}

#[test]
fn settings_box_in_empty_window_shows_built_in_text() {
    let mut window = TestWindow::start(Start::LastBook);
    window.press("s");
    assert!(
        window
            .specimen_words()
            .starts_with("The keeper climbed the stairs")
    );
    assert_matches_reference("settings-box-in-empty-window", &window.picture());
    let specimen_before = specimen_picture(&mut window);
    window.press("l");
    assert!(specimen_picture(&mut window) != specimen_before);
}

#[test]
fn settings_box_in_light_theme_is_drawn_as_its_reference_picture() {
    let mut window = TestWindow::open(BOOK);
    window.press("ctrl-r");
    window.press("s");
    assert_matches_reference("settings-box-in-light-theme", &window.picture());
}

#[test]
fn settings_box_fits_in_small_window() {
    let mut window = TestWindow::open_in_window_of(size(px(420.0), px(240.0)), BOOK);
    window.press("s");
    assert_matches_reference("settings-box-in-small-window", &window.picture());
}

#[test]
fn new_start_keeps_text_size_that_box_changed() {
    let mut window = TestWindow::open(BOOK);
    window.type_keys("s3l");
    window.press("escape");
    let page = window.page_lines();
    window.wait(WRITE_WAIT);
    assert_eq!(window.start_again().page_lines(), page);
    window.press("s");
    window.press("h");
    window.press("escape");
    let page = window.page_lines();
    window.press("q");
    let mut started_again = window.start_again();
    assert_eq!(started_again.page_lines(), page);
    started_again.press("s");
    assert_eq!(
        started_again.words(),
        "a page\nsettings box\nSize 18 20 [22] 24 26\n"
    );
}
