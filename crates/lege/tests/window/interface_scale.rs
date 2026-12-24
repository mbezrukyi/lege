use std::time::Duration;

use gpui::{Pixels, Size, px, size};

use crate::command_box::LONG_COMMAND;
use crate::reference_picture::assert_matches_reference;
use crate::test_window::TestWindow;

const BOOK: &str = "three-chapters";
const BOOK_WITH_NESTED_CONTENTS: &str = "nested-contents";
const BOOK_WITH_LINKS: &str = "links";
const BOOK_WITH_LINKS_SIDE_BY_SIDE: &str = "links-side-by-side";
const USUAL_WINDOW: Size<Pixels> = size(px(900.0), px(700.0));
const SMALL_WINDOW: Size<Pixels> = size(px(640.0), px(400.0));
const WRITE_WAIT: Duration = Duration::from_secs(1);
const LARGEST_SCALE: &str = "interface_scale = 200\n";
const SMALLEST_SCALE: &str = "interface_scale = 80\n";

fn at_largest_scale(window_size: Size<Pixels>, book: &str) -> TestWindow {
    TestWindow::open_in_window_with_config_file(window_size, book, LARGEST_SCALE)
}

#[test]
fn keys_box_at_200_percent_shows_whole_rows_inside_window() {
    for (window_size, name) in [
        (USUAL_WINDOW, "keys-box-at-200-percent"),
        (SMALL_WINDOW, "keys-box-at-200-percent-in-small-window"),
    ] {
        let mut window = at_largest_scale(window_size, BOOK);
        window.type_text("?");
        assert_matches_reference(name, &window.picture());
    }
}

#[test]
fn settings_box_at_200_percent_is_drawn_as_its_reference_picture() {
    for (window_size, name) in [
        (USUAL_WINDOW, "settings-box-at-200-percent"),
        (SMALL_WINDOW, "settings-box-at-200-percent-in-small-window"),
    ] {
        let mut window = at_largest_scale(window_size, BOOK);
        window.press("s");
        assert_matches_reference(name, &window.picture());
    }
}

#[test]
fn tabs_with_their_pictures_at_200_percent_are_drawn_as_their_reference_picture() {
    let mut window = at_largest_scale(size(px(1200.0), px(280.0)), BOOK);
    window.press("s");
    assert_matches_reference("settings-box-tabs-at-200-percent", &window.picture());
}

#[test]
fn page_tab_at_200_percent_is_drawn_as_its_reference_picture() {
    let mut window = at_largest_scale(USUAL_WINDOW, BOOK);
    window.type_keys("s2");
    window.press("tab");
    assert_matches_reference("settings-box-page-tab-at-200-percent", &window.picture());
}

#[test]
fn label_on_low_line_is_whole_at_200_percent() {
    let mut window = TestWindow::open_in_window_with_config_file(
        USUAL_WINDOW,
        BOOK,
        "interface_scale = 200\ntext_size = 10\n",
    );
    window.press("s");
    window.press("tab");
    assert_matches_reference("settings-box-low-line-at-200-percent", &window.picture());
}

#[test]
fn specimen_with_no_room_for_line_is_left_out_at_200_percent() {
    let mut window = at_largest_scale(size(px(840.0), px(480.0)), BOOK);
    window.press("s");
    window.press("tab");
    assert_matches_reference(
        "settings-box-in-low-window-at-200-percent",
        &window.picture(),
    );
}

#[test]
fn selected_row_stays_in_sight_in_lowest_window_at_200_percent() {
    let mut window = at_largest_scale(size(px(900.0), px(180.0)), BOOK);
    window.type_keys("s2");
    window.press("tab");
    window.press("G");
    assert_matches_reference(
        "settings-box-in-lowest-window-at-200-percent",
        &window.picture(),
    );
}

#[test]
fn boxes_wider_than_window_lose_both_sides_alike() {
    let mut window = at_largest_scale(SMALL_WINDOW, BOOK_WITH_NESTED_CONTENTS);
    window.press("t");
    assert_matches_reference(
        "table-of-contents-at-200-percent-in-small-window",
        &window.picture(),
    );
    window.press("escape");
    window.press("ctrl-g");
    assert_matches_reference(
        "position-box-at-200-percent-in-small-window",
        &window.picture(),
    );
}

#[test]
fn typed_text_stays_in_sight_when_box_is_cut_off() {
    let mut window = at_largest_scale(SMALL_WINDOW, BOOK);
    window.type_keys("b/thr");
    assert_matches_reference(
        "recent-books-at-200-percent-in-small-window",
        &window.picture(),
    );
    window.press("escape");
    window.press("escape");
    window.type_keys("s/lit");
    assert_matches_reference(
        "settings-box-narrowed-fonts-at-200-percent-in-small-window",
        &window.picture(),
    );
}

#[test]
fn scale_changes_box_at_each_key_and_not_page() {
    let mut window = TestWindow::open(BOOK);
    let page = window.picture();
    window.type_keys("s3");
    window.press("tab");
    window.press("j");
    assert_eq!(
        window.words(),
        "a page\nsettings box\nLetters Lines Page [Interface] \n  Font [Inter] JetBrains Mono Literata\n> Scale 80 90 [100] 110 125\n"
    );
    for key in ["l", "l", "l", "l", "l", "h"] {
        let picture_before = window.picture();
        window.press(key);
        assert!(window.picture() != picture_before);
    }
    window.press("l");
    assert_matches_reference("settings-box-scale-at-200-percent", &window.picture());
    window.type_keys("9h");
    assert_matches_reference("settings-box-scale-at-80-percent", &window.picture());
    window.press("escape");
    assert!(window.picture() == page);
    window.wait(WRITE_WAIT);
    assert_eq!(window.config_file_text(), SMALLEST_SCALE);
}

#[test]
fn boxes_with_book_edge_follow_scale() {
    let mut window = at_largest_scale(USUAL_WINDOW, BOOK_WITH_NESTED_CONTENTS);
    window.type_keys("mat");
    assert_matches_reference("table-of-contents-at-200-percent", &window.picture());
    window.press("escape");
    window.press("ctrl-g");
    assert_matches_reference("position-box-at-200-percent", &window.picture());
    window.press("escape");
    window.press("'");
    assert_matches_reference("position-box-with-marks-at-200-percent", &window.picture());
}

#[test]
fn recent_books_and_pending_key_follow_scale() {
    let mut window = at_largest_scale(USUAL_WINDOW, BOOK);
    window.type_keys("b/t");
    assert_matches_reference("recent-books-at-200-percent", &window.picture());
    window.press("escape");
    window.press("escape");
    window.type_keys("12g");
    assert_matches_reference("count-and-pending-key-at-200-percent", &window.picture());
}

#[test]
fn link_labels_follow_scale_and_page_stays() {
    for (text, name) in [
        (LARGEST_SCALE, "link-labels-at-200-percent"),
        (SMALLEST_SCALE, "link-labels-at-80-percent"),
    ] {
        let mut window =
            TestWindow::open_in_window_with_config_file(USUAL_WINDOW, BOOK_WITH_LINKS, text);
        let page = TestWindow::open(BOOK_WITH_LINKS).picture();
        assert!(window.picture() == page);
        window.press("f");
        assert_matches_reference(name, &window.picture());
    }
}

#[test]
fn link_labels_side_by_side_stay_apart_at_200_percent() {
    let mut window = at_largest_scale(USUAL_WINDOW, BOOK_WITH_LINKS_SIDE_BY_SIDE);
    window.press("f");
    assert_matches_reference("link-labels-side-by-side-at-200-percent", &window.picture());
}

#[test]
fn link_label_on_first_line_stays_inside_window() {
    let mut window = TestWindow::open_in_window_with_config_file(
        size(px(900.0), px(480.0)),
        BOOK_WITH_LINKS,
        "interface_scale = 200\nvertical_margin = 0\ntext_size = 40\n",
    );
    window.press("j");
    window.press("f");
    assert_matches_reference("link-label-on-first-line-at-200-percent", &window.picture());
}

#[test]
fn long_command_and_its_error_stay_inside_window_at_200_percent() {
    let mut window = at_largest_scale(USUAL_WINDOW, BOOK);
    window.type_text(LONG_COMMAND);
    assert_matches_reference("long-command-at-200-percent", &window.picture());
    window.press("enter");
    assert_matches_reference("long-command-error-at-200-percent", &window.picture());
}

#[test]
fn long_error_goes_on_in_next_lines_and_stays_inside_window() {
    for (window_size, name) in [
        (USUAL_WINDOW, "long-error-at-200-percent"),
        (
            size(px(420.0), px(200.0)),
            "long-error-at-200-percent-in-small-window",
        ),
    ] {
        let mut window = TestWindow::open_in_window_with_config_file(
            window_size,
            BOOK,
            "interface_scale = 200\nreading_font = \"No Font Of The System Has This Name\"\n",
        );
        assert_matches_reference(name, &window.picture());
    }
}
