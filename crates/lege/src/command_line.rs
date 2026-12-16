use std::ffi::OsString;
use std::fmt;
use std::path::PathBuf;

use session::Start;

pub const HELP: &str = "\
lege - a Vim-driven reader of EPUB books

Usage: lege [BOOK]

With no BOOK, lege opens the last book.
With a folder, it opens the file picker there.

Options:
      --default-config   Print the default config file
  -h, --help             Print this help
  -V, --version          Print the version

Press ? inside lege for the keys.
";
pub const VERSION: &str = concat!("lege ", env!("CARGO_PKG_VERSION"));

const START_OF_AN_OPTION: &[u8] = b"-";
const END_OF_THE_OPTIONS: &str = "--";
const MOST_BOOKS_OF_ONE_START: usize = 1;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Request {
    Start(Start),
    PrintHelp,
    PrintVersion,
    PrintDefaultConfig,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Mistake {
    UnknownOption(OsString),
    SeveralBooks(usize),
}

pub fn parse(arguments: impl IntoIterator<Item = OsString>) -> Result<Request, Mistake> {
    let mut books: Vec<PathBuf> = Vec::new();
    let mut is_help_asked = false;
    let mut is_version_asked = false;
    let mut is_default_config_asked = false;
    let mut are_options_over = false;
    for argument in arguments {
        let bytes = argument.as_encoded_bytes();
        let is_option =
            !are_options_over && bytes.starts_with(START_OF_AN_OPTION) && bytes.len() > 1;
        if !is_option {
            books.push(PathBuf::from(argument));
            continue;
        }
        match argument.to_str() {
            Some(END_OF_THE_OPTIONS) => are_options_over = true,
            Some("-h" | "--help") => is_help_asked = true,
            Some("-V" | "--version") => is_version_asked = true,
            Some("--default-config") => is_default_config_asked = true,
            _ => return Err(Mistake::UnknownOption(argument)),
        }
    }
    if is_help_asked {
        return Ok(Request::PrintHelp);
    }
    if is_version_asked {
        return Ok(Request::PrintVersion);
    }
    if is_default_config_asked {
        return Ok(Request::PrintDefaultConfig);
    }
    if books.len() > MOST_BOOKS_OF_ONE_START {
        return Err(Mistake::SeveralBooks(books.len()));
    }
    Ok(Request::Start(
        books.pop().map_or(Start::LastBook, Start::Path),
    ))
}

impl fmt::Display for Mistake {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Mistake::UnknownOption(option) => write!(
                formatter,
                "lege: unknown option '{}'\nTry 'lege --help'.",
                option.to_string_lossy()
            ),
            Mistake::SeveralBooks(count) => {
                write!(formatter, "lege: expected one book, got {count}")
            }
        }
    }
}

#[cfg(test)]
mod tests;
