use std::collections::BTreeMap;
use std::error::Error;
use std::path::Path;
use std::process::ExitCode;

use crate::reference_books::{SizeOfBook, reference_books};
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

type NumbersOfEveryRound = BTreeMap<(SizeOfBook, Scenario, &'static str, Version), Vec<Number>>;

fn best_and_worst(numbers: &[Number]) -> Option<(Number, Number)> {
    let mut sorted = numbers.to_vec();
    sorted.sort_by(|one, other| one.partial_cmp(other).unwrap_or(std::cmp::Ordering::Equal));
    Some((*sorted.first()?, *sorted.last()?))
}

fn words_for_the_difference(
    of_the_commit: (Number, Number),
    of_the_current_code: (Number, Number),
) -> &'static str {
    let (best_of_the_commit, worst_of_the_commit) = of_the_commit;
    let (best_of_the_current_code, worst_of_the_current_code) = of_the_current_code;
    if best_of_the_current_code > worst_of_the_commit {
        "worse"
    } else if worst_of_the_current_code < best_of_the_commit {
        "better"
    } else {
        "no difference"
    }
}

pub fn compare(
    lege_of_the_commit: &Path,
    lege_of_the_current_code: &Path,
) -> Result<ExitCode, Box<dyn Error>> {
    let x_server = XServer::connect()?;
    let books = reference_books()?;
    let versions = [
        (Version::Commit, lege_of_the_commit),
        (Version::CurrentCode, lege_of_the_current_code),
    ];
    let mut numbers = NumbersOfEveryRound::new();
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
                    for measured in run.of(scenario)?.measured {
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
        "{:<8} {:<11} {:<49} {:<24} {:<24} difference",
        "book", "scenario", "what", "the commit", "the current code"
    );
    let mut is_the_current_code_worse = false;
    for ((book, scenario, what, version), of_the_commit) in &numbers {
        if *version != Version::Commit {
            continue;
        }
        let of_the_current_code = numbers.get(&(*book, *scenario, *what, Version::CurrentCode));
        let (Some(of_the_commit), Some(of_the_current_code)) = (
            best_and_worst(of_the_commit),
            of_the_current_code.and_then(|numbers| best_and_worst(numbers)),
        ) else {
            continue;
        };
        let difference = words_for_the_difference(of_the_commit, of_the_current_code);
        is_the_current_code_worse |= difference == "worse";
        println!(
            "{:<8} {:<11} {what:<49} {:<24} {:<24} {difference}",
            book.name(),
            scenario.name(),
            format!("{} to {}", of_the_commit.0, of_the_commit.1),
            format!("{} to {}", of_the_current_code.0, of_the_current_code.1),
        );
    }
    Ok(if is_the_current_code_worse {
        ExitCode::FAILURE
    } else {
        ExitCode::SUCCESS
    })
}
