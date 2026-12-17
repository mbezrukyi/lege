use std::error::Error;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};

use crate::reference_books::{self, BookSize};
use crate::running_lege::{ProgramToStart, RunFolder};
use crate::scenario::{Run, Scenario};
use crate::x_server::XServer;

const RECORDED_FILE_NAME: &str = "recorded";
const TOP_FUNCTION_LINE_COUNT: usize = 60;
const PERF_COMMENT_SIGN: char = '#';

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Time,
    Memory,
}

impl Kind {
    pub fn named(name: &str) -> Option<Kind> {
        match name {
            "time" => Some(Kind::Time),
            "memory" => Some(Kind::Memory),
            _ => None,
        }
    }

    fn programs_around_lege(self, recorded: &Path) -> Vec<String> {
        let recorded = recorded.to_string_lossy().into_owned();
        match self {
            Kind::Time => ["perf", "record", "--output", &recorded, "--"]
                .map(String::from)
                .to_vec(),
            Kind::Memory => ["heaptrack", "--record-only", "--output", &recorded]
                .map(String::from)
                .to_vec(),
        }
    }

    fn program_that_prints(self, recorded: &Path) -> Command {
        match self {
            Kind::Time => {
                let mut perf = Command::new("perf");
                perf.args(["report", "--stdio", "--no-children"])
                    .args(["--fields", "overhead,dso,symbol"])
                    .args(["--percent-limit", "0.5", "--input"])
                    .arg(recorded);
                perf
            }
            Kind::Memory => {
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
            path.file_name()
                .is_some_and(|name| name.to_string_lossy().starts_with(RECORDED_FILE_NAME))
        })
        .ok_or_else(|| "nothing was recorded".into())
}

pub fn scenario(
    kind: Kind,
    scenario: Scenario,
    book_size: BookSize,
    lege: &Path,
) -> Result<ExitCode, Box<dyn Error>> {
    let x_server = XServer::connect()?;
    let books = reference_books::all()?;
    let book = books
        .iter()
        .find(|book| book.size == book_size)
        .ok_or("there is no such reference book")?;
    let recorded_file_folder = RunFolder::empty()?;
    let program = ProgramToStart {
        lege: lege.to_path_buf(),
        programs_around_lege: kind
            .programs_around_lege(&recorded_file_folder.path().join(RECORDED_FILE_NAME)),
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
    let recorded = file_recorded_in(recorded_file_folder.path())?;
    let printed = kind.program_that_prints(&recorded).output()?;
    if !printed.status.success() {
        return Err(String::from_utf8_lossy(&printed.stderr)
            .trim()
            .to_string()
            .into());
    }
    String::from_utf8_lossy(&printed.stdout)
        .lines()
        .filter(|line| !line.trim().is_empty() && !line.starts_with(PERF_COMMENT_SIGN))
        .take(TOP_FUNCTION_LINE_COUNT)
        .for_each(|line| println!("{}", line.trim_end()));
    Ok(ExitCode::SUCCESS)
}
