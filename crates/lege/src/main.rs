use std::path::PathBuf;
use std::process::ExitCode;

use lege::command_line::{self, Request};
use session::Folders;

const MISTAKE_EXIT_CODE: u8 = 2;
const DATA_HOME_VARIABLE: &str = "XDG_DATA_HOME";
const CONFIG_HOME_VARIABLE: &str = "XDG_CONFIG_HOME";
const HOME_FOLDER_VARIABLE: &str = "HOME";
const DEFAULT_DATA_HOME: &str = ".local/share";
const DEFAULT_CONFIG_HOME: &str = ".config";
const LEGE_FOLDER_NAME: &str = "lege";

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
            return ExitCode::from(MISTAKE_EXIT_CODE);
        }
    };
    let data = lege_folder(DATA_HOME_VARIABLE, DEFAULT_DATA_HOME);
    let config = lege_folder(CONFIG_HOME_VARIABLE, DEFAULT_CONFIG_HOME);
    let (Some(data), Some(config)) = (data, config) else {
        eprintln!("lege: no folder for the saved state and the config file, since HOME is not set");
        return ExitCode::FAILURE;
    };
    lege::run(start, Folders { data, config });
    ExitCode::SUCCESS
}

fn lege_folder(home_variable: &str, default_home: &str) -> Option<PathBuf> {
    let home = std::env::var_os(home_variable)
        .map(PathBuf::from)
        .filter(|home| home.is_absolute())
        .or_else(|| {
            let home_folder = PathBuf::from(std::env::var_os(HOME_FOLDER_VARIABLE)?);
            Some(home_folder.join(default_home))
        })?;
    Some(home.join(LEGE_FOLDER_NAME))
}
