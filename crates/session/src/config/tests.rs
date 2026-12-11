use layout::Pixels;

use super::{
    Colour, FontFamiliesOfTheSystem, FontFamily, ReadConfig, Settings, default_config_file, read,
};
use crate::Theme;

const DEFAULT_CONFIG_FILE: &str = r##"reading_font = "Literata"
interface_font = "Inter"
code_font = "JetBrains Mono"
interface_text_size = 14      # px, before the display's scale
line_spacing = 1.45
column_width = 66             # characters
vertical_margin = 2           # lines

[theme.dark]
ground = "#16181c"
text = "#d6d3cc"
grey_text = "#9197a1"
box_fill = "#1c1f25"
hairline = "#3a3f4a"
selected_row = "#262a32"
accent = "#e0a458"
other_matches = "#5c4826"
error = "#e27d60"
epub_icon = "#7fb0e0"

[theme.light]
ground = "#d3ccbc"
text = "#2b2722"
grey_text = "#5e574b"
box_fill = "#c7bfad"
hairline = "#a39a86"
selected_row = "#b8af9b"
accent = "#a8690a"
other_matches = "#c9b27a"
error = "#a23b1f"
epub_icon = "#2f6ea8"
"##;

fn read_with_no_font_of_the_system(text: &str) -> ReadConfig {
    read(text, &FontFamiliesOfTheSystem::default())
}

fn settings_of(text: &str) -> Settings {
    let read_config = read_with_no_font_of_the_system(text);
    assert_eq!(read_config.first_mistake, None, "{text}");
    read_config.settings
}

fn first_mistake_of(text: &str) -> String {
    let read_config = read_with_no_font_of_the_system(text);
    read_config.first_mistake.unwrap().to_string()
}

#[test]
fn the_default_config_file_holds_every_setting_with_its_default() {
    assert_eq!(default_config_file(), DEFAULT_CONFIG_FILE);
}

#[test]
fn the_default_config_file_reads_back_as_the_defaults() {
    assert_eq!(settings_of(&default_config_file()), Settings::default());
}

#[test]
fn every_line_of_the_default_config_file_is_read() {
    let changed = default_config_file()
        .replace("Literata", "Inter")
        .replace("\"Inter\"\ncode", "\"JetBrains Mono\"\ncode")
        .replace("code_font = \"JetBrains Mono\"", "code_font = \"Literata\"")
        .replace("= 14", "= 16")
        .replace("1.45", "1.5")
        .replace("66", "50")
        .replace("= 2 ", "= 3 ")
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
    assert_eq!(settings.interface_text_size, Pixels(16.0));
    assert_eq!(settings.line_spacing, 1.5);
    assert_eq!(settings.column_width_in_characters, 50);
    assert_eq!(settings.vertical_margin_in_lines, 3.0);
    for theme in [Theme::Dark, Theme::Light] {
        let colours = settings.colours_of(theme);
        let default_colours = defaults.colours_of(theme);
        let pairs = [
            (colours.ground, default_colours.ground),
            (colours.text, default_colours.text),
            (colours.grey_text, default_colours.grey_text),
            (colours.box_fill, default_colours.box_fill),
            (colours.hairline, default_colours.hairline),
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
fn an_empty_file_gives_every_default() {
    assert_eq!(settings_of(""), Settings::default());
}

#[test]
fn one_colour_of_one_theme_is_overridden_on_its_own() {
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
fn a_colour_is_written_as_rrggbb_only() {
    for written in ["\"#abc\"", "\"a8690a\"", "\"#a8690a80\"", "\"amber\"", "7"] {
        let text = format!("[theme.dark]\nground = \"#000000\"\naccent = {written}\n");
        let read_config = read_with_no_font_of_the_system(&text);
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
fn a_bad_value_keeps_its_default_and_every_valid_entry_applies() {
    let read_config = read_with_no_font_of_the_system(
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
            vertical_margin_in_lines: 1.0,
            ..Settings::default()
        }
    );
}

#[test]
fn the_first_bad_line_is_named_whatever_the_names_of_the_settings() {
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
fn an_unknown_name_is_a_mistake() {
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
        first_mistake_of("text_size = 20\n"),
        "config.toml line 1: unknown setting text_size"
    );
}

#[test]
fn a_number_outside_its_limits_is_a_mistake() {
    assert_eq!(
        first_mistake_of("column_width = 5\n"),
        "config.toml line 1: column_width must be from 20 to 200"
    );
    assert_eq!(
        first_mistake_of("line_spacing = 0.5\n"),
        "config.toml line 1: line_spacing must be from 1 to 3"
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
fn the_column_width_is_a_whole_number_and_the_other_numbers_take_a_fraction() {
    assert_eq!(
        first_mistake_of("column_width = 60.5\n"),
        "config.toml line 1: column_width must be a whole number"
    );
    let settings = settings_of("vertical_margin = 1.5\ninterface_text_size = 13.5\n");
    assert_eq!(settings.vertical_margin_in_lines, 1.5);
    assert_eq!(settings.interface_text_size, Pixels(13.5));
}

#[test]
fn a_font_must_be_a_name_that_the_system_has() {
    assert_eq!(
        first_mistake_of("reading_font = 12\n"),
        "config.toml line 1: reading_font must be the name of a font"
    );
    let known = FontFamiliesOfTheSystem(vec!["Charter".to_string()]);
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
fn a_file_that_is_not_toml_gives_every_default_and_names_the_line() {
    let read_config = read_with_no_font_of_the_system("column_width = 30\nline_spacing = = 2\n");
    assert_eq!(read_config.settings, Settings::default());
    assert_eq!(
        read_config.first_mistake.unwrap().to_string(),
        "config.toml line 2: the file is not valid TOML"
    );
}
