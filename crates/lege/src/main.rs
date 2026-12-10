use std::path::PathBuf;
use std::process::ExitCode;

const EXIT_CODE_OF_A_WRONG_COMMAND_LINE: u8 = 2;
const VARIABLE_OF_THE_DATA_HOME: &str = "XDG_DATA_HOME";
const VARIABLE_OF_THE_HOME_FOLDER: &str = "HOME";
const DATA_HOME_INSIDE_THE_HOME_FOLDER: &str = ".local/share";
const NAME_OF_THE_DATA_FOLDER: &str = "lege";

fn main() -> ExitCode {
    let Some(data_folder) = data_folder() else {
        eprintln!("lege: no folder for the saved state, since HOME is not set");
        return ExitCode::FAILURE;
    };
    let mut arguments = std::env::args_os().skip(1);
    let book_path = match (arguments.next(), arguments.next()) {
        (Some(path), None) => PathBuf::from(path),
        (None, _) => match session::last_book(&data_folder) {
            Some(last_book) => last_book,
            None => {
                eprintln!("lege: there is no last book");
                return ExitCode::FAILURE;
            }
        },
        (Some(_), Some(_)) => {
            eprintln!("usage: lege [book.epub]");
            return ExitCode::from(EXIT_CODE_OF_A_WRONG_COMMAND_LINE);
        }
    };
    match lege::run(&book_path, &data_folder) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("lege: {error}");
            ExitCode::FAILURE
        }
    }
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
