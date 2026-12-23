use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use toml::Value;
use toml::de::{DeTable, DeValue};

use super::{
    CODE_FONT_KEY, COLUMN_WIDTH_KEY, FILE_NAME, INTERFACE_FONT_KEY, INTERFACE_TEXT_SIZE_KEY,
    LINE_SPACING_KEY, LineNumber, Mistake, READING_FONT_KEY, Settings, TEXT_SIZE_KEY,
    VERTICAL_MARGIN_KEY, WORDS_FOR_UNREADABLE_FILE,
};
use crate::replaced_file::replace_in_one_step;

const WORDS_FOR_UNWRITABLE_FILE: &str = "cannot be written";
const BYTE_ORDER_MARK: char = '\u{feff}';

type ValueInSettings = fn(&Settings) -> Value;

const ENTRIES: [(&str, ValueInSettings); 8] = [
    (TEXT_SIZE_KEY, |settings| number(settings.text_size.0)),
    (READING_FONT_KEY, |settings| {
        Value::from(settings.reading_font.0.as_str())
    }),
    (INTERFACE_FONT_KEY, |settings| {
        Value::from(settings.interface_font.0.as_str())
    }),
    (CODE_FONT_KEY, |settings| {
        Value::from(settings.code_font.0.as_str())
    }),
    (INTERFACE_TEXT_SIZE_KEY, |settings| {
        number(settings.interface_text_size.0)
    }),
    (LINE_SPACING_KEY, |settings| number(settings.line_spacing)),
    (COLUMN_WIDTH_KEY, |settings| {
        number(settings.column_width.0 as f32)
    }),
    (VERTICAL_MARGIN_KEY, |settings| {
        number(settings.vertical_margin.0)
    }),
];

pub(super) struct Entry {
    name: &'static str,
    value: Value,
}

impl std::fmt::Display for Entry {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(formatter, "{} = {}", self.name, self.value)
    }
}

pub(super) fn entries_of(settings: &Settings) -> impl Iterator<Item = Entry> {
    ENTRIES.iter().map(|(name, value_in)| Entry {
        name,
        value: value_in(settings),
    })
}

pub(super) fn save_changes(
    folder: &Path,
    saved: &Settings,
    settings: &Settings,
) -> Result<(), Mistake> {
    let changed: Vec<Entry> = entries_of(settings)
        .zip(entries_of(saved))
        .filter(|(entry, saved_entry)| entry.value != saved_entry.value)
        .map(|(entry, _)| entry)
        .collect();
    if changed.is_empty() {
        return Ok(());
    }
    let file = file_behind_links(folder.join(FILE_NAME));
    let mut text = match fs::read_to_string(&file) {
        Ok(text) => text,
        Err(error) if error.kind() == io::ErrorKind::NotFound => String::new(),
        Err(error) => return Err(Mistake::about_file(WORDS_FOR_UNREADABLE_FILE, &error)),
    };
    for entry in &changed {
        text = with_entry(&text, entry)?;
    }
    replace_in_one_step(&file, &text)
        .map_err(|error| Mistake::about_file(WORDS_FOR_UNWRITABLE_FILE, &error))
}

fn file_behind_links(file: PathBuf) -> PathBuf {
    match fs::canonicalize(&file) {
        Ok(file) => file,
        Err(error) if error.kind() == io::ErrorKind::NotFound => match fs::read_link(&file) {
            Ok(target) => file_behind_links(file.with_file_name("").join(target)),
            Err(_) => file,
        },
        Err(_) => file,
    }
}

fn with_entry(text: &str, entry: &Entry) -> Result<String, Mistake> {
    let entries = DeTable::parse(text)
        .map_err(|error| Mistake::about_invalid_toml(error.span(), text))?
        .into_inner();
    let old_value = entries
        .iter()
        .find(|(name, _)| name.get_ref() == entry.name);
    if let Some((name, value)) = old_value {
        if !is_single_value(value.get_ref()) {
            return Err(Mistake {
                line: Some(LineNumber::holding(name.span().start, text)),
                what_is_wrong: format!("{} must be a single value", entry.name),
            });
        }
        let (before, after) = (&text[..value.span().start], &text[value.span().end..]);
        return Ok(format!("{before}{}{after}", entry.value));
    }
    let last_value_end = entries
        .iter()
        .filter(|(_, value)| is_single_value(value.get_ref()))
        .map(|(_, value)| value.span().end)
        .max();
    let new_line_start = match last_value_end {
        Some(end) => text[end..]
            .find('\n')
            .map_or(text.len(), |distance| end + distance + 1),
        None if entries.is_empty() => text.len(),
        None if text.starts_with(BYTE_ORDER_MARK) => BYTE_ORDER_MARK.len_utf8(),
        None => 0,
    };
    let line_end = match text.contains("\r\n") {
        true => "\r\n",
        false => "\n",
    };
    let (before, after) = text.split_at(new_line_start);
    let is_at_line_start = before.is_empty() || before.ends_with(['\n', BYTE_ORDER_MARK]);
    let missing_line_end = match is_at_line_start {
        true => "",
        false => line_end,
    };
    Ok(format!(
        "{before}{missing_line_end}{entry}{line_end}{after}"
    ))
}

fn is_single_value(value: &DeValue<'_>) -> bool {
    !matches!(value, DeValue::Table(_) | DeValue::Array(_))
}

fn number(number: f32) -> Value {
    if number.fract() == 0.0 {
        return Value::Integer(number as i64);
    }
    Value::Float(number.to_string().parse().unwrap_or(f64::from(number)))
}

#[cfg(test)]
mod tests;
