use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::time::Duration;

use layout::{CharacterWidths, LineHeights, LineSpacing, LongWords, ParagraphAlignment, Pixels};

use super::{
    Colour, Config, FontFamily, PictureBrightness, ReadConfig, Settings, SystemFontFamilies,
    default_config_file, read,
};
use crate::test_session::{
    TestSession, WINDOW, config_file_text, config_folder_of, test_book, test_folder, test_time,
    write_config_file,
};
use crate::{Event, InterfaceScale, Key, Start, Theme};

const WAIT_BEFORE_WRITE: Duration = Duration::from_secs(1);
const BROKEN_CONFIG_FILE: &str = "column_width = 50\nreading_font = \"Inter\n";
const NOT_SAVED: &str = "error: not saved: config.toml line 2: the file is not valid TOML";

const DEFAULT_CONFIG_FILE: &str = r##"theme = "dark"
text_size = 18
reading_font = "book"
code_font = "book"
line_spacing = "book"
alignment = "book"
long_words = "split"
column_width = 66
vertical_margin = 2
pictures = "dimmed"
interface_font = "Inter"
interface_scale = 100

[colours.dark]
ground = "#16181c"
text = "#d6d3cc"
grey_text = "#9197a1"
grey_ground = "#2d2e31"
box_fill = "#1c1f25"
grey_fill = "#3a3f4a"
selected_row = "#262a32"
accent = "#e0a458"
other_matches = "#5c4826"
error = "#e27d60"
book_icon = "#7fb0e0"

[colours.light]
ground = "#d3ccbc"
text = "#2b2722"
grey_text = "#5e574b"
grey_ground = "#bfb8aa"
box_fill = "#c7bfad"
grey_fill = "#a39a86"
selected_row = "#b8af9b"
accent = "#a8690a"
other_matches = "#c9b27a"
error = "#a23b1f"
book_icon = "#2f6ea8"
"##;

fn read_with_no_system_font(text: &str) -> ReadConfig {
    read(text, &SystemFontFamilies::default()).unwrap()
}

fn settings_of(text: &str) -> Settings {
    let read_config = read_with_no_system_font(text);
    assert_eq!(read_config.first_mistake, None, "{text}");
    read_config.settings
}

fn first_mistake_of(text: &str) -> String {
    let read_config = read_with_no_system_font(text);
    read_config.first_mistake.unwrap().to_string()
}

#[test]
fn default_config_file_holds_every_setting_with_its_default() {
    assert_eq!(default_config_file(), DEFAULT_CONFIG_FILE);
}

#[test]
fn default_config_file_reads_back_as_defaults() {
    assert_eq!(settings_of(&default_config_file()), Settings::default());
}

#[test]
fn every_line_in_default_config_file_is_read() {
    let changed = default_config_file()
        .replace("theme = \"dark\"", "theme = \"light\"")
        .replace("\"dimmed\"", "\"full\"")
        .replace(
            "interface_font = \"Inter\"",
            "interface_font = \"JetBrains Mono\"",
        )
        .replace("reading_font = \"book\"", "reading_font = \"Inter\"")
        .replace("code_font = \"book\"", "code_font = \"Literata\"")
        .replace("= 18", "= 24")
        .replace("= 100", "= 125")
        .replace("line_spacing = \"book\"", "line_spacing = 1.5")
        .replace("alignment = \"book\"", "alignment = \"uneven\"")
        .replace("\"split\"", "\"whole\"")
        .replace("66", "50")
        .replace("vertical_margin = 2", "vertical_margin = 3")
        .replace("\"#", "\"#0");
    let changed: String = changed
        .lines()
        .map(|line| match line.split_once("\"#0") {
            Some((entry, colour)) => format!("{entry}\"#0{}\"\n", &colour[..5]),
            None => format!("{line}\n"),
        })
        .collect();
    let settings = settings_of(&changed);
    let defaults = Settings::default();
    assert_eq!(settings.theme, Theme::Light);
    assert_eq!(settings.pictures, PictureBrightness::Full);
    assert_eq!(
        settings.picked_reading_font,
        Some(FontFamily("Inter".to_string()))
    );
    assert_eq!(
        settings.interface_font,
        FontFamily("JetBrains Mono".to_string())
    );
    assert_eq!(
        settings.picked_code_font,
        Some(FontFamily("Literata".to_string()))
    );
    assert_eq!(settings.text_size, Pixels(24.0));
    assert_eq!(settings.interface_scale, InterfaceScale(125.0));
    assert_eq!(settings.line_spacing, LineSpacing::InEveryBook(1.5));
    assert_eq!(settings.picked_alignment, Some(ParagraphAlignment::Uneven));
    assert_eq!(settings.long_words, LongWords::Whole);
    assert_eq!(settings.column_width, CharacterWidths(50));
    assert_eq!(settings.vertical_margin, LineHeights(3.0));
    for theme in [Theme::Dark, Theme::Light] {
        let colours = settings.colours_of(theme);
        let default_colours = defaults.colours_of(theme);
        let pairs = [
            (colours.ground, default_colours.ground),
            (colours.text, default_colours.text),
            (colours.grey_text, default_colours.grey_text),
            (colours.grey_ground, default_colours.grey_ground),
            (colours.box_fill, default_colours.box_fill),
            (colours.grey_fill, default_colours.grey_fill),
            (colours.selected_row, default_colours.selected_row),
            (colours.accent, default_colours.accent),
            (colours.other_matches, default_colours.other_matches),
            (colours.error, default_colours.error),
            (colours.book_icon, default_colours.book_icon),
        ];
        for (colour, default_colour) in pairs {
            assert_ne!(colour, default_colour, "{theme:?}");
        }
    }
}

#[test]
fn empty_file_gives_every_default() {
    assert_eq!(settings_of(""), Settings::default());
}

#[test]
fn one_colour_in_one_theme_is_overridden_on_its_own() {
    let settings = settings_of("[colours.light]\naccent = \"#0a1B2c\"\n");
    let accent = Colour {
        red: 0x0a,
        green: 0x1b,
        blue: 0x2c,
    };
    let defaults = Settings::default();
    assert_eq!(settings.light_theme.accent, accent);
    assert_eq!(settings.dark_theme, defaults.dark_theme);
    assert_eq!(
        Settings {
            light_theme: defaults.light_theme,
            ..settings
        },
        defaults
    );
}

#[test]
fn colour_is_written_as_rrggbb_only() {
    for written in ["\"#abc\"", "\"a8690a\"", "\"#a8690a80\"", "\"amber\"", "7"] {
        let text = format!("[colours.dark]\nground = \"#000000\"\naccent = {written}\n");
        let read_config = read_with_no_system_font(&text);
        assert_eq!(
            read_config.first_mistake.unwrap().to_string(),
            "config.toml line 3: accent must be a colour written as #rrggbb",
            "{written}"
        );
        assert_eq!(
            read_config.settings.dark_theme.accent,
            Settings::default().dark_theme.accent
        );
        assert_eq!(
            read_config.settings.dark_theme.ground,
            Colour {
                red: 0,
                green: 0,
                blue: 0
            }
        );
    }
}

#[test]
fn bad_value_keeps_its_default_and_every_valid_entry_applies() {
    let read_config = read_with_no_system_font(
        "line_spacing = 2\ncolumn_width = \"wide\"\nvertical_margin = 1\n",
    );
    assert_eq!(
        read_config.first_mistake.unwrap().to_string(),
        "config.toml line 2: column_width must be a number"
    );
    assert_eq!(
        read_config.settings,
        Settings {
            line_spacing: LineSpacing::InEveryBook(2.0),
            vertical_margin: LineHeights(1.0),
            ..Settings::default()
        }
    );
}

#[test]
fn first_bad_line_is_named_whatever_its_setting() {
    assert_eq!(
        first_mistake_of("vertical_margin = true\ncolumn_width = \"wide\"\n"),
        "config.toml line 1: vertical_margin must be a number"
    );
    assert_eq!(
        first_mistake_of("[colours.dark]\naccent = 1\n\n[colours.light]\naccent = 1\n"),
        "config.toml line 2: accent must be a colour written as #rrggbb"
    );
}

#[test]
fn unknown_name_is_mistake() {
    assert_eq!(
        first_mistake_of("colum_width = 30\n"),
        "config.toml line 1: unknown setting colum_width"
    );
    assert_eq!(
        first_mistake_of("[colours.sepia]\nground = \"#000000\"\n"),
        "config.toml line 1: unknown setting colours.sepia"
    );
    assert_eq!(
        first_mistake_of("[colours.dark]\npdf_icon = \"#000000\"\n"),
        "config.toml line 2: unknown setting colours.dark.pdf_icon"
    );
    assert_eq!(
        first_mistake_of("font_size = 20\n"),
        "config.toml line 1: unknown setting font_size"
    );
}

#[test]
fn theme_is_dark_or_light() {
    assert_eq!(settings_of("theme = \"light\"\n").theme, Theme::Light);
    assert_eq!(settings_of("theme = \"dark\"\n").theme, Theme::Dark);
    for wrong in ["theme = \"sepia\"\n", "theme = 1\n", "[theme.dark]\n"] {
        assert_eq!(
            first_mistake_of(wrong),
            "config.toml line 1: theme must be dark or light"
        );
    }
}

#[test]
fn pictures_are_dimmed_or_full() {
    let pictures_of = |text| settings_of(text).pictures;
    assert_eq!(
        pictures_of("pictures = \"full\"\n"),
        PictureBrightness::Full
    );
    assert_eq!(
        pictures_of("pictures = \"dimmed\"\n"),
        PictureBrightness::Dimmed
    );
    for wrong in ["pictures = \"bright\"\n", "pictures = true\n"] {
        assert_eq!(
            first_mistake_of(wrong),
            "config.toml line 1: pictures must be dimmed or full"
        );
    }
}

#[test]
fn wrong_alignment_and_long_words_name_their_values() {
    for wrong in ["\"left\"", "true", "1"] {
        assert_eq!(
            first_mistake_of(&format!("alignment = {wrong}\n")),
            "config.toml line 1: alignment must be book, justified or uneven"
        );
        assert_eq!(
            first_mistake_of(&format!("long_words = {wrong}\n")),
            "config.toml line 1: long_words must be whole or split"
        );
    }
}

#[test]
fn number_outside_its_limits_is_mistake() {
    assert_eq!(
        first_mistake_of("column_width = 5\n"),
        "config.toml line 1: column_width must be from 20 to 200"
    );
    assert_eq!(
        first_mistake_of("line_spacing = 0.5\n"),
        "config.toml line 1: line_spacing must be from 1 to 3"
    );
    assert_eq!(
        first_mistake_of("text_size = 42\n"),
        "config.toml line 1: text_size must be from 10 to 40"
    );
    assert_eq!(
        first_mistake_of("interface_scale = 210\n"),
        "config.toml line 1: interface_scale must be from 80 to 200"
    );
    assert_eq!(
        first_mistake_of("vertical_margin = -1\n"),
        "config.toml line 1: vertical_margin must be from 0 to 10"
    );
    assert_eq!(
        first_mistake_of("line_spacing = nan\n"),
        "config.toml line 1: line_spacing must be a number"
    );
    for wrong in ["\"wide\"", "true", "[1.2]"] {
        assert_eq!(
            first_mistake_of(&format!("line_spacing = {wrong}\n")),
            "config.toml line 1: line_spacing must be book or a number"
        );
    }
}

#[test]
fn column_width_is_whole_number_and_other_numbers_take_fraction() {
    assert_eq!(
        first_mistake_of("column_width = 60.5\n"),
        "config.toml line 1: column_width must be a whole number"
    );
    let settings = settings_of("vertical_margin = 1.5\ninterface_scale = 112.5\n");
    assert_eq!(settings.vertical_margin, LineHeights(1.5));
    assert_eq!(settings.interface_scale, InterfaceScale(112.5));
}

#[test]
fn font_must_be_name_that_system_has() {
    for name in ["reading_font", "code_font"] {
        assert_eq!(
            first_mistake_of(&format!("{name} = 12\n")),
            format!("config.toml line 1: {name} must be book or the name of a font")
        );
    }
    let known = SystemFontFamilies(vec!["Charter".to_string()]);
    let read_config = read(
        "reading_font = \"Charter\"\ninterface_font = \"Charte\"\n",
        &known,
    )
    .unwrap();
    assert_eq!(
        read_config.first_mistake.unwrap().to_string(),
        "config.toml line 2: the system has no font Charte"
    );
    assert_eq!(
        read_config.settings,
        Settings {
            picked_reading_font: Some(FontFamily("Charter".to_string())),
            ..Settings::default()
        }
    );
}

#[test]
fn file_that_is_not_toml_gives_every_default_and_names_line() {
    let data_folder = test_folder::empty();
    write_config_file(&data_folder, "column_width = 30\nline_spacing = = 2\n");
    let (config, mistake) = Config::read_in(
        &config_folder_of(&data_folder),
        SystemFontFamilies::default(),
    );
    assert_eq!(*config.settings(), Settings::default());
    assert_eq!(
        mistake.unwrap().to_string(),
        "config.toml line 2: the file is not valid TOML"
    );
}

#[test]
fn reload_reads_file_again_with_same_folder_and_fonts() {
    let data_folder = test_folder::empty();
    let folder = config_folder_of(&data_folder);
    let font_families = SystemFontFamilies(vec!["Charter".to_string()]);
    let (mut config, mistake) = Config::read_in(&folder, font_families);
    assert_eq!(mistake, None);
    assert_eq!(*config.settings(), Settings::default());
    write_config_file(
        &data_folder,
        "reading_font = \"Charter\"\ncolumn_width = 5\n",
    );
    assert_eq!(
        config.reload().unwrap().to_string(),
        "config.toml line 2: column_width must be from 20 to 200"
    );
    let with_system_font = Settings {
        picked_reading_font: Some(FontFamily("Charter".to_string())),
        ..Settings::default()
    };
    assert_eq!(*config.settings(), with_system_font);
    std::fs::remove_file(folder.join("config.toml")).unwrap();
    assert_eq!(config.reload(), None);
    assert_eq!(*config.settings(), Settings::default());
}

#[test]
fn reload_that_changes_no_layout_setting_keeps_page_as_it_was() {
    let mut session = TestSession::open();
    session.press("j");
    let before = session.view();
    write_config_file(
        &session.data_folder,
        "interface_font = \"Literata\"\ninterface_scale = 125\n[colours.dark]\naccent = \"#000000\"\n",
    );
    session.run("reload");
    let after = session.view();
    assert_ne!(after.settings, before.settings);
    assert!(after.page == before.page);
}

#[test]
fn reload_lays_book_out_again_for_each_layout_setting() {
    for changed_setting in [
        "text_size = 24",
        "reading_font = \"Inter\"",
        "code_font = \"Inter\"",
        "line_spacing = 2",
        "column_width = 30",
        "vertical_margin = 5",
    ] {
        let mut session = TestSession::open();
        let page_before = session.view().page;
        write_config_file(&session.data_folder, changed_setting);
        session.run("reload");
        assert_eq!(session.command_box(), "closed", "{changed_setting}");
        assert!(session.view().page != page_before, "{changed_setting}");
    }
}

#[test]
fn config_file_sets_column_width_from_start() {
    let data_folder = test_folder::empty();
    let book_path = test_book::zipped("three-chapters");
    let widest_line = |session: &TestSession| {
        let lengths = session.lines().into_iter().map(|line| line.chars().count());
        lengths.max().unwrap()
    };
    let with_defaults = TestSession::open_at(&book_path, &data_folder, test_time());
    write_config_file(&data_folder, "column_width = 30\n");
    let with_narrow_column = TestSession::open_at(&book_path, &data_folder, test_time());
    assert!(widest_line(&with_defaults) > 30);
    assert!(widest_line(&with_narrow_column) <= 30);
    assert_eq!(with_narrow_column.command_box(), "closed");
}

#[test]
fn reload_reads_config_file_again_and_keeps_place() {
    let mut session = TestSession::open();
    session.press("jj");
    let place = session.place();
    let lines_before = session.lines();
    write_config_file(
        &session.data_folder,
        "column_width = 30\nline_spacing = 2\n",
    );
    session.run("reload");
    assert_eq!(session.command_box(), "closed");
    assert_eq!(session.place(), place);
    assert!(session.view().page.unwrap().start() <= place.distance_from_chapter_start);
    assert!(session.lines().len() < lines_before.len());
    std::fs::remove_file(config_folder_of(&session.data_folder).join("config.toml")).unwrap();
    session.run("reload");
    assert_eq!(session.place(), place);
    assert_eq!(session.lines(), lines_before);
}

#[test]
fn config_file_mistake_shows_at_start_and_costs_only_its_own_entry() {
    let data_folder = test_folder::empty();
    write_config_file(
        &data_folder,
        "line_spacing = 2\ncolumn_width = \"wide\"\nvertical_margin = 1\n",
    );
    let session = TestSession::open_at(
        &test_book::zipped("three-chapters"),
        &data_folder,
        test_time(),
    );
    assert_eq!(
        session.command_box(),
        "error: config.toml line 2: column_width must be a number"
    );
    let settings = session.view().settings;
    assert_eq!(settings.line_spacing, LineSpacing::InEveryBook(2.0));
    assert_eq!(settings.column_width, CharacterWidths(66));
    assert_eq!(settings.vertical_margin, LineHeights(1.0));
}

#[test]
fn reload_shows_mistake_as_start_does_and_next_key_removes_it() {
    let mut session = TestSession::open();
    write_config_file(&session.data_folder, "colum_width = 30\n");
    session.run("reload");
    assert_eq!(
        session.command_box(),
        "error: config.toml line 1: unknown setting colum_width"
    );
    session.press("j");
    assert_eq!(session.command_box(), "closed");
}

#[test]
fn book_error_shows_before_config_file_mistake() {
    let data_folder = test_folder::empty();
    write_config_file(&data_folder, "colum_width = 30\n");
    let missing = data_folder.join("missing.epub");
    let session = TestSession::start(Start::Path(missing), &data_folder);
    assert_eq!(session.command_box(), "error: no such file");
}

#[test]
fn system_font_is_taken_and_missing_font_falls_back_to_that_of_book() {
    let data_folder = test_folder::empty();
    write_config_file(
        &data_folder,
        "reading_font = \"A Font Of The System\"\ncode_font = \"No Such Font\"\n",
    );
    let session = TestSession::start(Start::LastBook, &data_folder);
    let settings = session.view().settings;
    assert_eq!(
        settings.picked_reading_font,
        Some(FontFamily("A Font Of The System".to_string()))
    );
    assert_eq!(settings.picked_code_font, None);
    assert_eq!(
        session.command_box(),
        "error: config.toml line 2: the system has no font No Such Font"
    );
}

fn started_with(config_file: &str) -> TestSession {
    let data_folder = test_folder::empty();
    write_config_file(&data_folder, config_file);
    let book_path = test_book::zipped("three-chapters");
    TestSession::open_at(&book_path, &data_folder, test_time())
}

fn saved_text(session: &TestSession) -> String {
    config_file_text(&session.data_folder).unwrap()
}

#[test]
fn ctrl_r_saves_theme_in_config_file_for_every_book() {
    let mut session = TestSession::open();
    assert_eq!(session.view().settings.theme, Theme::Dark);
    session.press_control('r');
    assert_eq!(session.view().settings.theme, Theme::Light);
    session.wait(WAIT_BEFORE_WRITE);
    assert_eq!(saved_text(&session), "theme = \"light\"\n");
    let other_book = session.open_another_book(&test_book::zipped("page-structure"));
    assert_eq!(other_book.view().settings.theme, Theme::Light);
    session.press_control('r');
    session.wait(WAIT_BEFORE_WRITE);
    assert_eq!(saved_text(&session), "");
}

#[test]
fn saved_state_holds_only_books() {
    let session = TestSession::start(Start::LastBook, &test_folder::empty());
    let mut session = session.open_another_book(&test_book::zipped("three-chapters"));
    session.press_control('r');
    session.press("+jq");
    let mut names: Vec<_> = fs::read_dir(&session.data_folder)
        .unwrap()
        .map(|entry| entry.unwrap().file_name())
        .collect();
    names.sort();
    assert_eq!(names, ["books", "config"]);
}

#[test]
fn edit_by_hand_between_two_changes_stays() {
    let mut session = started_with("column_width = 50\n");
    session.press("+");
    session.wait(WAIT_BEFORE_WRITE);
    assert_eq!(saved_text(&session), "column_width = 50\ntext_size = 20\n");
    write_config_file(
        &session.data_folder,
        "# wide\ncolumn_width = 90\ntext_size = 30\n",
    );
    session.press_control('r');
    session.wait(WAIT_BEFORE_WRITE);
    assert_eq!(
        saved_text(&session),
        "# wide\ncolumn_width = 90\ntext_size = 30\ntheme = \"light\"\n"
    );
}

#[test]
fn change_that_broken_file_keeps_unsaved_is_told_once() {
    let mut session = started_with(BROKEN_CONFIG_FILE);
    session.press("+");
    assert_eq!(session.command_box(), "closed");
    session.wait(WAIT_BEFORE_WRITE);
    assert_eq!(session.command_box(), NOT_SAVED);
    assert_eq!(session.view().settings.text_size, Pixels(20.0));
    session.press("+");
    session.wait(WAIT_BEFORE_WRITE);
    assert_eq!(session.command_box(), "closed");
    assert_eq!(saved_text(&session), BROKEN_CONFIG_FILE);
    write_config_file(&session.data_folder, &format!("\n{BROKEN_CONFIG_FILE}"));
    session.press("+");
    session.wait(WAIT_BEFORE_WRITE);
    assert_eq!(
        session.command_box(),
        "error: not saved: config.toml line 3: the file is not valid TOML"
    );
}

#[test]
fn failed_save_waits_to_be_told_until_command_box_is_free() {
    let mut session = started_with(BROKEN_CONFIG_FILE);
    session.press("+:q");
    session.wait(WAIT_BEFORE_WRITE);
    assert_eq!(session.command_box(), ":q[uit]");
    session.press_key(Key::Escape);
    assert_eq!(session.command_box(), NOT_SAVED);
    session.press("j");
    assert_eq!(session.command_box(), "closed");
}

#[test]
fn failed_save_is_not_told_once_change_is_taken_back() {
    let mut session = started_with(BROKEN_CONFIG_FILE);
    session.press("+:smaller");
    session.wait(WAIT_BEFORE_WRITE);
    session.press_key(Key::Enter);
    assert_eq!(session.view().settings.text_size, Pixels(18.0));
    assert_eq!(session.command_box(), "closed");
}

#[test]
fn change_made_again_after_failed_save_is_tried_again() {
    let mut session = started_with(BROKEN_CONFIG_FILE);
    for _ in 0..2 {
        session.press_control('r');
        session.wait(WAIT_BEFORE_WRITE);
    }
    write_config_file(&session.data_folder, "column_width = 50\n");
    session.press_control('r');
    session.wait(WAIT_BEFORE_WRITE);
    assert_eq!(
        saved_text(&session),
        "column_width = 50\ntheme = \"light\"\n"
    );
}

#[test]
fn page_turns_do_not_try_failed_save_again() {
    let mut session = started_with(BROKEN_CONFIG_FILE);
    session.press("+");
    session.wait(WAIT_BEFORE_WRITE);
    write_config_file(&session.data_folder, "");
    session.press("j");
    session.wait(WAIT_BEFORE_WRITE);
    assert_eq!(saved_text(&session), "");
    session.press("q");
    assert_eq!(saved_text(&session), "text_size = 20\n");
}

#[test]
fn reload_of_broken_file_leaves_every_setting_as_it_is() {
    let mut session = started_with("column_width = 50\ntheme = \"light\"\ntext_size = 24\n");
    let settings = session.view().settings;
    write_config_file(&session.data_folder, BROKEN_CONFIG_FILE);
    session.run("reload");
    assert_eq!(session.view().settings, settings);
    assert_eq!(
        session.command_box(),
        "error: config.toml line 2: the file is not valid TOML"
    );
    assert_eq!(session.wake_at, None);
}

#[test]
fn reload_of_broken_file_tells_that_change_is_not_saved_and_repair_saves_it() {
    let mut session = started_with(BROKEN_CONFIG_FILE);
    session.press("+");
    session.wait(WAIT_BEFORE_WRITE);
    session.run("reload");
    assert_eq!(session.command_box(), NOT_SAVED);
    assert_eq!(session.view().settings.text_size, Pixels(20.0));
    write_config_file(&session.data_folder, "column_width = 50\ntext_size = 30\n");
    session.run("reload");
    assert_eq!(session.command_box(), "closed");
    assert_eq!(saved_text(&session), "column_width = 50\ntext_size = 20\n");
    let settings = session.view().settings;
    assert_eq!(settings.text_size, Pixels(20.0));
    assert_eq!(settings.column_width, CharacterWidths(50));
}

#[test]
fn reload_of_file_that_cannot_be_written_keeps_unsaved_change() {
    let mut session = started_with("column_width = 50\n");
    let file = config_folder_of(&session.data_folder).join("config.toml");
    let set_mode = |mode| fs::set_permissions(&file, fs::Permissions::from_mode(mode)).unwrap();
    set_mode(0o644);
    write_config_file(&session.data_folder, "column_width = 40\n");
    set_mode(0o444);
    session.press("+");
    session.wait(WAIT_BEFORE_WRITE);
    let not_saved = "error: not saved: config.toml cannot be written";
    assert_eq!(session.command_box(), not_saved);
    session.run("reload");
    assert_eq!(session.command_box(), not_saved);
    let settings = session.view().settings;
    assert_eq!(settings.text_size, Pixels(20.0));
    assert_eq!(settings.column_width, CharacterWidths(40));
    assert_eq!(session.wake_at, None);
    set_mode(0o644);
    session.press("q");
    assert_eq!(saved_text(&session), "column_width = 40\ntext_size = 20\n");
}

#[test]
fn change_in_empty_window_is_told_when_it_is_not_saved() {
    let data_folder = test_folder::empty();
    write_config_file(&data_folder, BROKEN_CONFIG_FILE);
    let mut session = TestSession::start(Start::LastBook, &data_folder);
    session.send(Event::Resized(WINDOW));
    session.press_control('r');
    session.wait(WAIT_BEFORE_WRITE);
    assert_eq!(session.command_box(), NOT_SAVED);
}
