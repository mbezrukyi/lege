use std::fmt;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use layout::Pixels;
use toml::de::{DeTable, DeValue};

use crate::{RequestsToTheWindow, Session, Theme};

const NAME_OF_THE_CONFIG_FILE: &str = "config.toml";
const DEFAULT_READING_FONT: &str = "Literata";
const DEFAULT_INTERFACE_FONT: &str = "Inter";
const DEFAULT_CODE_FONT: &str = "JetBrains Mono";
const SHIPPED_FONT_FAMILIES: [&str; 3] = [
    DEFAULT_READING_FONT,
    DEFAULT_INTERFACE_FONT,
    DEFAULT_CODE_FONT,
];
const DEFAULT_INTERFACE_TEXT_SIZE: Pixels = Pixels(14.0);
const DEFAULT_LINE_SPACING: f32 = 1.45;
const DEFAULT_COLUMN_WIDTH_IN_CHARACTERS: usize = 66;
const DEFAULT_VERTICAL_MARGIN_IN_LINES: f32 = 2.0;
const LIMITS_OF_THE_INTERFACE_TEXT_SIZE: Limits = Limits {
    least: 10.0,
    most: 20.0,
};
const LIMITS_OF_THE_LINE_SPACING: Limits = Limits {
    least: 1.0,
    most: 3.0,
};
const LIMITS_OF_THE_COLUMN_WIDTH: Limits = Limits {
    least: 20.0,
    most: 200.0,
};
const LIMITS_OF_THE_VERTICAL_MARGIN: Limits = Limits {
    least: 0.0,
    most: 10.0,
};
const DEFAULT_DARK_THEME: ColoursOfATheme = ColoursOfATheme {
    ground: Colour::of(0x16181c),
    text: Colour::of(0xd6d3cc),
    grey_text: Colour::of(0x9197a1),
    box_fill: Colour::of(0x1c1f25),
    hairline: Colour::of(0x3a3f4a),
    selected_row: Colour::of(0x262a32),
    accent: Colour::of(0xe0a458),
    other_matches: Colour::of(0x5c4826),
    error: Colour::of(0xe27d60),
    book_icon: Colour::of(0x7fb0e0),
};
const DEFAULT_LIGHT_THEME: ColoursOfATheme = ColoursOfATheme {
    ground: Colour::of(0xd3ccbc),
    text: Colour::of(0x2b2722),
    grey_text: Colour::of(0x5e574b),
    box_fill: Colour::of(0xc7bfad),
    hairline: Colour::of(0xa39a86),
    selected_row: Colour::of(0xb8af9b),
    accent: Colour::of(0xa8690a),
    other_matches: Colour::of(0xc9b27a),
    error: Colour::of(0xa23b1f),
    book_icon: Colour::of(0x2f6ea8),
};
const NAME_OF_THE_READING_FONT: &str = "reading_font";
const NAME_OF_THE_INTERFACE_FONT: &str = "interface_font";
const NAME_OF_THE_CODE_FONT: &str = "code_font";
const NAME_OF_THE_INTERFACE_TEXT_SIZE: &str = "interface_text_size";
const NAME_OF_THE_LINE_SPACING: &str = "line_spacing";
const NAME_OF_THE_COLUMN_WIDTH: &str = "column_width";
const NAME_OF_THE_VERTICAL_MARGIN: &str = "vertical_margin";
const NAME_OF_THE_THEMES: &str = "theme";
const NAME_OF_THE_DARK_THEME: &str = "dark";
const NAME_OF_THE_LIGHT_THEME: &str = "light";
const COLOURS_OF_A_THEME: [(&str, ColourOfATheme); 10] = [
    ("ground", |colours| &mut colours.ground),
    ("text", |colours| &mut colours.text),
    ("grey_text", |colours| &mut colours.grey_text),
    ("box_fill", |colours| &mut colours.box_fill),
    ("hairline", |colours| &mut colours.hairline),
    ("selected_row", |colours| &mut colours.selected_row),
    ("accent", |colours| &mut colours.accent),
    ("other_matches", |colours| &mut colours.other_matches),
    ("error", |colours| &mut colours.error),
    ("book_icon", |colours| &mut colours.book_icon),
];
const SIGN_BEFORE_A_COLOUR: char = '#';
const DIGITS_OF_A_COLOUR: usize = 6;
const BASE_OF_THE_DIGITS_OF_A_COLOUR: u32 = 16;
const BASE_OF_A_DECIMAL_NUMBER: u32 = 10;
const WORDS_FOR_A_FILE_THAT_IS_NOT_TOML: &str = "the file is not valid TOML";
const WORDS_FOR_A_CONFIG_FILE_THAT_CANNOT_BE_READ: &str = "cannot be read";

type ColourOfATheme = fn(&mut ColoursOfATheme) -> &mut Colour;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Colour {
    pub red: u8,
    pub green: u8,
    pub blue: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ColoursOfATheme {
    pub ground: Colour,
    pub text: Colour,
    pub grey_text: Colour,
    pub box_fill: Colour,
    pub hairline: Colour,
    pub selected_row: Colour,
    pub accent: Colour,
    pub other_matches: Colour,
    pub error: Colour,
    pub book_icon: Colour,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FontFamily(pub String);

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct FontFamiliesOfTheSystem(pub Vec<String>);

#[derive(Debug, Clone, PartialEq)]
pub struct Settings {
    pub reading_font: FontFamily,
    pub interface_font: FontFamily,
    pub code_font: FontFamily,
    pub interface_text_size: Pixels,
    pub line_spacing: f32,
    pub column_width_in_characters: usize,
    pub vertical_margin_in_lines: f32,
    pub dark_theme: ColoursOfATheme,
    pub light_theme: ColoursOfATheme,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct LineNumber(usize);

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Mistake {
    line: Option<LineNumber>,
    what_is_wrong: String,
}

#[derive(Debug, Clone, PartialEq)]
struct ReadConfig {
    settings: Settings,
    first_mistake: Option<Mistake>,
}

pub(crate) struct Config {
    folder: PathBuf,
    font_families: FontFamiliesOfTheSystem,
    settings: Settings,
}

struct Limits {
    least: f32,
    most: f32,
}

impl Colour {
    const fn of(red_green_blue: u32) -> Colour {
        Colour {
            red: (red_green_blue >> 16) as u8,
            green: (red_green_blue >> 8) as u8,
            blue: red_green_blue as u8,
        }
    }

    fn written_as(text: &str) -> Option<Colour> {
        let digits = text.strip_prefix(SIGN_BEFORE_A_COLOUR)?;
        let is_every_digit_there = digits.len() == DIGITS_OF_A_COLOUR
            && digits.chars().all(|digit| digit.is_ascii_hexdigit());
        if !is_every_digit_there {
            return None;
        }
        u32::from_str_radix(digits, BASE_OF_THE_DIGITS_OF_A_COLOUR)
            .ok()
            .map(Colour::of)
    }
}

impl fmt::Display for Colour {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "{SIGN_BEFORE_A_COLOUR}{:02x}{:02x}{:02x}",
            self.red, self.green, self.blue
        )
    }
}

impl FontFamiliesOfTheSystem {
    fn has(&self, family: &str) -> bool {
        SHIPPED_FONT_FAMILIES.contains(&family) || self.0.iter().any(|known| known == family)
    }
}

impl Default for Settings {
    fn default() -> Settings {
        Settings {
            reading_font: FontFamily(DEFAULT_READING_FONT.to_string()),
            interface_font: FontFamily(DEFAULT_INTERFACE_FONT.to_string()),
            code_font: FontFamily(DEFAULT_CODE_FONT.to_string()),
            interface_text_size: DEFAULT_INTERFACE_TEXT_SIZE,
            line_spacing: DEFAULT_LINE_SPACING,
            column_width_in_characters: DEFAULT_COLUMN_WIDTH_IN_CHARACTERS,
            vertical_margin_in_lines: DEFAULT_VERTICAL_MARGIN_IN_LINES,
            dark_theme: DEFAULT_DARK_THEME,
            light_theme: DEFAULT_LIGHT_THEME,
        }
    }
}

impl Settings {
    pub fn colours_of(&self, theme: Theme) -> &ColoursOfATheme {
        match theme {
            Theme::Dark => &self.dark_theme,
            Theme::Light => &self.light_theme,
        }
    }
}

impl Config {
    pub(crate) fn read_in(
        folder: &Path,
        font_families: FontFamiliesOfTheSystem,
    ) -> (Config, Option<Mistake>) {
        let ReadConfig {
            settings,
            first_mistake,
        } = read_file_in(folder, &font_families);
        let config = Config {
            folder: folder.to_path_buf(),
            font_families,
            settings,
        };
        (config, first_mistake)
    }

    pub(crate) fn reload(&mut self) -> Option<Mistake> {
        let ReadConfig {
            settings,
            first_mistake,
        } = read_file_in(&self.folder, &self.font_families);
        self.settings = settings;
        first_mistake
    }

    pub(crate) fn settings(&self) -> &Settings {
        &self.settings
    }
}

impl LineNumber {
    fn holding(offset_in_text: usize, text: &str) -> LineNumber {
        let line_breaks_before = text
            .bytes()
            .take(offset_in_text)
            .filter(|byte| *byte == b'\n')
            .count();
        LineNumber(line_breaks_before + 1)
    }
}

impl fmt::Display for Mistake {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.line {
            Some(LineNumber(line)) => write!(
                formatter,
                "{NAME_OF_THE_CONFIG_FILE} line {line}: {}",
                self.what_is_wrong
            ),
            None => write!(
                formatter,
                "{NAME_OF_THE_CONFIG_FILE} {}",
                self.what_is_wrong
            ),
        }
    }
}

pub fn default_config_file() -> String {
    let settings = Settings::default();
    let mut lines = vec![
        format!(
            "{NAME_OF_THE_READING_FONT} = \"{}\"",
            settings.reading_font.0
        ),
        format!(
            "{NAME_OF_THE_INTERFACE_FONT} = \"{}\"",
            settings.interface_font.0
        ),
        format!("{NAME_OF_THE_CODE_FONT} = \"{}\"", settings.code_font.0),
        format!(
            "{NAME_OF_THE_INTERFACE_TEXT_SIZE} = {}",
            settings.interface_text_size.0
        ),
        format!("{NAME_OF_THE_LINE_SPACING} = {}", settings.line_spacing),
        format!(
            "{NAME_OF_THE_COLUMN_WIDTH} = {}",
            settings.column_width_in_characters
        ),
        format!(
            "{NAME_OF_THE_VERTICAL_MARGIN} = {}",
            settings.vertical_margin_in_lines
        ),
    ];
    let themes = [
        (NAME_OF_THE_DARK_THEME, settings.dark_theme),
        (NAME_OF_THE_LIGHT_THEME, settings.light_theme),
    ];
    for (name_of_the_theme, mut colours) in themes {
        lines.push(String::new());
        lines.push(format!("[{NAME_OF_THE_THEMES}.{name_of_the_theme}]"));
        for (name, colour_of) in COLOURS_OF_A_THEME {
            lines.push(format!("{name} = \"{}\"", colour_of(&mut colours)));
        }
    }
    lines.push(String::new());
    lines.join("\n")
}

fn read_file_in(folder: &Path, font_families: &FontFamiliesOfTheSystem) -> ReadConfig {
    match fs::read_to_string(folder.join(NAME_OF_THE_CONFIG_FILE)) {
        Ok(text) => read(&text, font_families),
        Err(error) if error.kind() == io::ErrorKind::NotFound => ReadConfig {
            settings: Settings::default(),
            first_mistake: None,
        },
        Err(error) => {
            eprintln!("lege: {NAME_OF_THE_CONFIG_FILE}: {error}");
            ReadConfig {
                settings: Settings::default(),
                first_mistake: Some(Mistake {
                    line: None,
                    what_is_wrong: WORDS_FOR_A_CONFIG_FILE_THAT_CANNOT_BE_READ.to_string(),
                }),
            }
        }
    }
}

fn read(text: &str, font_families: &FontFamiliesOfTheSystem) -> ReadConfig {
    let mut settings = Settings::default();
    let entries = match DeTable::parse(text) {
        Ok(entries) => entries.into_inner(),
        Err(error) => {
            return ReadConfig {
                settings,
                first_mistake: Some(Mistake {
                    line: error
                        .span()
                        .map(|span| LineNumber::holding(span.start, text)),
                    what_is_wrong: WORDS_FOR_A_FILE_THAT_IS_NOT_TOML.to_string(),
                }),
            };
        }
    };
    let mut mistakes: Vec<Mistake> = Vec::new();
    for (spanned_name, spanned_value) in &entries {
        let name = spanned_name.get_ref().as_ref();
        let value = spanned_value.get_ref();
        let line = LineNumber::holding(spanned_name.span().start, text);
        let read =
            match name {
                NAME_OF_THE_READING_FONT => font_family(name, value, font_families)
                    .map(|family| settings.reading_font = family),
                NAME_OF_THE_INTERFACE_FONT => font_family(name, value, font_families)
                    .map(|family| settings.interface_font = family),
                NAME_OF_THE_CODE_FONT => font_family(name, value, font_families)
                    .map(|family| settings.code_font = family),
                NAME_OF_THE_INTERFACE_TEXT_SIZE => {
                    number_within(&LIMITS_OF_THE_INTERFACE_TEXT_SIZE, name, value)
                        .map(|size| settings.interface_text_size = Pixels(size))
                }
                NAME_OF_THE_LINE_SPACING => number_within(&LIMITS_OF_THE_LINE_SPACING, name, value)
                    .map(|line_spacing| settings.line_spacing = line_spacing),
                NAME_OF_THE_COLUMN_WIDTH => {
                    whole_number_within(&LIMITS_OF_THE_COLUMN_WIDTH, name, value)
                        .map(|characters| settings.column_width_in_characters = characters)
                }
                NAME_OF_THE_VERTICAL_MARGIN => {
                    number_within(&LIMITS_OF_THE_VERTICAL_MARGIN, name, value)
                        .map(|lines| settings.vertical_margin_in_lines = lines)
                }
                NAME_OF_THE_THEMES => match value {
                    DeValue::Table(themes) => {
                        mistakes.extend(read_themes(themes, &mut settings, text));
                        Ok(())
                    }
                    _ => Err(format!("{name} must be a table")),
                },
                _ => Err(format!("unknown setting {name}")),
            };
        if let Err(what_is_wrong) = read {
            mistakes.push(Mistake {
                line: Some(line),
                what_is_wrong,
            });
        }
    }
    ReadConfig {
        settings,
        first_mistake: mistakes.into_iter().min_by_key(|mistake| mistake.line),
    }
}

fn read_themes(themes: &DeTable<'_>, settings: &mut Settings, text: &str) -> Vec<Mistake> {
    let mut mistakes = Vec::new();
    for (spanned_name, spanned_value) in themes {
        let name_of_the_theme = spanned_name.get_ref().as_ref();
        let line_of_the_theme = LineNumber::holding(spanned_name.span().start, text);
        let colours_of_the_theme = match name_of_the_theme {
            NAME_OF_THE_DARK_THEME => Some(&mut settings.dark_theme),
            NAME_OF_THE_LIGHT_THEME => Some(&mut settings.light_theme),
            _ => None,
        };
        let (Some(colours_of_the_theme), DeValue::Table(colours)) =
            (colours_of_the_theme, spanned_value.get_ref())
        else {
            let is_a_theme =
                [NAME_OF_THE_DARK_THEME, NAME_OF_THE_LIGHT_THEME].contains(&name_of_the_theme);
            mistakes.push(Mistake {
                line: Some(line_of_the_theme),
                what_is_wrong: if is_a_theme {
                    format!("{NAME_OF_THE_THEMES}.{name_of_the_theme} must be a table")
                } else {
                    format!("unknown setting {NAME_OF_THE_THEMES}.{name_of_the_theme}")
                },
            });
            continue;
        };
        for (spanned_name, spanned_value) in colours {
            let name = spanned_name.get_ref().as_ref();
            let colour_of = COLOURS_OF_A_THEME
                .iter()
                .find(|(name_of_a_colour, _)| *name_of_a_colour == name)
                .map(|(_, colour_of)| colour_of);
            let what_is_wrong = match (colour_of, spanned_value.get_ref()) {
                (None, _) => {
                    format!("unknown setting {NAME_OF_THE_THEMES}.{name_of_the_theme}.{name}")
                }
                (Some(colour_of), DeValue::String(written)) => match Colour::written_as(written) {
                    Some(colour) => {
                        *colour_of(colours_of_the_theme) = colour;
                        continue;
                    }
                    None => what_is_wrong_with_a_colour(name),
                },
                (Some(_), _) => what_is_wrong_with_a_colour(name),
            };
            mistakes.push(Mistake {
                line: Some(LineNumber::holding(spanned_name.span().start, text)),
                what_is_wrong,
            });
        }
    }
    mistakes
}

fn what_is_wrong_with_a_colour(name: &str) -> String {
    format!("{name} must be a colour written as #rrggbb")
}

fn font_family(
    name: &str,
    value: &DeValue<'_>,
    font_families: &FontFamiliesOfTheSystem,
) -> Result<FontFamily, String> {
    let DeValue::String(family) = value else {
        return Err(format!("{name} must be the name of a font"));
    };
    if !font_families.has(family) {
        return Err(format!("the system has no font {family}"));
    }
    Ok(FontFamily(family.to_string()))
}

fn number_within(limits: &Limits, name: &str, value: &DeValue<'_>) -> Result<f32, String> {
    let number = match value {
        DeValue::Integer(integer) if integer.radix() == BASE_OF_A_DECIMAL_NUMBER => {
            integer.as_str().parse::<f32>().ok()
        }
        DeValue::Float(float) => float.as_str().parse::<f32>().ok(),
        _ => None,
    };
    let number = number
        .filter(|number| number.is_finite())
        .ok_or_else(|| format!("{name} must be a number"))?;
    if (limits.least..=limits.most).contains(&number) {
        Ok(number)
    } else {
        Err(format!(
            "{name} must be from {} to {}",
            limits.least, limits.most
        ))
    }
}

fn whole_number_within(limits: &Limits, name: &str, value: &DeValue<'_>) -> Result<usize, String> {
    match value {
        DeValue::Integer(_) => number_within(limits, name, value).map(|number| number as usize),
        DeValue::Float(_) => Err(format!("{name} must be a whole number")),
        _ => Err(format!("{name} must be a number")),
    }
}

impl Session {
    pub(crate) fn show_mistake_of_the_config_file(&mut self, mistake: &Mistake) {
        eprintln!("lege: {mistake}");
        self.command_box.show_error(mistake.to_string(), None);
    }

    pub(crate) fn reload_the_config_file(&mut self) -> RequestsToTheWindow {
        let layout_settings_before = self.settings_of_the_layout();
        if let Some(mistake) = self.config.reload() {
            self.show_mistake_of_the_config_file(&mistake);
        }
        if self.settings_of_the_layout() == layout_settings_before {
            return RequestsToTheWindow::default();
        }
        self.lay_out_again()
    }
}

#[cfg(test)]
mod tests;
