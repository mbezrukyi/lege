use std::error::Error;
use std::time::{Duration, Instant};

use crate::reference_books::{ReferenceBook, SizeOfBook};
use crate::running_lege::{FoldersOfARun, ProgramToStart, RunningLege};
use crate::x_server::{KeyToPress, ProcessId, SizeInPixels, XServer};

const STARTS_OF_THE_LAST_BOOK: usize = 5;
const CHAPTERS_PASSED_TO_REACH_A_PAGE_OF_TEXT: usize = 4;
const PAGES_TURNED_AFTER_THE_CHAPTERS: usize = 3;
const PAGES_TURNED: usize = 200;
const KEY_THAT_TURNS_A_PAGE: char = 'j';
const KEY_THAT_OPENS_THE_TABLE_OF_CONTENTS: char = 't';
const KEYS_THAT_MOVE_DOWN_AND_THEN_UP: [char; 2] = ['j', 'k'];
const TIME_BETWEEN_TWO_REPEATS_OF_A_HELD_KEY: Duration = Duration::from_millis(40);
const ROWS_MOVED_DOWN_AND_THEN_UP: usize = 25;
const STEPS_OF_THE_TEXT_SIZE_UP_AND_THEN_DOWN: usize = 10;
const PERCENTS_OF_THE_FAR_PLACES: [u8; 20] = [
    5, 95, 15, 85, 25, 75, 35, 65, 45, 55, 10, 90, 20, 80, 30, 70, 40, 60, 3, 97,
];
const PERCENT_THAT_WAITS_FOR_THE_WHOLE_BOOK: &str = "50";
const WORDS_ONLY_AT_THE_END_OF_A_BOOK_OF_STANDARD_EBOOKS: &str = "you do good and not evil";
const PATIENCE_FOR_THE_WHOLE_BOOK: Duration = Duration::from_secs(180);
const PATIENCE_FOR_THE_FIRST_MATCH: Duration = Duration::from_secs(60);
const TIME_BEFORE_THE_REST_IS_MEASURED: Duration = Duration::from_secs(2);
const TIME_OF_THE_REST: Duration = Duration::from_secs(10);
const CLOCK_TICKS_IN_A_SECOND: f64 = 100.0;
const KIBIBYTES_IN_A_MEBIBYTE: f64 = 1024.0;
const FIELD_OF_THE_TIME_IN_USER_CODE: usize = 11;
const FIELD_OF_THE_TIME_IN_THE_KERNEL: usize = 12;
const START_OF_THE_LINE_OF_THE_MEMORY_IN_USE: &str = "VmRSS:";

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Scenario {
    Start,
    Turn,
    Box,
    Resize,
    Jump,
    Search,
    WholeBook,
    Rest,
}

impl Scenario {
    pub const EVERY: [Scenario; 8] = [
        Scenario::Start,
        Scenario::Turn,
        Scenario::Box,
        Scenario::Resize,
        Scenario::Jump,
        Scenario::Search,
        Scenario::WholeBook,
        Scenario::Rest,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Scenario::Start => "start",
            Scenario::Turn => "turn",
            Scenario::Box => "box",
            Scenario::Resize => "resize",
            Scenario::Jump => "jump",
            Scenario::Search => "search",
            Scenario::WholeBook => "whole-book",
            Scenario::Rest => "rest",
        }
    }

    pub fn named(name: &str) -> Option<Scenario> {
        Scenario::EVERY
            .into_iter()
            .find(|scenario| scenario.name() == name)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, PartialOrd)]
pub enum Number {
    Time(Duration),
    PercentOfOneCpu(f64),
    Mebibytes(f64),
}

impl Number {
    pub fn is_within(self, target: Number) -> bool {
        self <= target
    }
}

impl std::fmt::Display for Number {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Number::Time(time) if *time >= Duration::from_secs(1) => {
                write!(formatter, "{:.2} s", time.as_secs_f64())
            }
            Number::Time(time) => write!(formatter, "{:.1} ms", time.as_secs_f64() * 1000.0),
            Number::PercentOfOneCpu(percent) => write!(formatter, "{percent:.2} %"),
            Number::Mebibytes(mebibytes) => write!(formatter, "{mebibytes:.0} MiB"),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Measured {
    pub what: &'static str,
    pub number: Number,
    pub lowest_and_highest: Option<(Number, Number)>,
    pub target: Number,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Outcome {
    pub measured: Vec<Measured>,
    pub size_of_the_window: Option<SizeInPixels>,
}

fn median_with_target(what: &'static str, mut times: Vec<Duration>, target: Duration) -> Measured {
    times.sort();
    let time_at = |index: usize| Number::Time(times.get(index).copied().unwrap_or_default());
    Measured {
        what,
        number: time_at(times.len() / 2),
        lowest_and_highest: Some((time_at(0), time_at(times.len().saturating_sub(1)))),
        target: Number::Time(target),
    }
}

fn one_time(what: &'static str, time: Duration, target: Duration) -> Measured {
    Measured {
        what,
        number: Number::Time(time),
        lowest_and_highest: None,
        target: Number::Time(target),
    }
}

fn go_to_the_next_chapter(lege: &mut RunningLege<'_>) -> Result<(), Box<dyn Error>> {
    lege.type_text("]")?;
    lege.time_from_key_to_picture(KeyToPress::Character(']'))?;
    lege.wait_for_a_still_picture();
    Ok(())
}

fn go_to_a_page_of_text(lege: &mut RunningLege<'_>) -> Result<(), Box<dyn Error>> {
    for _ in 0..CHAPTERS_PASSED_TO_REACH_A_PAGE_OF_TEXT {
        go_to_the_next_chapter(lege)?;
    }
    Ok(())
}

fn wait_for_the_pass_over_the_whole_book(lege: &mut RunningLege<'_>) -> Result<(), Box<dyn Error>> {
    lege.type_text(PERCENT_THAT_WAITS_FOR_THE_WHOLE_BOOK)?;
    lege.time_from_key_to_picture_within(KeyToPress::Character('%'), PATIENCE_FOR_THE_WHOLE_BOOK)?;
    lege.wait_for_a_still_picture();
    Ok(())
}

fn press_as_a_held_key_does(
    lege: &mut RunningLege<'_>,
    key: char,
    repeats: usize,
) -> Result<Vec<Duration>, Box<dyn Error>> {
    let mut times = Vec::with_capacity(repeats);
    for _ in 0..repeats {
        let pressed_at = Instant::now();
        times.push(lege.time_from_key_to_picture(KeyToPress::Character(key))?);
        std::thread::sleep(
            TIME_BETWEEN_TWO_REPEATS_OF_A_HELD_KEY.saturating_sub(pressed_at.elapsed()),
        );
    }
    Ok(times)
}

fn clock_ticks_of(process: ProcessId) -> Result<f64, Box<dyn Error>> {
    let status = std::fs::read_to_string(format!("/proc/{}/stat", process.0))?;
    let after_the_name = status
        .rsplit_once(')')
        .ok_or("the status of the process cannot be read")?
        .1;
    let fields: Vec<&str> = after_the_name.split_whitespace().collect();
    let ticks_of = |field: usize| -> Result<f64, Box<dyn Error>> {
        Ok(fields
            .get(field)
            .ok_or("the status of the process is too short")?
            .parse()?)
    };
    Ok(ticks_of(FIELD_OF_THE_TIME_IN_USER_CODE)? + ticks_of(FIELD_OF_THE_TIME_IN_THE_KERNEL)?)
}

fn memory_in_use_of(process: ProcessId) -> Result<f64, Box<dyn Error>> {
    let status = std::fs::read_to_string(format!("/proc/{}/status", process.0))?;
    let kibibytes: f64 = status
        .lines()
        .find_map(|line| line.strip_prefix(START_OF_THE_LINE_OF_THE_MEMORY_IN_USE))
        .and_then(|rest| rest.split_whitespace().next())
        .ok_or("the memory of the process cannot be read")?
        .parse()?;
    Ok(kibibytes / KIBIBYTES_IN_A_MEBIBYTE)
}

struct Targets;

impl Targets {
    const TURN_OR_BOX: Duration = Duration::from_millis(6);
    const NEW_TEXT_SIZE: Duration = Duration::from_millis(30);
    const JUMP: Duration = Duration::from_millis(50);
    const WHOLE_BOOK: Duration = Duration::from_secs(1);
    const START: Duration = Duration::from_millis(100);
    const MEMORY: Number = Number::Mebibytes(250.0);
    const CPU_AT_REST: Number = Number::PercentOfOneCpu(0.0);

    fn first_match(size: SizeOfBook) -> Duration {
        match size {
            SizeOfBook::Typical => Duration::from_millis(50),
            SizeOfBook::Large => Duration::from_millis(500),
        }
    }
}

pub struct Run<'a> {
    pub x_server: &'a XServer,
    pub program: &'a ProgramToStart,
    pub book: &'a ReferenceBook,
}

impl<'a> Run<'a> {
    fn open_the_book(&self, folders: &FoldersOfARun) -> Result<RunningLege<'a>, Box<dyn Error>> {
        RunningLege::start(self.x_server, self.program, Some(&self.book.path), folders)
    }

    fn open_on_a_page_of_text(
        &self,
        folders: &FoldersOfARun,
    ) -> Result<RunningLege<'a>, Box<dyn Error>> {
        let mut lege = self.open_the_book(folders)?;
        lege.fill_the_screen()?;
        go_to_a_page_of_text(&mut lege)?;
        Ok(lege)
    }

    pub fn of(&self, scenario: Scenario) -> Result<Outcome, Box<dyn Error>> {
        let folders = FoldersOfARun::empty()?;
        match scenario {
            Scenario::Start => self.start(&folders),
            Scenario::Turn => self.turn(&folders),
            Scenario::Box => self.move_in_a_box(&folders),
            Scenario::Resize => self.resize(&folders),
            Scenario::Jump => self.jump(&folders),
            Scenario::Search => self.search(&folders),
            Scenario::WholeBook => self.pass_over_the_whole_book(&folders),
            Scenario::Rest => self.rest(&folders),
        }
    }

    fn start(&self, folders: &FoldersOfARun) -> Result<Outcome, Box<dyn Error>> {
        let mut lege = self.open_on_a_page_of_text(folders)?;
        press_as_a_held_key_does(
            &mut lege,
            KEY_THAT_TURNS_A_PAGE,
            PAGES_TURNED_AFTER_THE_CHAPTERS,
        )?;
        lege.quit()?;
        let mut times = Vec::new();
        let mut size_of_the_window = None;
        for _ in 0..STARTS_OF_THE_LAST_BOOK {
            let lege = RunningLege::start(self.x_server, self.program, None, folders)?;
            times.push(lege.time_from_start_to_the_first_page()?);
            size_of_the_window = lege.size_of_the_window();
            lege.wait_for_a_still_picture();
            lege.quit()?;
        }
        Ok(Outcome {
            measured: vec![median_with_target(
                "start to the first page",
                times,
                Targets::START,
            )],
            size_of_the_window,
        })
    }

    fn turn(&self, folders: &FoldersOfARun) -> Result<Outcome, Box<dyn Error>> {
        let mut lege = self.open_on_a_page_of_text(folders)?;
        let times = press_as_a_held_key_does(&mut lege, KEY_THAT_TURNS_A_PAGE, PAGES_TURNED)?;
        let size_of_the_window = lege.size_of_the_window();
        lege.quit()?;
        Ok(Outcome {
            measured: vec![median_with_target(
                "key to picture, a page turn",
                times,
                Targets::TURN_OR_BOX,
            )],
            size_of_the_window,
        })
    }

    fn move_in_a_box(&self, folders: &FoldersOfARun) -> Result<Outcome, Box<dyn Error>> {
        let mut lege = self.open_on_a_page_of_text(folders)?;
        let mut times =
            press_as_a_held_key_does(&mut lege, KEY_THAT_OPENS_THE_TABLE_OF_CONTENTS, 1)?;
        for key in KEYS_THAT_MOVE_DOWN_AND_THEN_UP {
            times.extend(press_as_a_held_key_does(
                &mut lege,
                key,
                ROWS_MOVED_DOWN_AND_THEN_UP,
            )?);
        }
        let size_of_the_window = lege.size_of_the_window();
        lege.time_from_key_to_picture(KeyToPress::Escape)?;
        lege.quit()?;
        Ok(Outcome {
            measured: vec![median_with_target(
                "key to picture, the table of contents",
                times,
                Targets::TURN_OR_BOX,
            )],
            size_of_the_window,
        })
    }

    fn resize(&self, folders: &FoldersOfARun) -> Result<Outcome, Box<dyn Error>> {
        let mut lege = self.open_on_a_page_of_text(folders)?;
        let mut times = Vec::new();
        for key in ['+', '-'] {
            for _ in 0..STEPS_OF_THE_TEXT_SIZE_UP_AND_THEN_DOWN {
                times.push(lege.time_from_key_to_picture(KeyToPress::Character(key))?);
                lege.wait_for_a_still_picture();
            }
        }
        let size_of_the_window = lege.size_of_the_window();
        lege.quit()?;
        Ok(Outcome {
            measured: vec![median_with_target(
                "key to picture, a new text size",
                times,
                Targets::NEW_TEXT_SIZE,
            )],
            size_of_the_window,
        })
    }

    fn jump(&self, folders: &FoldersOfARun) -> Result<Outcome, Box<dyn Error>> {
        let mut lege = self.open_on_a_page_of_text(folders)?;
        wait_for_the_pass_over_the_whole_book(&mut lege)?;
        let mut times = Vec::new();
        for percent in PERCENTS_OF_THE_FAR_PLACES {
            lege.type_text(&percent.to_string())?;
            times.push(lege.time_from_key_to_picture(KeyToPress::Character('%'))?);
            lege.wait_for_a_still_picture();
        }
        let size_of_the_window = lege.size_of_the_window();
        lege.quit()?;
        Ok(Outcome {
            measured: vec![median_with_target(
                "key to picture, a jump to a far place",
                times,
                Targets::JUMP,
            )],
            size_of_the_window,
        })
    }

    fn search(&self, folders: &FoldersOfARun) -> Result<Outcome, Box<dyn Error>> {
        let mut lege = self.open_on_a_page_of_text(folders)?;
        lege.type_text("/")?;
        lege.type_text(WORDS_ONLY_AT_THE_END_OF_A_BOOK_OF_STANDARD_EBOOKS)?;
        let time =
            lege.time_from_key_to_picture_within(KeyToPress::Enter, PATIENCE_FOR_THE_FIRST_MATCH)?;
        let size_of_the_window = lege.size_of_the_window();
        lege.wait_for_a_still_picture();
        lege.quit()?;
        Ok(Outcome {
            measured: vec![one_time(
                "first match, at the end of the book",
                time,
                Targets::first_match(self.book.size),
            )],
            size_of_the_window,
        })
    }

    fn pass_over_the_whole_book(&self, folders: &FoldersOfARun) -> Result<Outcome, Box<dyn Error>> {
        let mut lege = self.open_the_book(folders)?;
        lege.type_text(PERCENT_THAT_WAITS_FOR_THE_WHOLE_BOOK)?;
        let time = lege.time_from_start_to_the_picture_of(
            KeyToPress::Character('%'),
            PATIENCE_FOR_THE_WHOLE_BOOK,
        )?;
        let size_of_the_window = lege.size_of_the_window();
        lege.wait_for_a_still_picture();
        lege.quit()?;
        Ok(Outcome {
            measured: vec![one_time(
                "start to the end of the pass over the whole book",
                time,
                Targets::WHOLE_BOOK,
            )],
            size_of_the_window,
        })
    }

    fn rest(&self, folders: &FoldersOfARun) -> Result<Outcome, Box<dyn Error>> {
        let mut lege = self.open_on_a_page_of_text(folders)?;
        press_as_a_held_key_does(&mut lege, KEY_THAT_TURNS_A_PAGE, PAGES_TURNED)?;
        wait_for_the_pass_over_the_whole_book(&mut lege)?;
        std::thread::sleep(TIME_BEFORE_THE_REST_IS_MEASURED);
        let process = lege.process_id();
        let clock_ticks_before = clock_ticks_of(process)?;
        std::thread::sleep(TIME_OF_THE_REST);
        let clock_ticks_at_rest = clock_ticks_of(process)? - clock_ticks_before;
        let percent_of_one_cpu =
            clock_ticks_at_rest / CLOCK_TICKS_IN_A_SECOND / TIME_OF_THE_REST.as_secs_f64() * 100.0;
        let memory = memory_in_use_of(process)?;
        let size_of_the_window = lege.size_of_the_window();
        lege.quit()?;
        Ok(Outcome {
            measured: vec![
                Measured {
                    what: "memory after 200 pages",
                    number: Number::Mebibytes(memory),
                    lowest_and_highest: None,
                    target: Targets::MEMORY,
                },
                Measured {
                    what: "CPU at rest over 10 s",
                    number: Number::PercentOfOneCpu(percent_of_one_cpu),
                    lowest_and_highest: None,
                    target: Targets::CPU_AT_REST,
                },
            ],
            size_of_the_window,
        })
    }
}
