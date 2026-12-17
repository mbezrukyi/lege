use std::error::Error;
use std::path::Path;
use std::process::ExitCode;

use crate::reference_books;
use crate::running_lege::ProgramToStart;
use crate::scenario::{Measured, Run, Scenario};
use crate::x_server::{WindowSize, XServer};

const BYTES_PER_MEGABYTE: f64 = 1_000_000.0;
const BINARY_SIZE_TARGET: Megabytes = Megabytes(30.0);

#[derive(Debug, Clone, Copy, PartialEq, PartialOrd)]
struct Megabytes(f64);

fn size_of(file: &Path) -> std::io::Result<Megabytes> {
    Ok(Megabytes(
        std::fs::metadata(file)?.len() as f64 / BYTES_PER_MEGABYTE,
    ))
}

pub fn words_for_meeting(is_target_met: bool) -> &'static str {
    if is_target_met { "met" } else { "missed" }
}

fn print_row(book: &str, scenario: &str, measured: &Measured, window_size: Option<WindowSize>) {
    let lowest_and_highest = measured
        .lowest_and_highest
        .map(|(lowest, highest)| format!("({lowest} to {highest})"))
        .unwrap_or_default();
    let window_size = window_size
        .map(|size| format!("{}x{}", size.width.0, size.height.0))
        .unwrap_or_default();
    println!(
        "{book:<8} {scenario:<11} {:<49} {:>9} {lowest_and_highest:<22} {:>8}  {:<7} {window_size}",
        measured.what,
        measured.number.to_string(),
        measured.target.to_string(),
        words_for_meeting(measured.number.is_within(measured.target)),
    );
}

pub fn every_scenario(lege: &Path) -> Result<ExitCode, Box<dyn Error>> {
    let x_server = XServer::connect()?;
    let books = reference_books::all()?;
    let program = ProgramToStart {
        lege: lege.to_path_buf(),
        programs_around_lege: Vec::new(),
    };
    println!(
        "{:<8} {:<11} {:<49} {:>9} {:<22} {:>8}  {:<7} window",
        "book", "scenario", "what", "number", "(lowest to highest)", "target", ""
    );
    let mut has_scenario_failed = false;
    for book in &books {
        for scenario in Scenario::EVERY {
            let run = Run {
                x_server: &x_server,
                program: &program,
                book,
            };
            match run.of(scenario) {
                Ok(outcome) => {
                    for measured in &outcome.measured {
                        print_row(
                            book.size.name(),
                            scenario.name(),
                            measured,
                            outcome.window_size,
                        );
                    }
                }
                Err(error) => {
                    has_scenario_failed = true;
                    println!(
                        "{:<8} {:<11} failed: {error}",
                        book.size.name(),
                        scenario.name()
                    );
                }
            }
        }
    }
    let binary_size = size_of(lege)?;
    println!(
        "{:<8} {:<11} {:<49} {:>9} {:<22} {:>8}  {}",
        "",
        "",
        "size of the binary",
        format!("{:.1} MB", binary_size.0),
        "",
        format!("{:.0} MB", BINARY_SIZE_TARGET.0),
        words_for_meeting(binary_size <= BINARY_SIZE_TARGET),
    );
    Ok(if has_scenario_failed {
        ExitCode::FAILURE
    } else {
        ExitCode::SUCCESS
    })
}
