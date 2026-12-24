mod compare;
mod measure;
mod profile;
mod reference_books;
mod running_lege;
mod scenario;
mod workspace;
mod x_server;

use std::error::Error;
use std::path::Path;
use std::process::ExitCode;

use reference_books::BookSize;
use scenario::Scenario;

const WRONG_COMMAND_LINE_EXIT_CODE: u8 = 2;
const USAGE: &str = "usage:
  scenarios measure <lege>
  scenarios compare <lege of the commit> <lege of the current code>
  scenarios profile <time|memory> <scenario> [typical|large] <lege>
scenarios: start, turn, box, resize, settings, fonts, every-font, code-font, interface, scale, jump, search, whole-book, rest";

fn main() -> ExitCode {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let arguments: Vec<&str> = arguments.iter().map(String::as_str).collect();
    match run(&arguments) {
        Ok(exit_code) => exit_code,
        Err(error) => {
            eprintln!("scenarios: {error}");
            ExitCode::FAILURE
        }
    }
}

fn run(arguments: &[&str]) -> Result<ExitCode, Box<dyn Error>> {
    let _workspace = workspace::MeasuringWorkspace::show();
    match arguments {
        ["measure", lege] => measure::every_scenario(Path::new(lege)),
        ["compare", commit_lege, current_code_lege] => {
            compare::versions(Path::new(commit_lege), Path::new(current_code_lege))
        }
        ["profile", kind, scenario, lege] => {
            profile_named(kind, scenario, BookSize::Typical.name(), lege)
        }
        ["profile", kind, scenario, book, lege] => profile_named(kind, scenario, book, lege),
        _ => Ok(wrong_command_line()),
    }
}

fn wrong_command_line() -> ExitCode {
    eprintln!("{USAGE}");
    ExitCode::from(WRONG_COMMAND_LINE_EXIT_CODE)
}

fn profile_named(
    kind: &str,
    scenario: &str,
    book: &str,
    lege: &str,
) -> Result<ExitCode, Box<dyn Error>> {
    let (Some(kind), Some(scenario), Some(book)) = (
        profile::Kind::named(kind),
        Scenario::named(scenario),
        BookSize::named(book),
    ) else {
        return Ok(wrong_command_line());
    };
    profile::scenario(kind, scenario, book, Path::new(lege))
}
