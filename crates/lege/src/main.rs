use std::path::PathBuf;
use std::process::ExitCode;

use lege::command_line::{self, Request};

const EXIT_CODE_OF_A_WRONG_COMMAND_LINE: u8 = 2;
const VARIABLE_OF_THE_DATA_HOME: &str = "XDG_DATA_HOME";
const VARIABLE_OF_THE_HOME_FOLDER: &str = "HOME";
const DATA_HOME_INSIDE_THE_HOME_FOLDER: &str = ".local/share";
const NAME_OF_THE_DATA_FOLDER: &str = "lege";

fn main() -> ExitCode {
    let start = match command_line::parse(std::env::args_os().skip(1)) {
        Ok(Request::Start(start)) => start,
        Ok(Request::PrintHelp) => {
            print!("{}", command_line::HELP);
            return ExitCode::SUCCESS;
        }
        Ok(Request::PrintVersion) => {
            println!("{}", command_line::VERSION);
            return ExitCode::SUCCESS;
        }
        Err(mistake) => {
            eprintln!("{mistake}");
            return ExitCode::from(EXIT_CODE_OF_A_WRONG_COMMAND_LINE);
        }
    };
    let Some(data_folder) = data_folder() else {
        eprintln!("lege: no folder for the saved state, since HOME is not set");
        return ExitCode::FAILURE;
    };
    lege::run(start, &data_folder);
    ExitCode::SUCCESS
}

fn data_folder() -> Option<PathBuf> {
    let data_home = std::env::var_os(VARIABLE_OF_THE_DATA_HOME)
        .map(PathBuf::from)
        .filter(|data_home| data_home.is_absolute())
        .or_else(|| {
            let home_folder = PathBuf::from(std::env::var_os(VARIABLE_OF_THE_HOME_FOLDER)?);
            Some(home_folder.join(DATA_HOME_INSIDE_THE_HOME_FOLDER))
        })?;
    Some(data_home.join(NAME_OF_THE_DATA_FOLDER))
}
