use session::Start;

use crate::test_book;
use crate::test_reader::TestReader;

const TOP_LEFT_CORNER: (u32, u32) = (0, 0);

fn open_with_config_file(text: &str) -> TestReader {
    TestReader::start_with_config_file(Start::Path(test_book::zipped("three-chapters")), text)
}

fn reload(reader: &mut TestReader) {
    reader.type_keys(":reload");
    reader.press("enter");
}

fn ground_of_the_window(reader: &mut TestReader) -> [u8; 4] {
    let (left, top) = TOP_LEFT_CORNER;
    reader.picture_of_the_window().get_pixel(left, top).0
}

#[test]
fn reload_lays_the_page_out_for_the_new_settings_and_keeps_the_place() {
    let mut reader = TestReader::open("three-chapters");
    reader.press("j");
    reader.press("j");
    let third_page = reader.lines_of_the_page();
    reader.write_config_file("column_width = 40\nvertical_margin = 4\n");
    reload(&mut reader);
    let page_of_the_narrow_column = reader.lines_of_the_page();
    assert_ne!(page_of_the_narrow_column, third_page);
    assert_eq!(reader.words_of_the_window(), "a page\n");
    reader.write_config_file("");
    reload(&mut reader);
    assert_eq!(reader.lines_of_the_page(), third_page);
}

#[test]
fn the_page_is_laid_out_for_the_settings_from_the_start() {
    let mut with_defaults = TestReader::open("three-chapters");
    let mut with_a_narrow_column = open_with_config_file("column_width = 40\n");
    assert_ne!(
        with_a_narrow_column.lines_of_the_page(),
        with_defaults.lines_of_the_page()
    );
    reload(&mut with_defaults);
    with_a_narrow_column.write_config_file("");
    reload(&mut with_a_narrow_column);
    assert_eq!(
        with_a_narrow_column.lines_of_the_page(),
        with_defaults.lines_of_the_page()
    );
}

#[test]
fn a_colour_of_the_theme_comes_from_the_config_file_and_reload_takes_a_new_one() {
    let mut reader = open_with_config_file("[theme.dark]\nground = \"#102030\"\n");
    assert_eq!(ground_of_the_window(&mut reader), [0x10, 0x20, 0x30, 0xff]);
    reader.write_config_file("[theme.light]\nground = \"#405060\"\n");
    reload(&mut reader);
    assert_eq!(ground_of_the_window(&mut reader), [0x16, 0x18, 0x1c, 0xff]);
    reader.press("ctrl-r");
    assert_eq!(ground_of_the_window(&mut reader), [0x40, 0x50, 0x60, 0xff]);
}

#[test]
fn the_reading_font_measures_the_words_of_the_page() {
    let mut with_defaults = TestReader::open("three-chapters");
    let mut with_another_font = open_with_config_file("reading_font = \"JetBrains Mono\"\n");
    assert_eq!(with_another_font.words_of_the_window(), "a page\n");
    assert_ne!(
        with_another_font.lines_of_the_page(),
        with_defaults.lines_of_the_page()
    );
}

#[test]
fn a_font_that_the_system_lacks_falls_back_to_the_shipped_font_with_an_error() {
    let mut with_defaults = TestReader::open("three-chapters");
    let mut with_no_such_font =
        open_with_config_file("line_spacing = 1.45\nreading_font = \"No Font Has This Name\"\n");
    assert_eq!(
        with_no_such_font.words_of_the_window(),
        "a page\ncommand box, error: config.toml line 2: the system has no font No Font Has This Name\n"
    );
    assert_eq!(
        with_no_such_font.lines_of_the_page(),
        with_defaults.lines_of_the_page()
    );
}

#[test]
fn a_mistake_that_reload_finds_shows_in_the_command_box_until_the_next_key() {
    let mut reader = TestReader::open("three-chapters");
    let first_page = reader.lines_of_the_page();
    reader.write_config_file("column_width = 40\ncolum_width = 30\n");
    reload(&mut reader);
    assert_eq!(
        reader.words_of_the_window(),
        "a page\ncommand box, error: config.toml line 2: unknown setting colum_width\n"
    );
    assert_ne!(reader.lines_of_the_page(), first_page);
    reader.press("escape");
    assert_eq!(reader.words_of_the_window(), "a page\n");
}

#[test]
fn the_interface_text_size_sets_the_size_of_the_text_of_a_box() {
    let mut with_defaults = TestReader::open("three-chapters");
    let mut with_large_text = open_with_config_file("interface_text_size = 20\n");
    with_defaults.press("?");
    with_large_text.press("?");
    assert!(
        with_large_text.share_of_pixels_lighter_than_the_ground()
            > with_defaults.share_of_pixels_lighter_than_the_ground()
    );
}
