use std::path::PathBuf;
use std::process::ExitCode;

use lege::command_line::{self, Request};
use session::Folders;

const EXIT_CODE_OF_A_WRONG_COMMAND_LINE: u8 = 2;
const VARIABLE_OF_THE_DATA_HOME: &str = "XDG_DATA_HOME";
const VARIABLE_OF_THE_CONFIG_HOME: &str = "XDG_CONFIG_HOME";
const VARIABLE_OF_THE_HOME_FOLDER: &str = "HOME";
const DATA_HOME_INSIDE_THE_HOME_FOLDER: &str = ".local/share";
const CONFIG_HOME_INSIDE_THE_HOME_FOLDER: &str = ".config";
const NAME_OF_THE_FOLDER_OF_LEGE: &str = "lege";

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
        Ok(Request::PrintDefaultConfig) => {
            print!("{}", session::config::default_config_file());
            return ExitCode::SUCCESS;
        }
        Err(mistake) => {
            eprintln!("{mistake}");
            return ExitCode::from(EXIT_CODE_OF_A_WRONG_COMMAND_LINE);
        }
    };
    let data = folder_of_lege_in(VARIABLE_OF_THE_DATA_HOME, DATA_HOME_INSIDE_THE_HOME_FOLDER);
    let config = folder_of_lege_in(
        VARIABLE_OF_THE_CONFIG_HOME,
        CONFIG_HOME_INSIDE_THE_HOME_FOLDER,
    );
    let (Some(data), Some(config)) = (data, config) else {
        eprintln!("lege: no folder for the saved state and the config file, since HOME is not set");
        return ExitCode::FAILURE;
    };
    lege::run(start, Folders { data, config });
    ExitCode::SUCCESS
}

fn folder_of_lege_in(
    variable_of_the_home: &str,
    home_inside_the_home_folder: &str,
) -> Option<PathBuf> {
    let home = std::env::var_os(variable_of_the_home)
        .map(PathBuf::from)
        .filter(|home| home.is_absolute())
        .or_else(|| {
            let home_folder = PathBuf::from(std::env::var_os(VARIABLE_OF_THE_HOME_FOLDER)?);
            Some(home_folder.join(home_inside_the_home_folder))
        })?;
    Some(home.join(NAME_OF_THE_FOLDER_OF_LEGE))
}
