use layout::{CharacterWidths, LineHeights, Pixels};

use super::{
    Colour, Config, FontFamily, ReadConfig, Settings, SystemFontFamilies, default_config_file, read,
};
use crate::test_session::{
    TestSession, config_folder_of, test_book, test_folder, test_time, write_config_file,
};
use crate::{Start, Theme};

const DEFAULT_CONFIG_FILE: &str = r##"text_size = 18
reading_font = "Literata"
interface_font = "Inter"
code_font = "JetBrains Mono"
interface_text_size = 14
line_spacing = 1.45
column_width = 66
vertical_margin = 2

[theme.dark]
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

[theme.light]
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
    read(text, &SystemFontFamilies::default())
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
        .replace("Literata", "Inter")
        .replace("\"Inter\"\ncode", "\"JetBrains Mono\"\ncode")
        .replace("code_font = \"JetBrains Mono\"", "code_font = \"Literata\"")
        .replace("= 18", "= 24")
        .replace("= 14", "= 16")
        .replace("1.45", "1.5")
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
    assert_eq!(settings.reading_font, FontFamily("Inter".to_string()));
    assert_eq!(
        settings.interface_font,
        FontFamily("JetBrains Mono".to_string())
    );
    assert_eq!(settings.code_font, FontFamily("Literata".to_string()));
    assert_eq!(settings.text_size, Pixels(24.0));
    assert_eq!(settings.interface_text_size, Pixels(16.0));
    assert_eq!(settings.line_spacing, 1.5);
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
    let settings = settings_of("[theme.light]\naccent = \"#0a1B2c\"\n");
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
        let text = format!("[theme.dark]\nground = \"#000000\"\naccent = {written}\n");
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
            line_spacing: 2.0,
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
        first_mistake_of("[theme.dark]\naccent = 1\n\n[theme.light]\naccent = 1\n"),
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
        first_mistake_of("[theme.sepia]\nground = \"#000000\"\n"),
        "config.toml line 1: unknown setting theme.sepia"
    );
    assert_eq!(
        first_mistake_of("[theme.dark]\npdf_icon = \"#000000\"\n"),
        "config.toml line 2: unknown setting theme.dark.pdf_icon"
    );
    assert_eq!(
        first_mistake_of("font_size = 20\n"),
        "config.toml line 1: unknown setting font_size"
    );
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
        first_mistake_of("interface_text_size = 40\n"),
        "config.toml line 1: interface_text_size must be from 10 to 20"
    );
    assert_eq!(
        first_mistake_of("vertical_margin = -1\n"),
        "config.toml line 1: vertical_margin must be from 0 to 10"
    );
    assert_eq!(
        first_mistake_of("line_spacing = nan\n"),
        "config.toml line 1: line_spacing must be a number"
    );
}

#[test]
fn column_width_is_whole_number_and_other_numbers_take_fraction() {
    assert_eq!(
        first_mistake_of("column_width = 60.5\n"),
        "config.toml line 1: column_width must be a whole number"
    );
    let settings = settings_of("vertical_margin = 1.5\ninterface_text_size = 13.5\n");
    assert_eq!(settings.vertical_margin, LineHeights(1.5));
    assert_eq!(settings.interface_text_size, Pixels(13.5));
}

#[test]
fn font_must_be_name_that_system_has() {
    assert_eq!(
        first_mistake_of("reading_font = 12\n"),
        "config.toml line 1: reading_font must be the name of a font"
    );
    let known = SystemFontFamilies(vec!["Charter".to_string()]);
    let read_config = read(
        "reading_font = \"Charter\"\ninterface_font = \"Charte\"\n",
        &known,
    );
    assert_eq!(
        read_config.first_mistake.unwrap().to_string(),
        "config.toml line 2: the system has no font Charte"
    );
    assert_eq!(
        read_config.settings,
        Settings {
            reading_font: FontFamily("Charter".to_string()),
            ..Settings::default()
        }
    );
}

#[test]
fn file_that_is_not_toml_gives_every_default_and_names_line() {
    let read_config = read_with_no_system_font("column_width = 30\nline_spacing = = 2\n");
    assert_eq!(read_config.settings, Settings::default());
    assert_eq!(
        read_config.first_mistake.unwrap().to_string(),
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
        reading_font: FontFamily("Charter".to_string()),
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
        "interface_font = \"Literata\"\ninterface_text_size = 16\n[theme.dark]\naccent = \"#000000\"\n",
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
    assert_eq!(settings.line_spacing, 2.0);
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
fn system_font_is_taken_and_missing_font_falls_back_to_shipped_font() {
    let data_folder = test_folder::empty();
    write_config_file(
        &data_folder,
        "reading_font = \"A Font Of The System\"\ncode_font = \"No Such Font\"\n",
    );
    let session = TestSession::start(Start::LastBook, &data_folder);
    let settings = session.view().settings;
    assert_eq!(settings.reading_font.0, "A Font Of The System");
    assert_eq!(settings.code_font.0, "JetBrains Mono");
    assert_eq!(
        session.command_box(),
        "error: config.toml line 2: the system has no font No Such Font"
    );
}
