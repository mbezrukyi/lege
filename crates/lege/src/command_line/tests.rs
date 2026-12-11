use std::ffi::OsString;
use std::path::PathBuf;

use session::Start;

use super::{Mistake, Request, parse};

fn parsed(arguments: &[&str]) -> Result<Request, Mistake> {
    parse(arguments.iter().map(OsString::from))
}

fn start_with(book: &str) -> Result<Request, Mistake> {
    Ok(Request::Start(Start::Path(PathBuf::from(book))))
}

#[test]
fn no_argument_starts_with_the_last_book() {
    assert_eq!(parsed(&[]), Ok(Request::Start(Start::LastBook)));
}

#[test]
fn one_argument_is_the_book() {
    assert_eq!(parsed(&["book.epub"]), start_with("book.epub"));
}

#[test]
fn several_books_are_a_mistake_that_names_their_count() {
    let mistake = parsed(&["one.epub", "two.epub", "three.epub"]).unwrap_err();
    assert_eq!(mistake, Mistake::SeveralBooks(3));
    assert_eq!(mistake.to_string(), "lege: expected one book, got 3");
}

#[test]
fn help_and_version_each_have_a_long_and_a_short_form() {
    assert_eq!(parsed(&["--help"]), Ok(Request::PrintHelp));
    assert_eq!(parsed(&["-h"]), Ok(Request::PrintHelp));
    assert_eq!(parsed(&["--version"]), Ok(Request::PrintVersion));
    assert_eq!(parsed(&["-V"]), Ok(Request::PrintVersion));
}

#[test]
fn an_unknown_option_is_a_mistake_of_two_lines() {
    let mistake = parsed(&["--foo"]).unwrap_err();
    assert_eq!(mistake, Mistake::UnknownOption(OsString::from("--foo")));
    assert_eq!(
        mistake.to_string(),
        "lege: unknown option '--foo'\nTry 'lege --help'."
    );
}

#[test]
fn a_small_v_is_no_option() {
    assert_eq!(
        parsed(&["-v"]),
        Err(Mistake::UnknownOption(OsString::from("-v")))
    );
}

#[test]
fn an_option_goes_before_a_book_and_before_too_many_books() {
    assert_eq!(
        parsed(&["--version", "book.epub"]),
        Ok(Request::PrintVersion)
    );
    assert_eq!(
        parsed(&["one.epub", "two.epub", "-h"]),
        Ok(Request::PrintHelp)
    );
    assert_eq!(parsed(&["-V", "--help"]), Ok(Request::PrintHelp));
}

#[test]
fn an_unknown_option_goes_before_help() {
    assert_eq!(
        parsed(&["--help", "--foo"]),
        Err(Mistake::UnknownOption(OsString::from("--foo")))
    );
}

#[test]
fn two_dashes_end_the_options() {
    assert_eq!(
        parsed(&["--", "-odd-name.epub"]),
        start_with("-odd-name.epub")
    );
    assert_eq!(parsed(&["--", "--help"]), start_with("--help"));
    assert_eq!(parsed(&["--", "--"]), start_with("--"));
}

#[test]
fn one_dash_alone_is_a_book() {
    assert_eq!(parsed(&["-"]), start_with("-"));
}

#[test]
fn the_command_line_is_judged_with_no_look_at_the_disk() {
    assert_eq!(
        parsed(&["/no/such/folder/book.epub"]),
        start_with("/no/such/folder/book.epub")
    );
}

#[test]
fn the_default_config_has_only_a_long_form_and_goes_after_help_and_version() {
    assert_eq!(
        parsed(&["--default-config"]),
        Ok(Request::PrintDefaultConfig)
    );
    assert_eq!(
        parsed(&["--default-config", "book.epub"]),
        Ok(Request::PrintDefaultConfig)
    );
    assert_eq!(
        parsed(&["--default-config", "--help"]),
        Ok(Request::PrintHelp)
    );
    assert_eq!(
        parsed(&["--default-config", "-V"]),
        Ok(Request::PrintVersion)
    );
}
