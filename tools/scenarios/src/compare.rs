use std::collections::BTreeMap;
use std::error::Error;
use std::path::Path;
use std::process::ExitCode;

use crate::reference_books::{self, BookSize};
use crate::running_lege::ProgramToStart;
use crate::scenario::{Number, Run, Scenario};
use crate::x_server::XServer;

const ROUNDS: usize = 5;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Version {
    Commit,
    CurrentCode,
}

impl Version {
    fn name(self) -> &'static str {
        match self {
            Version::Commit => "the commit",
            Version::CurrentCode => "the current code",
        }
    }
}

type RoundNumbers = BTreeMap<(BookSize, Scenario, &'static str, Version), Vec<Number>>;

#[derive(Clone, Copy)]
struct Spread {
    best: Number,
    median: Number,
    worst: Number,
}

impl Spread {
    fn of(numbers: &[Number]) -> Option<Spread> {
        let mut sorted = numbers.to_vec();
        sorted.sort_by(|one, other| one.partial_cmp(other).unwrap_or(std::cmp::Ordering::Equal));
        Some(Spread {
            best: *sorted.first()?,
            median: *sorted.get(sorted.len() / 2)?,
            worst: *sorted.last()?,
        })
    }
}

impl std::fmt::Display for Spread {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            formatter,
            "{} ({} to {})",
            self.median, self.best, self.worst
        )
    }
}

fn words_for_difference(commit: Spread, current_code: Spread) -> &'static str {
    if current_code.best > commit.worst {
        "worse"
    } else if current_code.worst < commit.best {
        "better"
    } else {
        "no difference"
    }
}

pub fn versions(commit_lege: &Path, current_code_lege: &Path) -> Result<ExitCode, Box<dyn Error>> {
    let x_server = XServer::connect()?;
    let books = reference_books::all()?;
    let versions = [
        (Version::Commit, commit_lege),
        (Version::CurrentCode, current_code_lege),
    ];
    let mut numbers = RoundNumbers::new();
    for round in 1..=ROUNDS {
        for (version, lege) in versions {
            let program = ProgramToStart {
                lege: lege.to_path_buf(),
                programs_around_lege: Vec::new(),
            };
            for book in &books {
                for scenario in Scenario::EVERY {
                    eprintln!(
                        "round {round} of {ROUNDS}: {} on the {} book, {}",
                        scenario.name(),
                        book.size.name(),
                        version.name()
                    );
                    let run = Run {
                        x_server: &x_server,
                        program: &program,
                        book,
                    };
                    let outcome = match (run.of(scenario), version) {
                        (Ok(outcome), _) => outcome,
                        (Err(error), Version::Commit) => {
                            eprintln!("not measured in {}: {error}", version.name());
                            continue;
                        }
                        (Err(error), Version::CurrentCode) => return Err(error),
                    };
                    for measured in outcome.measured {
                        numbers
                            .entry((book.size, scenario, measured.what, version))
                            .or_default()
                            .push(measured.number);
                    }
                }
            }
        }
    }
    println!(
        "{:<8} {:<11} {:<49} {:<34} {:<34} difference",
        "book", "scenario", "what", "the commit, median (best to worst)", "the current code"
    );
    let mut is_current_code_worse = false;
    for ((book, scenario, what, version), commit) in &numbers {
        if *version != Version::Commit {
            continue;
        }
        let current_code = numbers.get(&(*book, *scenario, *what, Version::CurrentCode));
        let (Some(commit), Some(current_code)) = (
            Spread::of(commit),
            current_code.and_then(|numbers| Spread::of(numbers)),
        ) else {
            continue;
        };
        let difference = words_for_difference(commit, current_code);
        is_current_code_worse |= difference == "worse";
        println!(
            "{:<8} {:<11} {what:<49} {:<34} {:<34} {difference}",
            book.name(),
            scenario.name(),
            commit.to_string(),
            current_code.to_string(),
        );
    }
    Ok(if is_current_code_worse {
        ExitCode::FAILURE
    } else {
        ExitCode::SUCCESS
    })
}
