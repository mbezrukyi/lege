use std::process::{Command, Output};

const EXIT_CODE_OF_A_WRONG_COMMAND_LINE: i32 = 2;
const HELP: &str = "\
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

fn lege_with_no_display(arguments: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_lege"))
        .args(arguments)
        .env_remove("DISPLAY")
        .env_remove("WAYLAND_DISPLAY")
        .output()
        .unwrap()
}

fn assert_prints_and_succeeds(arguments: &[&str], standard_output: &str) {
    let output = lege_with_no_display(arguments);
    assert!(output.status.success(), "{arguments:?}: {}", output.status);
    assert_eq!(String::from_utf8_lossy(&output.stdout), standard_output);
    assert_eq!(String::from_utf8_lossy(&output.stderr), "");
}

fn assert_is_a_wrong_command_line(arguments: &[&str], standard_error: &str) {
    let output = lege_with_no_display(arguments);
    assert_eq!(
        output.status.code(),
        Some(EXIT_CODE_OF_A_WRONG_COMMAND_LINE),
        "{arguments:?}"
    );
    assert_eq!(String::from_utf8_lossy(&output.stderr), standard_error);
    assert_eq!(String::from_utf8_lossy(&output.stdout), "");
}

#[test]
fn help_prints_to_the_standard_output_with_exit_code_0_and_no_window() {
    assert_prints_and_succeeds(&["--help"], HELP);
    assert_prints_and_succeeds(&["-h"], HELP);
}

#[test]
fn version_prints_to_the_standard_output_with_exit_code_0_and_no_window() {
    let version = concat!("lege ", env!("CARGO_PKG_VERSION"), "\n");
    assert_prints_and_succeeds(&["--version"], version);
    assert_prints_and_succeeds(&["-V"], version);
}

#[test]
fn the_default_config_prints_to_the_standard_output_with_exit_code_0_and_no_window() {
    assert_prints_and_succeeds(
        &["--default-config"],
        &session::config::default_config_file(),
    );
}

#[test]
fn an_unknown_option_prints_two_lines_with_exit_code_2_and_no_window() {
    assert_is_a_wrong_command_line(
        &["--foo"],
        "lege: unknown option '--foo'\nTry 'lege --help'.\n",
    );
}

#[test]
fn several_books_print_their_count_with_exit_code_2_and_no_window() {
    assert_is_a_wrong_command_line(
        &["one.epub", "two.epub", "three.epub"],
        "lege: expected one book, got 3\n",
    );
}
