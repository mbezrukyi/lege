mod saving;

use std::fmt;
use std::fs;
use std::io;
use std::ops::Range;
use std::path::{Path, PathBuf};

use laid_out_book::{ChosenFont, FontFamilies};
use layout::{
    CharacterWidths, LINE_SPACING_WHERE_BOOK_SETS_NONE, LineHeights, LineSpacing, LongWords,
    ParagraphAlignment, Pixels,
};
use toml::de::{DeTable, DeValue};

use crate::named_value::NamedValue;
use crate::setting::Setting;
use crate::{InterfaceScale, Session, Theme, WindowRequests};
use saving::{Entry, NotSaved, entries_of, save_entries};

const FILE_NAME: &str = "config.toml";
const DEFAULT_THEME: Theme = Theme::Dark;
const DEFAULT_PICTURES: PictureBrightness = PictureBrightness::Dimmed;
pub(crate) const READING_FONT_WHERE_BOOK_SETS_NONE: &str = "Literata";
const DEFAULT_INTERFACE_FONT: &str = "Inter";
pub(crate) const CODE_FONT_WHERE_BOOK_SETS_NONE: &str = "JetBrains Mono";
const SHIPPED_FONT_FAMILIES: [&str; 3] = [
    READING_FONT_WHERE_BOOK_SETS_NONE,
    DEFAULT_INTERFACE_FONT,
    CODE_FONT_WHERE_BOOK_SETS_NONE,
];
const DEFAULT_TEXT_SIZE: Pixels = Pixels(18.0);
const DEFAULT_INTERFACE_SCALE: InterfaceScale = InterfaceScale::WHOLE;
pub(crate) const DEFAULT_LINE_SPACING: LineSpacing =
    LineSpacing::WhereBookSetsNone(LINE_SPACING_WHERE_BOOK_SETS_NONE);
const DEFAULT_LONG_WORDS: LongWords = LongWords::Split;
const DEFAULT_COLUMN_WIDTH: CharacterWidths = CharacterWidths(66);
const DEFAULT_VERTICAL_MARGIN: LineHeights = LineHeights(2.0);
pub(crate) const TEXT_SIZE_LIMITS: Limits = Limits {
    least: 10.0,
    most: 40.0,
};
pub(crate) const INTERFACE_SCALE_LIMITS: Limits = Limits {
    least: 80.0,
    most: 200.0,
};
pub(crate) const LINE_SPACING_LIMITS: Limits = Limits {
    least: 1.0,
    most: 3.0,
};
pub(crate) const COLUMN_WIDTH_LIMITS: Limits = Limits {
    least: 20.0,
    most: 200.0,
};
pub(crate) const VERTICAL_MARGIN_LIMITS: Limits = Limits {
    least: 0.0,
    most: 10.0,
};
const DEFAULT_DARK_THEME: ThemeColours = ThemeColours {
    ground: Colour::of(0x16181c),
    text: Colour::of(0xd6d3cc),
    grey_text: Colour::of(0x9197a1),
    grey_ground: Colour::of(0x2d2e31),
    box_fill: Colour::of(0x1c1f25),
    grey_fill: Colour::of(0x3a3f4a),
    selected_row: Colour::of(0x262a32),
    accent: Colour::of(0xe0a458),
    other_matches: Colour::of(0x5c4826),
    error: Colour::of(0xe27d60),
    book_icon: Colour::of(0x7fb0e0),
};
const DEFAULT_LIGHT_THEME: ThemeColours = ThemeColours {
    ground: Colour::of(0xd3ccbc),
    text: Colour::of(0x2b2722),
    grey_text: Colour::of(0x5e574b),
    grey_ground: Colour::of(0xbfb8aa),
    box_fill: Colour::of(0xc7bfad),
    grey_fill: Colour::of(0xa39a86),
    selected_row: Colour::of(0xb8af9b),
    accent: Colour::of(0xa8690a),
    other_matches: Colour::of(0xc9b27a),
    error: Colour::of(0xa23b1f),
    book_icon: Colour::of(0x2f6ea8),
};
pub(crate) const THEME_KEY: &str = "theme";
pub(crate) const TEXT_SIZE_KEY: &str = "text_size";
pub(crate) const READING_FONT_KEY: &str = "reading_font";
pub(crate) const INTERFACE_FONT_KEY: &str = "interface_font";
pub(crate) const CODE_FONT_KEY: &str = "code_font";
pub(crate) const INTERFACE_SCALE_KEY: &str = "interface_scale";
pub(crate) const LINE_SPACING_KEY: &str = "line_spacing";
pub(crate) const ALIGNMENT_KEY: &str = "alignment";
pub(crate) const LONG_WORDS_KEY: &str = "long_words";
pub(crate) const COLUMN_WIDTH_KEY: &str = "column_width";
pub(crate) const VERTICAL_MARGIN_KEY: &str = "vertical_margin";
pub(crate) const PICTURES_KEY: &str = "pictures";
const COLOURS_KEY: &str = "colours";
const THEME_COLOURS: [(&str, ColourField); 11] = [
    ("ground", |colours| &mut colours.ground),
    ("text", |colours| &mut colours.text),
    ("grey_text", |colours| &mut colours.grey_text),
    ("grey_ground", |colours| &mut colours.grey_ground),
    ("box_fill", |colours| &mut colours.box_fill),
    ("grey_fill", |colours| &mut colours.grey_fill),
    ("selected_row", |colours| &mut colours.selected_row),
    ("accent", |colours| &mut colours.accent),
    ("other_matches", |colours| &mut colours.other_matches),
    ("error", |colours| &mut colours.error),
    ("book_icon", |colours| &mut colours.book_icon),
];
const BOOK_VALUE: &str = "book";
const COLOUR_SIGN: char = '#';
const COLOUR_DIGIT_COUNT: usize = 6;
const COLOUR_DIGIT_BASE: u32 = 16;
const DECIMAL_BASE: u32 = 10;
const WORDS_FOR_INVALID_TOML: &str = "the file is not valid TOML";
const WORDS_FOR_FAILED_SAVE: &str = "not saved";
const WORDS_FOR_UNREADABLE_FILE: &str = "cannot be read";

type ColourField = fn(&mut ThemeColours) -> &mut Colour;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Colour {
    pub red: u8,
    pub green: u8,
    pub blue: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ThemeColours {
    pub ground: Colour,
    pub text: Colour,
    pub grey_text: Colour,
    pub grey_ground: Colour,
    pub box_fill: Colour,
    pub grey_fill: Colour,
    pub selected_row: Colour,
    pub accent: Colour,
    pub other_matches: Colour,
    pub error: Colour,
    pub book_icon: Colour,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FontFamily(pub String);

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct SystemFontFamilies(pub Vec<String>);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PictureBrightness {
    Dimmed,
    Full,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Settings {
    pub theme: Theme,
    pub text_size: Pixels,
    pub picked_reading_font: Option<FontFamily>,
    pub interface_font: FontFamily,
    pub picked_code_font: Option<FontFamily>,
    pub interface_scale: InterfaceScale,
    pub line_spacing: LineSpacing,
    pub picked_alignment: Option<ParagraphAlignment>,
    pub long_words: LongWords,
    pub column_width: CharacterWidths,
    pub vertical_margin: LineHeights,
    pub pictures: PictureBrightness,
    pub dark_theme: ThemeColours,
    pub light_theme: ThemeColours,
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
    font_families: SystemFontFamilies,
    settings: Settings,
    saved: Vec<Option<Entry>>,
    failed_save: Option<FailedSave>,
}

struct FailedSave {
    mistake: Mistake,
    is_told: bool,
    is_followed_by_change: bool,
}

pub(crate) struct Limits {
    pub(crate) least: f32,
    pub(crate) most: f32,
}

impl Colour {
    pub const fn of(red_green_blue: u32) -> Colour {
        Colour {
            red: (red_green_blue >> 16) as u8,
            green: (red_green_blue >> 8) as u8,
            blue: red_green_blue as u8,
        }
    }

    fn written_as(text: &str) -> Option<Colour> {
        let digits = text.strip_prefix(COLOUR_SIGN)?;
        let is_every_digit_there = digits.len() == COLOUR_DIGIT_COUNT
            && digits.chars().all(|digit| digit.is_ascii_hexdigit());
        if !is_every_digit_there {
            return None;
        }
        u32::from_str_radix(digits, COLOUR_DIGIT_BASE)
            .ok()
            .map(Colour::of)
    }
}

impl fmt::Display for Colour {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "{COLOUR_SIGN}{:02x}{:02x}{:02x}",
            self.red, self.green, self.blue
        )
    }
}

impl SystemFontFamilies {
    fn has(&self, family: &str) -> bool {
        SHIPPED_FONT_FAMILIES.contains(&family) || self.0.iter().any(|known| known == family)
    }
}

impl NamedValue for Theme {
    const ALL: &'static [Theme] = &[Theme::Dark, Theme::Light];

    fn name(self) -> &'static str {
        match self {
            Theme::Dark => "dark",
            Theme::Light => "light",
        }
    }
}

impl NamedValue for PictureBrightness {
    const ALL: &'static [PictureBrightness] = &[PictureBrightness::Dimmed, PictureBrightness::Full];

    fn name(self) -> &'static str {
        match self {
            PictureBrightness::Dimmed => "dimmed",
            PictureBrightness::Full => "full",
        }
    }
}

impl NamedValue for ParagraphAlignment {
    const ALL: &'static [ParagraphAlignment] =
        &[ParagraphAlignment::Justified, ParagraphAlignment::Uneven];

    fn name(self) -> &'static str {
        match self {
            ParagraphAlignment::Justified => "justified",
            ParagraphAlignment::Uneven => "uneven",
        }
    }
}

impl NamedValue for LongWords {
    const ALL: &'static [LongWords] = &[LongWords::Whole, LongWords::Split];

    fn name(self) -> &'static str {
        match self {
            LongWords::Whole => "whole",
            LongWords::Split => "split",
        }
    }
}

impl Default for Settings {
    fn default() -> Settings {
        Settings {
            theme: DEFAULT_THEME,
            text_size: DEFAULT_TEXT_SIZE,
            picked_reading_font: None,
            interface_font: FontFamily(DEFAULT_INTERFACE_FONT.to_string()),
            picked_code_font: None,
            interface_scale: DEFAULT_INTERFACE_SCALE,
            line_spacing: DEFAULT_LINE_SPACING,
            picked_alignment: None,
            long_words: DEFAULT_LONG_WORDS,
            column_width: DEFAULT_COLUMN_WIDTH,
            vertical_margin: DEFAULT_VERTICAL_MARGIN,
            pictures: DEFAULT_PICTURES,
            dark_theme: DEFAULT_DARK_THEME,
            light_theme: DEFAULT_LIGHT_THEME,
        }
    }
}

fn chosen_font(picked: Option<&FontFamily>, where_book_sets_none: &str) -> ChosenFont {
    ChosenFont {
        picked: picked.map(|FontFamily(name)| name.clone()),
        where_book_sets_none: where_book_sets_none.to_string(),
    }
}

impl Settings {
    pub fn font_families(&self) -> FontFamilies {
        FontFamilies {
            reading: chosen_font(
                self.picked_reading_font.as_ref(),
                READING_FONT_WHERE_BOOK_SETS_NONE,
            ),
            code: chosen_font(
                self.picked_code_font.as_ref(),
                CODE_FONT_WHERE_BOOK_SETS_NONE,
            ),
        }
    }

    pub fn colours_of(&self, theme: Theme) -> &ThemeColours {
        match theme {
            Theme::Dark => &self.dark_theme,
            Theme::Light => &self.light_theme,
        }
    }

    fn colours_to_change_of(&mut self, theme: Theme) -> &mut ThemeColours {
        match theme {
            Theme::Dark => &mut self.dark_theme,
            Theme::Light => &mut self.light_theme,
        }
    }
}

impl Config {
    pub(crate) fn read_in(
        folder: &Path,
        font_families: SystemFontFamilies,
    ) -> (Config, Option<Mistake>) {
        let ReadConfig {
            settings,
            first_mistake,
        } = read_file_in(folder, &font_families).unwrap_or_else(|mistake| ReadConfig {
            settings: Settings::default(),
            first_mistake: Some(mistake),
        });
        let config = Config {
            folder: folder.to_path_buf(),
            font_families,
            saved: entries_of(&settings).map(Some).collect(),
            settings,
            failed_save: None,
        };
        (config, first_mistake)
    }

    pub(crate) fn reload(&mut self) -> Option<Mistake> {
        self.failed_save = None;
        self.save();
        let mistake = match read_file_in(&self.folder, &self.font_families) {
            Ok(read_config) => {
                let unsaved = self.unsaved_entries();
                self.settings = read_config.settings;
                self.saved = entries_of(&self.settings).map(Some).collect();
                self.keep_unsaved(&unsaved);
                read_config.first_mistake
            }
            Err(mistake) => Some(mistake),
        };
        if self.unsaved_entries().is_empty() {
            self.failed_save = None;
        }
        mistake.filter(|_| self.failed_save.is_none())
    }

    fn keep_unsaved(&mut self, unsaved: &[Entry]) {
        let lines: Vec<String> = unsaved.iter().map(Entry::to_string).collect();
        if let Err(mistake) = read_into(&mut self.settings, &lines.join("\n"), &self.font_families)
        {
            eprintln!("lege: an unsaved change was lost: {mistake}");
        }
    }

    fn unsaved_entries(&self) -> Vec<Entry> {
        entries_of(&self.settings)
            .zip(&self.saved)
            .filter(|(entry, saved)| saved.as_ref() != Some(entry))
            .map(|(entry, _)| entry)
            .collect()
    }

    pub(crate) fn change(&mut self, change: impl FnOnce(&mut Settings)) {
        let settings_before = self.settings.clone();
        change(&mut self.settings);
        if let Some(failed_save) = &mut self.failed_save
            && self.settings != settings_before
        {
            failed_save.is_followed_by_change = true;
        }
    }

    pub(crate) fn reset(&mut self, setting: Setting) {
        setting.reset(&mut self.settings);
        for (saved, entry) in self.saved.iter_mut().zip(entries_of(&self.settings)) {
            if entry.name == setting.key() {
                *saved = None;
            }
        }
        if let Some(failed_save) = &mut self.failed_save {
            failed_save.is_followed_by_change = true;
        }
    }

    pub(crate) fn is_waiting_for_save(&self) -> bool {
        let is_worth_trying = self
            .failed_save
            .as_ref()
            .is_none_or(|failed_save| failed_save.is_followed_by_change);
        is_worth_trying && !self.unsaved_entries().is_empty()
    }

    pub(crate) fn save(&mut self) {
        let unsaved = self.unsaved_entries();
        let Err(NotSaved { entries, mistake }) = save_entries(&self.folder, &unsaved) else {
            self.saved = entries_of(&self.settings).map(Some).collect();
            self.failed_save = None;
            return;
        };
        eprintln!("lege: {WORDS_FOR_FAILED_SAVE}: {mistake}");
        for (saved, entry) in self.saved.iter_mut().zip(entries_of(&self.settings)) {
            if !entries.contains(&entry) {
                *saved = Some(entry);
            }
        }
        let is_told = self
            .failed_save
            .as_ref()
            .is_some_and(|earlier| earlier.is_told && earlier.mistake == mistake);
        self.failed_save = Some(FailedSave {
            mistake,
            is_told,
            is_followed_by_change: false,
        });
    }

    fn why_change_was_not_saved(&mut self) -> Option<String> {
        let is_everything_saved = self.unsaved_entries().is_empty();
        let failed_save = self.failed_save.as_mut()?;
        if failed_save.is_told || is_everything_saved {
            return None;
        }
        failed_save.is_told = true;
        Some(format!("{WORDS_FOR_FAILED_SAVE}: {}", failed_save.mistake))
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

impl Mistake {
    fn about_invalid_toml(span: Option<Range<usize>>, text: &str) -> Mistake {
        Mistake {
            line: span.map(|span| LineNumber::holding(span.start, text)),
            what_is_wrong: WORDS_FOR_INVALID_TOML.to_string(),
        }
    }

    fn about_file(what_is_wrong: &str, error: &io::Error) -> Mistake {
        eprintln!("lege: {FILE_NAME}: {error}");
        Mistake {
            line: None,
            what_is_wrong: what_is_wrong.to_string(),
        }
    }
}

impl fmt::Display for Mistake {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.line {
            Some(LineNumber(line)) => {
                write!(formatter, "{FILE_NAME} line {line}: {}", self.what_is_wrong)
            }
            None => write!(formatter, "{FILE_NAME} {}", self.what_is_wrong),
        }
    }
}

pub fn default_config_file() -> String {
    let settings = Settings::default();
    let mut lines: Vec<String> = entries_of(&settings)
        .map(|entry| entry.to_string())
        .collect();
    for theme in Theme::ALL {
        let mut colours = *settings.colours_of(*theme);
        lines.push(String::new());
        lines.push(format!("[{COLOURS_KEY}.{}]", theme.name()));
        for (name, colour_of) in THEME_COLOURS {
            lines.push(format!("{name} = \"{}\"", colour_of(&mut colours)));
        }
    }
    lines.push(String::new());
    lines.join("\n")
}

fn read_file_in(folder: &Path, font_families: &SystemFontFamilies) -> Result<ReadConfig, Mistake> {
    match fs::read_to_string(folder.join(FILE_NAME)) {
        Ok(text) => read(&text, font_families),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(ReadConfig {
            settings: Settings::default(),
            first_mistake: None,
        }),
        Err(error) => Err(Mistake::about_file(WORDS_FOR_UNREADABLE_FILE, &error)),
    }
}

fn read(text: &str, font_families: &SystemFontFamilies) -> Result<ReadConfig, Mistake> {
    let mut settings = Settings::default();
    let first_mistake = read_into(&mut settings, text, font_families)?;
    Ok(ReadConfig {
        settings,
        first_mistake,
    })
}

fn read_into(
    settings: &mut Settings,
    text: &str,
    font_families: &SystemFontFamilies,
) -> Result<Option<Mistake>, Mistake> {
    let entries = DeTable::parse(text)
        .map_err(|error| Mistake::about_invalid_toml(error.span(), text))?
        .into_inner();
    let mut mistakes: Vec<Mistake> = Vec::new();
    for (spanned_name, spanned_value) in &entries {
        let name = spanned_name.get_ref().as_ref();
        let value = spanned_value.get_ref();
        let line = LineNumber::holding(spanned_name.span().start, text);
        let read = match name {
            THEME_KEY => named_value(name, value).map(|theme| settings.theme = theme),
            TEXT_SIZE_KEY => number_within(&TEXT_SIZE_LIMITS, name, value)
                .map(|size| settings.text_size = Pixels(size)),
            READING_FONT_KEY => picked_font_family(name, value, font_families)
                .map(|picked| settings.picked_reading_font = picked),
            INTERFACE_FONT_KEY => font_family(name, value, font_families)
                .map(|family| settings.interface_font = family),
            CODE_FONT_KEY => picked_font_family(name, value, font_families)
                .map(|picked| settings.picked_code_font = picked),
            INTERFACE_SCALE_KEY => number_within(&INTERFACE_SCALE_LIMITS, name, value)
                .map(|scale| settings.interface_scale = InterfaceScale(scale)),
            LINE_SPACING_KEY => {
                line_spacing(name, value).map(|line_spacing| settings.line_spacing = line_spacing)
            }
            ALIGNMENT_KEY => {
                picked_value(name, value).map(|picked| settings.picked_alignment = picked)
            }
            LONG_WORDS_KEY => {
                named_value(name, value).map(|long_words| settings.long_words = long_words)
            }
            COLUMN_WIDTH_KEY => whole_number_within(&COLUMN_WIDTH_LIMITS, name, value)
                .map(|width| settings.column_width = CharacterWidths(width)),
            VERTICAL_MARGIN_KEY => number_within(&VERTICAL_MARGIN_LIMITS, name, value)
                .map(|margin| settings.vertical_margin = LineHeights(margin)),
            PICTURES_KEY => named_value(name, value).map(|pictures| settings.pictures = pictures),
            COLOURS_KEY => match value {
                DeValue::Table(themes) => {
                    mistakes.extend(read_colours(themes, settings, text));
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
    Ok(mistakes.into_iter().min_by_key(|mistake| mistake.line))
}

fn read_colours(themes: &DeTable<'_>, settings: &mut Settings, text: &str) -> Vec<Mistake> {
    let mut mistakes = Vec::new();
    for (spanned_name, spanned_value) in themes {
        let theme_name = spanned_name.get_ref().as_ref();
        let theme_line = LineNumber::holding(spanned_name.span().start, text);
        let theme = Theme::named(theme_name);
        let (Some(theme), DeValue::Table(colours)) = (theme, spanned_value.get_ref()) else {
            mistakes.push(Mistake {
                line: Some(theme_line),
                what_is_wrong: match theme {
                    Some(_) => format!("{COLOURS_KEY}.{theme_name} must be a table"),
                    None => format!("unknown setting {COLOURS_KEY}.{theme_name}"),
                },
            });
            continue;
        };
        let theme_colours = settings.colours_to_change_of(theme);
        for (spanned_name, spanned_value) in colours {
            let name = spanned_name.get_ref().as_ref();
            let colour_of = THEME_COLOURS
                .iter()
                .find(|(colour_name, _)| *colour_name == name)
                .map(|(_, colour_of)| colour_of);
            let what_is_wrong = match (colour_of, spanned_value.get_ref()) {
                (None, _) => {
                    format!("unknown setting {COLOURS_KEY}.{theme_name}.{name}")
                }
                (Some(colour_of), DeValue::String(written)) => match Colour::written_as(written) {
                    Some(colour) => {
                        *colour_of(theme_colours) = colour;
                        continue;
                    }
                    None => what_is_wrong_with_colour(name),
                },
                (Some(_), _) => what_is_wrong_with_colour(name),
            };
            mistakes.push(Mistake {
                line: Some(LineNumber::holding(spanned_name.span().start, text)),
                what_is_wrong,
            });
        }
    }
    mistakes
}

fn what_is_wrong_with_colour(name: &str) -> String {
    format!("{name} must be a colour written as #rrggbb")
}

fn named_value<Value: NamedValue>(name: &str, value: &DeValue<'_>) -> Result<Value, String> {
    value
        .as_str()
        .and_then(Value::named)
        .ok_or_else(|| what_is_wrong_with_named_value::<Value>(name, &[]))
}

fn picked_value<Value: NamedValue>(
    name: &str,
    value: &DeValue<'_>,
) -> Result<Option<Value>, String> {
    match value.as_str() {
        Some(BOOK_VALUE) => Ok(None),
        written => written
            .and_then(Value::named)
            .map(Some)
            .ok_or_else(|| what_is_wrong_with_named_value::<Value>(name, &[BOOK_VALUE])),
    }
}

fn what_is_wrong_with_named_value<Value: NamedValue>(name: &str, other_names: &[&str]) -> String {
    let value_names = Value::ALL.iter().map(|value| value.name());
    let mut names: Vec<&str> = other_names.iter().copied().chain(value_names).collect();
    let last = names.pop().unwrap_or_default();
    format!("{name} must be {} or {last}", names.join(", "))
}

fn picked_font_family(
    name: &str,
    value: &DeValue<'_>,
    font_families: &SystemFontFamilies,
) -> Result<Option<FontFamily>, String> {
    match value {
        DeValue::String(written) if written == BOOK_VALUE => Ok(None),
        DeValue::String(_) => font_family(name, value, font_families).map(Some),
        _ => Err(format!("{name} must be {BOOK_VALUE} or the name of a font")),
    }
}

fn font_family(
    name: &str,
    value: &DeValue<'_>,
    font_families: &SystemFontFamilies,
) -> Result<FontFamily, String> {
    let DeValue::String(family) = value else {
        return Err(format!("{name} must be the name of a font"));
    };
    if !font_families.has(family) {
        return Err(format!("the system has no font {family}"));
    }
    Ok(FontFamily(family.to_string()))
}

fn line_spacing(name: &str, value: &DeValue<'_>) -> Result<LineSpacing, String> {
    match value {
        DeValue::Integer(_) | DeValue::Float(_) => {
            number_within(&LINE_SPACING_LIMITS, name, value).map(LineSpacing::InEveryBook)
        }
        _ if value.as_str() == Some(BOOK_VALUE) => Ok(DEFAULT_LINE_SPACING),
        _ => Err(format!("{name} must be {BOOK_VALUE} or a number")),
    }
}

fn number_within(limits: &Limits, name: &str, value: &DeValue<'_>) -> Result<f32, String> {
    let number = match value {
        DeValue::Integer(integer) if integer.radix() == DECIMAL_BASE => {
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
    pub(crate) fn show_config_mistake(&mut self, mistake: &Mistake) {
        eprintln!("lege: {mistake}");
        self.command_box.show_error(mistake.to_string(), None);
    }

    pub(crate) fn tell_why_change_was_not_saved(&mut self) {
        if self.command_box.view().is_none()
            && let Some(reason) = self.config.why_change_was_not_saved()
        {
            self.command_box.show_error(reason, None);
        }
    }

    pub(crate) fn reload_config_file(&mut self) -> WindowRequests {
        self.lay_out_when_changed_by(|session| {
            if let Some(mistake) = session.config.reload() {
                session.show_config_mistake(&mistake);
            }
        })
    }
}

#[cfg(test)]
mod tests;
