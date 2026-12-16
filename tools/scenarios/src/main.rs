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

use reference_books::SizeOfBook;
use scenario::Scenario;

const EXIT_CODE_OF_A_WRONG_COMMAND_LINE: u8 = 2;
const USAGE: &str = "usage:
  scenarios measure <lege>
  scenarios compare <lege of the commit> <lege of the current code>
  scenarios profile <time|memory> <scenario> [typical|large] <lege>
scenarios: start, turn, box, resize, jump, search, whole-book, rest";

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
    let _workspace = workspace::WorkspaceForMeasuring::show();
    match arguments {
        ["measure", lege] => measure::measure(Path::new(lege)),
        ["compare", lege_of_the_commit, lege_of_the_current_code] => compare::compare(
            Path::new(lege_of_the_commit),
            Path::new(lege_of_the_current_code),
        ),
        ["profile", kind, scenario, lege] => {
            profile_named(kind, scenario, SizeOfBook::Typical.name(), lege)
        }
        ["profile", kind, scenario, book, lege] => profile_named(kind, scenario, book, lege),
        _ => Ok(wrong_command_line()),
    }
}

fn wrong_command_line() -> ExitCode {
    eprintln!("{USAGE}");
    ExitCode::from(EXIT_CODE_OF_A_WRONG_COMMAND_LINE)
}

fn profile_named(
    kind: &str,
    scenario: &str,
    book: &str,
    lege: &str,
) -> Result<ExitCode, Box<dyn Error>> {
    let (Some(kind), Some(scenario), Some(book)) = (
        profile::KindOfProfile::named(kind),
        Scenario::named(scenario),
        SizeOfBook::named(book),
    ) else {
        return Ok(wrong_command_line());
    };
    profile::profile(kind, scenario, book, Path::new(lege))
}
