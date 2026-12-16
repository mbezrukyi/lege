use std::error::Error;
use std::path::Path;
use std::process::ExitCode;

use crate::reference_books::reference_books;
use crate::running_lege::ProgramToStart;
use crate::scenario::{Measured, Run, Scenario};
use crate::x_server::{SizeInPixels, XServer};

const BYTES_IN_A_MEGABYTE: f64 = 1_000_000.0;
const TARGET_OF_THE_BINARY_IN_MEGABYTES: f64 = 30.0;

pub fn words_for_meeting(is_target_met: bool) -> &'static str {
    if is_target_met { "met" } else { "missed" }
}

fn print_row(book: &str, scenario: &str, measured: &Measured, window: Option<SizeInPixels>) {
    let lowest_and_highest = measured
        .lowest_and_highest
        .map(|(lowest, highest)| format!("({lowest} to {highest})"))
        .unwrap_or_default();
    let window = window
        .map(|size| format!("{}x{}", size.width, size.height))
        .unwrap_or_default();
    println!(
        "{book:<8} {scenario:<11} {:<49} {:>9} {lowest_and_highest:<22} {:>8}  {:<7} {window}",
        measured.what,
        measured.number.to_string(),
        measured.target.to_string(),
        words_for_meeting(measured.number.is_within(measured.target)),
    );
}

pub fn measure(lege: &Path) -> Result<ExitCode, Box<dyn Error>> {
    let x_server = XServer::connect()?;
    let books = reference_books()?;
    let program = ProgramToStart {
        lege: lege.to_path_buf(),
        programs_around_lege: Vec::new(),
    };
    println!(
        "{:<8} {:<11} {:<49} {:>9} {:<22} {:>8}  {:<7} window",
        "book", "scenario", "what", "number", "(lowest to highest)", "target", ""
    );
    let mut has_a_scenario_failed = false;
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
                            outcome.size_of_the_window,
                        );
                    }
                }
                Err(error) => {
                    has_a_scenario_failed = true;
                    println!(
                        "{:<8} {:<11} failed: {error}",
                        book.size.name(),
                        scenario.name()
                    );
                }
            }
        }
    }
    let megabytes_of_the_binary = std::fs::metadata(lege)?.len() as f64 / BYTES_IN_A_MEGABYTE;
    println!(
        "{:<8} {:<11} {:<49} {:>9} {:<22} {:>8}  {}",
        "",
        "",
        "size of the binary",
        format!("{megabytes_of_the_binary:.1} MB"),
        "",
        format!("{TARGET_OF_THE_BINARY_IN_MEGABYTES:.0} MB"),
        words_for_meeting(megabytes_of_the_binary <= TARGET_OF_THE_BINARY_IN_MEGABYTES),
    );
    Ok(if has_a_scenario_failed {
        ExitCode::FAILURE
    } else {
        ExitCode::SUCCESS
    })
}
