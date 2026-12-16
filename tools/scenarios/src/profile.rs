use std::error::Error;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};

use crate::reference_books::{SizeOfBook, reference_books};
use crate::running_lege::{FoldersOfARun, ProgramToStart};
use crate::scenario::{Run, Scenario};
use crate::x_server::XServer;

const NAME_OF_THE_RECORDED_FILE: &str = "recorded";
const LINES_OF_THE_TOP_FUNCTIONS: usize = 60;
const SIGN_OF_A_COMMENT_OF_PERF: char = '#';

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KindOfProfile {
    Time,
    Memory,
}

impl KindOfProfile {
    pub fn named(name: &str) -> Option<KindOfProfile> {
        match name {
            "time" => Some(KindOfProfile::Time),
            "memory" => Some(KindOfProfile::Memory),
            _ => None,
        }
    }

    fn programs_around_lege(self, recorded: &Path) -> Vec<String> {
        let recorded = recorded.to_string_lossy().into_owned();
        match self {
            KindOfProfile::Time => ["perf", "record", "--output", &recorded, "--"]
                .map(String::from)
                .to_vec(),
            KindOfProfile::Memory => ["heaptrack", "--record-only", "--output", &recorded]
                .map(String::from)
                .to_vec(),
        }
    }

    fn program_that_prints(self, recorded: &Path) -> Command {
        match self {
            KindOfProfile::Time => {
                let mut perf = Command::new("perf");
                perf.args(["report", "--stdio", "--no-children"])
                    .args(["--fields", "overhead,dso,symbol"])
                    .args(["--percent-limit", "0.5", "--input"])
                    .arg(recorded);
                perf
            }
            KindOfProfile::Memory => {
                let mut heaptrack_print = Command::new("heaptrack_print");
                heaptrack_print
                    .args(["--print-allocators", "0", "--print-temporary", "0"])
                    .arg("--file")
                    .arg(recorded);
                heaptrack_print
            }
        }
    }
}

fn file_recorded_in(folder: &Path) -> Result<PathBuf, Box<dyn Error>> {
    std::fs::read_dir(folder)?
        .filter_map(|entry| entry.ok())
        .map(|entry| entry.path())
        .find(|path| {
            path.file_name().is_some_and(|name| {
                name.to_string_lossy()
                    .starts_with(NAME_OF_THE_RECORDED_FILE)
            })
        })
        .ok_or_else(|| "nothing was recorded".into())
}

pub fn profile(
    kind: KindOfProfile,
    scenario: Scenario,
    size_of_book: SizeOfBook,
    lege: &Path,
) -> Result<ExitCode, Box<dyn Error>> {
    let x_server = XServer::connect()?;
    let books = reference_books()?;
    let book = books
        .iter()
        .find(|book| book.size == size_of_book)
        .ok_or("there is no such reference book")?;
    let folder_of_the_recorded_file = FoldersOfARun::empty()?;
    let program = ProgramToStart {
        lege: lege.to_path_buf(),
        programs_around_lege: kind.programs_around_lege(
            &folder_of_the_recorded_file
                .path()
                .join(NAME_OF_THE_RECORDED_FILE),
        ),
    };
    let run = Run {
        x_server: &x_server,
        program: &program,
        book,
    };
    let outcome = run.of(scenario)?;
    for measured in &outcome.measured {
        println!("{}: {}", measured.what, measured.number);
    }
    let recorded = file_recorded_in(folder_of_the_recorded_file.path())?;
    let printed = kind.program_that_prints(&recorded).output()?;
    if !printed.status.success() {
        return Err(String::from_utf8_lossy(&printed.stderr)
            .trim()
            .to_string()
            .into());
    }
    String::from_utf8_lossy(&printed.stdout)
        .lines()
        .filter(|line| !line.trim().is_empty() && !line.starts_with(SIGN_OF_A_COMMENT_OF_PERF))
        .take(LINES_OF_THE_TOP_FUNCTIONS)
        .for_each(|line| println!("{}", line.trim_end()));
    Ok(ExitCode::SUCCESS)
}
