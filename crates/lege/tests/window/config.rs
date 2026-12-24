use std::time::Duration;

use session::{Start, Theme};

use crate::test_book;
use crate::test_window::TestWindow;

const WRITE_WAIT: Duration = Duration::from_secs(1);
const TOP_LEFT_CORNER: (u32, u32) = (0, 0);

fn open_with_config_file(text: &str) -> TestWindow {
    TestWindow::start_with_config_file(Start::Path(test_book::zipped("three-chapters")), text)
}

fn reload(window: &mut TestWindow) {
    window.type_keys(":reload");
    window.press("enter");
}

fn ground(window: &mut TestWindow) -> [u8; 4] {
    let (left, top) = TOP_LEFT_CORNER;
    window.picture().get_pixel(left, top).0
}

#[test]
fn reload_lays_page_out_for_new_settings_and_keeps_place() {
    let mut window = TestWindow::open("three-chapters");
    window.press("j");
    window.press("j");
    let third_page = window.page_lines();
    window.write_config_file("column_width = 40\nvertical_margin = 4\n");
    reload(&mut window);
    let narrow_column_page = window.page_lines();
    assert_ne!(narrow_column_page, third_page);
    assert_eq!(window.words(), "a page\n");
    window.write_config_file("");
    reload(&mut window);
    assert_eq!(window.page_lines(), third_page);
}

#[test]
fn page_is_laid_out_for_settings_from_start() {
    let mut with_defaults = TestWindow::open("three-chapters");
    let mut with_narrow_column = open_with_config_file("column_width = 40\n");
    assert_ne!(with_narrow_column.page_lines(), with_defaults.page_lines());
    reload(&mut with_defaults);
    with_narrow_column.write_config_file("");
    reload(&mut with_narrow_column);
    assert_eq!(with_narrow_column.page_lines(), with_defaults.page_lines());
}

#[test]
fn theme_colour_comes_from_config_file_and_reload_takes_new_one() {
    let mut window = open_with_config_file("[colours.dark]\nground = \"#102030\"\n");
    assert_eq!(ground(&mut window), [0x10, 0x20, 0x30, 0xff]);
    window.write_config_file("[colours.light]\nground = \"#405060\"\n");
    reload(&mut window);
    assert_eq!(ground(&mut window), [0x16, 0x18, 0x1c, 0xff]);
    window.press("ctrl-r");
    assert_eq!(ground(&mut window), [0x40, 0x50, 0x60, 0xff]);
}

#[test]
fn reading_font_measures_page_words() {
    let mut with_defaults = TestWindow::open("three-chapters");
    let mut with_another_font = open_with_config_file("reading_font = \"JetBrains Mono\"\n");
    assert_eq!(with_another_font.words(), "a page\n");
    assert_ne!(with_another_font.page_lines(), with_defaults.page_lines());
}

#[test]
fn font_that_system_lacks_falls_back_to_shipped_font_with_error() {
    let mut with_defaults = TestWindow::open("three-chapters");
    let mut with_no_such_font =
        open_with_config_file("line_spacing = 1.45\nreading_font = \"No Font Has This Name\"\n");
    assert_eq!(
        with_no_such_font.words(),
        "a page\ncommand box, error: config.toml line 2: the system has no font No Font Has This Name\n"
    );
    assert_eq!(with_no_such_font.page_lines(), with_defaults.page_lines());
}

#[test]
fn mistake_that_reload_finds_shows_in_command_box_until_next_key() {
    let mut window = TestWindow::open("three-chapters");
    let first_page = window.page_lines();
    window.write_config_file("column_width = 40\ncolum_width = 30\n");
    reload(&mut window);
    assert_eq!(
        window.words(),
        "a page\ncommand box, error: config.toml line 2: unknown setting colum_width\n"
    );
    assert_ne!(window.page_lines(), first_page);
    window.press("escape");
    assert_eq!(window.words(), "a page\n");
}

#[test]
fn interface_scale_sets_box_text_size() {
    let mut with_defaults = TestWindow::open("three-chapters");
    let mut with_large_interface = open_with_config_file("interface_scale = 200\n");
    with_defaults.press("?");
    with_large_interface.press("?");
    assert!(with_large_interface.light_pixel_share() > with_defaults.light_pixel_share());
}

#[test]
fn change_that_broken_file_kept_unsaved_is_saved_by_reload_after_repair() {
    let mut window = open_with_config_file("column_width = 40\ninterface_font = \"Inter\n");
    window.press("ctrl-r");
    window.press("+");
    let page = window.page_lines();
    window.wait(WRITE_WAIT);
    assert_eq!(
        window.words(),
        "a page\ncommand box, error: not saved: config.toml line 2: the file is not valid TOML\n"
    );
    window.write_config_file("interface_font = \"Inter\"\n");
    reload(&mut window);
    assert_eq!(window.words(), "a page\n");
    assert_eq!(
        window.config_file_text(),
        "interface_font = \"Inter\"\ntheme = \"light\"\ntext_size = 20\n"
    );
    let mut started_again = window.start_again();
    assert_eq!(started_again.theme(), Theme::Light);
    assert_eq!(started_again.page_lines(), page);
}
