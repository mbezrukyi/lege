use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use layout::LineSpacing;
use toml::de::{DeString, DeTable, DeValue};
use toml::{Spanned, Value};

use super::{
    ALIGNMENT_KEY, BOOK_VALUE, CODE_FONT_KEY, COLUMN_WIDTH_KEY, FILE_NAME, FontFamily,
    INTERFACE_FONT_KEY, INTERFACE_SCALE_KEY, LINE_SPACING_KEY, LONG_WORDS_KEY, LineNumber, Mistake,
    PICTURES_KEY, READING_FONT_KEY, Settings, TEXT_SIZE_KEY, THEME_KEY, VERTICAL_MARGIN_KEY,
    WORDS_FOR_UNREADABLE_FILE,
};
use crate::named_value::NamedValue;
use crate::replaced_file::replace_in_one_step;

const WORDS_FOR_UNWRITABLE_FILE: &str = "cannot be written";
const VALUE_SIGN: &str = "=";
const BYTE_ORDER_MARK: char = '\u{feff}';

type ValueInSettings = fn(&Settings) -> Value;

const ENTRIES: [(&str, ValueInSettings); 12] = [
    (THEME_KEY, |settings| Value::from(settings.theme.name())),
    (TEXT_SIZE_KEY, |settings| number(settings.text_size.0)),
    (READING_FONT_KEY, |settings| {
        font_or_book(settings.picked_reading_font.as_ref())
    }),
    (CODE_FONT_KEY, |settings| {
        font_or_book(settings.picked_code_font.as_ref())
    }),
    (LINE_SPACING_KEY, |settings| match settings.line_spacing {
        LineSpacing::WhereBookSetsNone(_) => Value::from(BOOK_VALUE),
        LineSpacing::InEveryBook(factor) => number(factor),
    }),
    (ALIGNMENT_KEY, |settings| {
        Value::from(
            settings
                .picked_alignment
                .map_or(BOOK_VALUE, NamedValue::name),
        )
    }),
    (LONG_WORDS_KEY, |settings| {
        Value::from(settings.long_words.name())
    }),
    (COLUMN_WIDTH_KEY, |settings| {
        number(settings.column_width.0 as f32)
    }),
    (VERTICAL_MARGIN_KEY, |settings| {
        number(settings.vertical_margin.0)
    }),
    (PICTURES_KEY, |settings| {
        Value::from(settings.pictures.name())
    }),
    (INTERFACE_FONT_KEY, |settings| {
        Value::from(settings.interface_font.0.as_str())
    }),
    (INTERFACE_SCALE_KEY, |settings| {
        number(settings.interface_scale.0)
    }),
];

fn font_or_book(picked: Option<&FontFamily>) -> Value {
    Value::from(picked.map_or(BOOK_VALUE, |FontFamily(name)| name))
}

#[derive(Debug, Clone, PartialEq)]
pub(super) struct Entry {
    pub(super) name: &'static str,
    value: Value,
}

#[derive(Debug)]
pub(super) struct NotSaved {
    pub(super) entries: Vec<Entry>,
    pub(super) mistake: Mistake,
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

pub(super) fn save_entries(folder: &Path, entries: &[Entry]) -> Result<(), NotSaved> {
    if entries.is_empty() {
        return Ok(());
    }
    let nothing_saved = |mistake| NotSaved {
        entries: entries.to_vec(),
        mistake,
    };
    let file = file_behind_links(folder.join(FILE_NAME));
    let old_text = match fs::read_to_string(&file) {
        Ok(text) => text,
        Err(error) if error.kind() == io::ErrorKind::NotFound => String::new(),
        Err(error) => {
            return Err(nothing_saved(Mistake::about_file(
                WORDS_FOR_UNREADABLE_FILE,
                &error,
            )));
        }
    };
    let mut text = old_text.clone();
    let mut not_saved: Option<NotSaved> = None;
    for entry in entries {
        match with_entry(&text, entry) {
            Ok(changed) => text = changed,
            Err(mistake) => not_saved
                .get_or_insert(NotSaved {
                    entries: Vec::new(),
                    mistake,
                })
                .entries
                .push(entry.clone()),
        }
    }
    if text != old_text {
        replace_writable_file(&file, &text)
            .map_err(|error| Mistake::about_file(WORDS_FOR_UNWRITABLE_FILE, &error))
            .map_err(nothing_saved)?;
    }
    not_saved.map_or(Ok(()), Err)
}

fn replace_writable_file(file: &Path, text: &str) -> io::Result<()> {
    match fs::OpenOptions::new().write(true).open(file) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => Err(error),
        _ => replace_in_one_step(file, text),
    }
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
    let has_default_value = entries_of(&Settings::default()).any(|default| default == *entry);
    if let Some((name, value)) = old_value {
        if !is_value_on_line_of(name, value, text) {
            return Err(Mistake {
                line: Some(LineNumber::holding(name.span().start, text)),
                what_is_wrong: format!("{} must be a single value", entry.name),
            });
        }
        if has_default_value {
            let (before, after) = (
                &text[..line_start_before(name.span().start, text)],
                &text[line_end_after(value.span().end, text)..],
            );
            return Ok(format!("{before}{after}"));
        }
        let (before, after) = (&text[..value.span().start], &text[value.span().end..]);
        return Ok(format!("{before}{}{after}", entry.value));
    }
    if has_default_value {
        return Ok(text.to_string());
    }
    let last_value_end = entries
        .iter()
        .filter(|(name, value)| is_value_on_line_of(name, value, text))
        .map(|(_, value)| value.span().end)
        .max();
    let new_line_start = match last_value_end {
        Some(end) => line_end_after(end, text),
        None if entries.is_empty() => text.len(),
        None => line_start_before(0, text),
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

fn line_start_before(offset: usize, text: &str) -> usize {
    match text[..offset].rfind('\n') {
        Some(line_break) => line_break + 1,
        None if text.starts_with(BYTE_ORDER_MARK) => BYTE_ORDER_MARK.len_utf8(),
        None => 0,
    }
}

fn line_end_after(offset: usize, text: &str) -> usize {
    text[offset..]
        .find('\n')
        .map_or(text.len(), |distance| offset + distance + 1)
}

fn is_value_on_line_of(
    name: &Spanned<DeString<'_>>,
    value: &Spanned<DeValue<'_>>,
    text: &str,
) -> bool {
    text.get(name.span().end..value.span().start)
        .is_some_and(|between| between.trim() == VALUE_SIGN)
}

fn number(number: f32) -> Value {
    if number.fract() == 0.0 {
        return Value::Integer(number as i64);
    }
    Value::Float(number.to_string().parse().unwrap_or(f64::from(number)))
}

#[cfg(test)]
mod tests;
