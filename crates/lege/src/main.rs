use std::path::PathBuf;
use std::process::ExitCode;

const EXIT_CODE_OF_A_WRONG_COMMAND_LINE: u8 = 2;

fn main() -> ExitCode {
    let mut arguments = std::env::args_os().skip(1);
    let (Some(path), None) = (arguments.next(), arguments.next()) else {
        eprintln!("usage: lege <book.epub>");
        return ExitCode::from(EXIT_CODE_OF_A_WRONG_COMMAND_LINE);
    };
    match lege::run(&PathBuf::from(path)) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("lege: {error}");
            ExitCode::FAILURE
        }
    }
}
