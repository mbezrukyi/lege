use std::error::Error;
use std::time::{Duration, Instant};

use crate::reference_books::ReferenceBook;
use crate::running_lege::{ProgramToStart, RunFolder, RunningLege};
use crate::x_server::{KeyToPress, ProcessId, WindowSize, XServer};

const LAST_BOOK_STARTS: usize = 5;
const CHAPTERS_BEFORE_TEXT_PAGE: usize = 4;
const PAGES_TURNED_AFTER_CHAPTERS: usize = 3;
const PAGES_TURNED: usize = 200;
const PAGE_TURN_KEY: char = 'j';
const TABLE_OF_CONTENTS_KEY: char = 't';
const SETTINGS_BOX_KEY: char = 's';
const DOWN_THEN_UP_KEYS: [char; 2] = ['j', 'k'];
const HELD_KEY_REPEAT_TIME: Duration = Duration::from_millis(40);
const ROWS_MOVED_EACH_WAY: usize = 25;
const LARGER_THEN_SMALLER_KEYS: [char; 2] = ['+', '-'];
const NEXT_THEN_PREVIOUS_CHOICE_KEYS: [char; 2] = ['l', 'h'];
const TEXT_SIZE_STEPS_EACH_WAY: usize = 10;
const FONT_STEPS_EACH_WAY: usize = 8;
const TIMES_BOX_IS_OPENED_AGAIN: usize = 10;
const KEY_TO_LINE_WITH_TEXT_SIZE: &str = "j";
const KEYS_TO_LAST_FONT: [&str; 2] = ["l", "999l"];
const PRESSES_WITH_SAME_PICTURE_AT_LIST_START: usize = 2;
const CODE_FONT_LINE: FontLine = FontLine {
    key_toward_it: KeyToPress::Character('j'),
    presses_to_it: 2,
    keys_before_first_new_font: "l",
    keys_to_new_and_shown_fonts: ['h', 'l'],
    fonts_on_way: 3,
};
const INTERFACE_FONT_LINE: FontLine = FontLine {
    key_toward_it: KeyToPress::Tab,
    presses_to_it: 3,
    keys_before_first_new_font: "",
    keys_to_new_and_shown_fonts: ['l', 'h'],
    fonts_on_way: FONT_STEPS_EACH_WAY,
};
const KEY_FROM_INTERFACE_FONT_TO_SCALE: &str = "j";
const KEYS_THROUGH_EVERY_SCALE: [(char, usize); 3] = [('l', 5), ('h', 7), ('l', 2)];
const FAR_PLACES: [Percent; 20] = [
    Percent(5.0),
    Percent(95.0),
    Percent(15.0),
    Percent(85.0),
    Percent(25.0),
    Percent(75.0),
    Percent(35.0),
    Percent(65.0),
    Percent(45.0),
    Percent(55.0),
    Percent(10.0),
    Percent(90.0),
    Percent(20.0),
    Percent(80.0),
    Percent(30.0),
    Percent(70.0),
    Percent(40.0),
    Percent(60.0),
    Percent(3.0),
    Percent(97.0),
];
const BOOK_MIDDLE: Percent = Percent(50.0);
const WORDS_ONLY_AT_BOOK_END: &str = "you do good and not evil";
const PATIENCE_FOR_WHOLE_BOOK: Duration = Duration::from_secs(180);
const PATIENCE_FOR_FIRST_MATCH: Duration = Duration::from_secs(60);
const TIME_BEFORE_REST: Duration = Duration::from_secs(2);
const REST_TIME: Duration = Duration::from_secs(10);
const CLOCK_TICKS_PER_SECOND: f64 = 100.0;
const KIBIBYTES_PER_MEBIBYTE: f64 = 1024.0;
const PERCENT_PER_WHOLE: f64 = 100.0;
const USER_TIME_FIELD: usize = 11;
const KERNEL_TIME_FIELD: usize = 12;
const MEMORY_LINE_START: &str = "Pss:";
const FILE_PAGES_LINE_START: &str = "Pss_File:";

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Scenario {
    Start,
    Turn,
    Box,
    Resize,
    Settings,
    Fonts,
    EveryFont,
    CodeFont,
    InterfaceFont,
    InterfaceScale,
    Jump,
    Search,
    WholeBook,
    Rest,
}

impl Scenario {
    pub const EVERY: [Scenario; 14] = [
        Scenario::Start,
        Scenario::Turn,
        Scenario::Box,
        Scenario::Resize,
        Scenario::Settings,
        Scenario::Fonts,
        Scenario::EveryFont,
        Scenario::CodeFont,
        Scenario::InterfaceFont,
        Scenario::InterfaceScale,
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
            Scenario::Settings => "settings",
            Scenario::Fonts => "fonts",
            Scenario::EveryFont => "every-font",
            Scenario::CodeFont => "code-font",
            Scenario::InterfaceFont => "interface",
            Scenario::InterfaceScale => "scale",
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

struct FontLine {
    key_toward_it: KeyToPress,
    presses_to_it: usize,
    keys_before_first_new_font: &'static str,
    keys_to_new_and_shown_fonts: [char; 2],
    fonts_on_way: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, PartialOrd)]
pub struct Percent(f64);

#[derive(Debug, Clone, Copy, PartialEq, PartialOrd)]
pub struct Mebibytes(f64);

#[derive(Clone, Copy)]
struct Kibibytes(f64);

impl std::ops::Sub for Kibibytes {
    type Output = Kibibytes;

    fn sub(self, other: Kibibytes) -> Kibibytes {
        Kibibytes(self.0 - other.0)
    }
}

impl From<Kibibytes> for Mebibytes {
    fn from(size: Kibibytes) -> Mebibytes {
        Mebibytes(size.0 / KIBIBYTES_PER_MEBIBYTE)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, PartialOrd)]
pub enum Number {
    Time(Duration),
    CpuUse(Percent),
    Memory(Mebibytes),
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
            Number::CpuUse(cpu_use) => write!(formatter, "{:.2} %", cpu_use.0),
            Number::Memory(memory) => write!(formatter, "{:.0} MiB", memory.0),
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
    pub window_size: Option<WindowSize>,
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

fn go_to_next_chapter(lege: &mut RunningLege<'_>) -> Result<(), Box<dyn Error>> {
    lege.type_text("]")?;
    lege.time_from_key_to_picture(KeyToPress::Character(']'))?;
    lege.wait_for_still_picture();
    Ok(())
}

fn go_to_text_page(lege: &mut RunningLege<'_>) -> Result<(), Box<dyn Error>> {
    for _ in 0..CHAPTERS_BEFORE_TEXT_PAGE {
        go_to_next_chapter(lege)?;
    }
    Ok(())
}

fn wait_for_whole_book_pass(lege: &mut RunningLege<'_>) -> Result<(), Box<dyn Error>> {
    lege.type_text(&BOOK_MIDDLE.0.to_string())?;
    lege.time_from_key_to_picture_within(KeyToPress::Character('%'), PATIENCE_FOR_WHOLE_BOOK)?;
    lege.wait_for_still_picture();
    Ok(())
}

fn press_as_held_key(
    lege: &mut RunningLege<'_>,
    key: char,
    repeats: usize,
) -> Result<Vec<Duration>, Box<dyn Error>> {
    let mut times = Vec::with_capacity(repeats);
    for _ in 0..repeats {
        let pressed_at = Instant::now();
        times.push(lege.time_from_key_to_picture(KeyToPress::Character(key))?);
        std::thread::sleep(HELD_KEY_REPEAT_TIME.saturating_sub(pressed_at.elapsed()));
    }
    Ok(times)
}

fn step(
    lege: &mut RunningLege<'_>,
    key: char,
    step_count: usize,
) -> Result<Vec<Duration>, Box<dyn Error>> {
    let mut times = Vec::with_capacity(step_count);
    for _ in 0..step_count {
        times.push(lege.time_from_key_to_picture(KeyToPress::Character(key))?);
        lege.wait_for_still_picture();
    }
    Ok(times)
}

fn step_text_size_each_way(
    lege: &mut RunningLege<'_>,
    keys: [char; 2],
) -> Result<Vec<Duration>, Box<dyn Error>> {
    let mut times = Vec::new();
    for key in keys {
        times.extend(step(lege, key, TEXT_SIZE_STEPS_EACH_WAY)?);
    }
    Ok(times)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct FontCount(usize);

fn go_through_every_font(lege: &mut RunningLege<'_>) -> Result<FontCount, Box<dyn Error>> {
    for keys in KEYS_TO_LAST_FONT {
        lege.type_text(keys)?;
        lege.wait_for_still_picture();
    }
    let [_, previous] = NEXT_THEN_PREVIOUS_CHOICE_KEYS;
    let mut fonts_shown = FontCount(0);
    let mut presses_with_same_picture = 0;
    while presses_with_same_picture < PRESSES_WITH_SAME_PICTURE_AT_LIST_START {
        match lege.shows_new_picture_after(KeyToPress::Character(previous))? {
            true => {
                fonts_shown.0 += 1;
                presses_with_same_picture = 0;
            }
            false => presses_with_same_picture += 1,
        }
    }
    std::thread::sleep(TIME_BEFORE_REST);
    Ok(fonts_shown)
}

fn cpu_time_of(process: ProcessId) -> Result<Duration, Box<dyn Error>> {
    let status = std::fs::read_to_string(format!("/proc/{}/stat", process.0))?;
    let after_name = status
        .rsplit_once(')')
        .ok_or("the status of the process cannot be read")?
        .1;
    let fields: Vec<&str> = after_name.split_whitespace().collect();
    let time_in = |field: usize| -> Result<Duration, Box<dyn Error>> {
        let clock_ticks: f64 = fields
            .get(field)
            .ok_or("the status of the process is too short")?
            .parse()?;
        Ok(Duration::from_secs_f64(
            clock_ticks / CLOCK_TICKS_PER_SECOND,
        ))
    };
    Ok(time_in(USER_TIME_FIELD)? + time_in(KERNEL_TIME_FIELD)?)
}

#[derive(Clone, Copy)]
struct MemoryInUse {
    whole: Mebibytes,
    without_file_pages: Mebibytes,
}

fn memory_in_use_of(process: ProcessId) -> Result<MemoryInUse, Box<dyn Error>> {
    let sizes = std::fs::read_to_string(format!("/proc/{}/smaps_rollup", process.0))?;
    let memory_after = |line_start: &str| -> Result<Kibibytes, Box<dyn Error>> {
        let size = sizes
            .lines()
            .find_map(|line| line.strip_prefix(line_start))
            .and_then(|rest| rest.split_whitespace().next())
            .ok_or("the memory of the process cannot be read")?;
        Ok(Kibibytes(size.parse()?))
    };
    let whole = memory_after(MEMORY_LINE_START)?;
    let file_pages = memory_after(FILE_PAGES_LINE_START)?;
    Ok(MemoryInUse {
        whole: whole.into(),
        without_file_pages: (whole - file_pages).into(),
    })
}

fn measured_memory(what: &'static str, memory: Mebibytes) -> Measured {
    Measured {
        what,
        number: Number::Memory(memory),
        lowest_and_highest: None,
        target: Targets::MEMORY,
    }
}

struct Targets;

impl Targets {
    const TURN_OR_BOX: Duration = Duration::from_millis(6);
    const NEW_TEXT_SIZE: Duration = Duration::from_millis(20);
    const JUMP: Duration = Duration::from_millis(50);
    const WHOLE_BOOK: Duration = Duration::from_millis(700);
    const FIRST_MATCH: Duration = Duration::from_millis(40);
    const START: Duration = Duration::from_millis(100);
    const MEMORY: Number = Number::Memory(Mebibytes(250.0));
    const CPU_AT_REST: Number = Number::CpuUse(Percent(0.0));
}

pub struct Run<'a> {
    pub x_server: &'a XServer,
    pub program: &'a ProgramToStart,
    pub book: &'a ReferenceBook,
}

impl<'a> Run<'a> {
    fn open_book(&self, run_folder: &RunFolder) -> Result<RunningLege<'a>, Box<dyn Error>> {
        RunningLege::start(
            self.x_server,
            self.program,
            Some(&self.book.path),
            run_folder,
        )
    }

    fn open_on_text_page(&self, run_folder: &RunFolder) -> Result<RunningLege<'a>, Box<dyn Error>> {
        let mut lege = self.open_book(run_folder)?;
        lege.fill_screen()?;
        go_to_text_page(&mut lege)?;
        Ok(lege)
    }

    pub fn of(&self, scenario: Scenario) -> Result<Outcome, Box<dyn Error>> {
        let run_folder = RunFolder::empty()?;
        match scenario {
            Scenario::Start => self.start(&run_folder),
            Scenario::Turn => self.turn(&run_folder),
            Scenario::Box => self.move_in_box(&run_folder),
            Scenario::Resize => self.resize(&run_folder),
            Scenario::Settings => self.change_text_size_in_settings_box(&run_folder),
            Scenario::Fonts => self.change_font_in_settings_box(&run_folder),
            Scenario::EveryFont => self.show_every_font_twice(&run_folder),
            Scenario::CodeFont => self.change_font_on(&CODE_FONT_LINE, &run_folder),
            Scenario::InterfaceFont => self.change_font_on(&INTERFACE_FONT_LINE, &run_folder),
            Scenario::InterfaceScale => self.change_interface_scale(&run_folder),
            Scenario::Jump => self.jump(&run_folder),
            Scenario::Search => self.search(&run_folder),
            Scenario::WholeBook => self.pass_over_whole_book(&run_folder),
            Scenario::Rest => self.rest(&run_folder),
        }
    }

    fn start(&self, run_folder: &RunFolder) -> Result<Outcome, Box<dyn Error>> {
        let mut lege = self.open_on_text_page(run_folder)?;
        press_as_held_key(&mut lege, PAGE_TURN_KEY, PAGES_TURNED_AFTER_CHAPTERS)?;
        lege.quit()?;
        let mut times = Vec::new();
        let mut window_size = None;
        for _ in 0..LAST_BOOK_STARTS {
            let lege = RunningLege::start(self.x_server, self.program, None, run_folder)?;
            times.push(lege.time_from_start_to_first_page()?);
            window_size = lege.window_size();
            lege.wait_for_still_picture();
            lege.quit()?;
        }
        Ok(Outcome {
            measured: vec![median_with_target(
                "start to the first page",
                times,
                Targets::START,
            )],
            window_size,
        })
    }

    fn turn(&self, run_folder: &RunFolder) -> Result<Outcome, Box<dyn Error>> {
        let mut lege = self.open_on_text_page(run_folder)?;
        let times = press_as_held_key(&mut lege, PAGE_TURN_KEY, PAGES_TURNED)?;
        let window_size = lege.window_size();
        lege.quit()?;
        Ok(Outcome {
            measured: vec![median_with_target(
                "key to picture, a page turn",
                times,
                Targets::TURN_OR_BOX,
            )],
            window_size,
        })
    }

    fn move_in_box(&self, run_folder: &RunFolder) -> Result<Outcome, Box<dyn Error>> {
        let mut lege = self.open_on_text_page(run_folder)?;
        let mut times = press_as_held_key(&mut lege, TABLE_OF_CONTENTS_KEY, 1)?;
        lege.wait_for_still_picture();
        for key in DOWN_THEN_UP_KEYS {
            times.extend(press_as_held_key(&mut lege, key, ROWS_MOVED_EACH_WAY)?);
        }
        let window_size = lege.window_size();
        lege.time_from_key_to_picture(KeyToPress::Escape)?;
        lege.quit()?;
        Ok(Outcome {
            measured: vec![median_with_target(
                "key to picture, the table of contents",
                times,
                Targets::TURN_OR_BOX,
            )],
            window_size,
        })
    }

    fn resize(&self, run_folder: &RunFolder) -> Result<Outcome, Box<dyn Error>> {
        let mut lege = self.open_on_text_page(run_folder)?;
        let times = step_text_size_each_way(&mut lege, LARGER_THEN_SMALLER_KEYS)?;
        let window_size = lege.window_size();
        lege.quit()?;
        Ok(Outcome {
            measured: vec![median_with_target(
                "key to picture, a new text size",
                times,
                Targets::NEW_TEXT_SIZE,
            )],
            window_size,
        })
    }

    fn change_text_size_in_settings_box(
        &self,
        run_folder: &RunFolder,
    ) -> Result<Outcome, Box<dyn Error>> {
        let mut lege = self.open_on_text_page(run_folder)?;
        lege.time_from_key_to_picture(KeyToPress::Character(SETTINGS_BOX_KEY))?;
        lege.wait_for_still_picture();
        lege.type_text(KEY_TO_LINE_WITH_TEXT_SIZE)?;
        lege.wait_for_still_picture();
        let times = step_text_size_each_way(&mut lege, NEXT_THEN_PREVIOUS_CHOICE_KEYS)?;
        let window_size = lege.window_size();
        lege.time_from_key_to_picture(KeyToPress::Escape)?;
        lege.quit()?;
        Ok(Outcome {
            measured: vec![median_with_target(
                "key to picture, a new text size in the box",
                times,
                Targets::NEW_TEXT_SIZE,
            )],
            window_size,
        })
    }

    fn change_font_in_settings_box(
        &self,
        run_folder: &RunFolder,
    ) -> Result<Outcome, Box<dyn Error>> {
        let mut lege = self.open_on_text_page(run_folder)?;
        let memory_before = memory_in_use_of(lege.process_id())?;
        let open_box = KeyToPress::Character(SETTINGS_BOX_KEY);
        let first_opening = lege.time_from_key_to_picture(open_box)?;
        lege.wait_for_still_picture();
        let mut later_openings = Vec::new();
        for _ in 0..TIMES_BOX_IS_OPENED_AGAIN {
            lege.time_from_key_to_picture(KeyToPress::Escape)?;
            lege.wait_for_still_picture();
            later_openings.push(lege.time_from_key_to_picture(open_box)?);
            lege.wait_for_still_picture();
        }
        let [next, previous] = NEXT_THEN_PREVIOUS_CHOICE_KEYS;
        let fonts_shown_first = step(&mut lege, next, FONT_STEPS_EACH_WAY)?;
        let fonts_shown_again = step(&mut lege, previous, FONT_STEPS_EACH_WAY)?;
        let memory_after = memory_in_use_of(lege.process_id())?;
        let window_size = lege.window_size();
        lege.time_from_key_to_picture(KeyToPress::Escape)?;
        lege.quit()?;
        Ok(Outcome {
            measured: vec![
                one_time(
                    "key to picture, the settings box opened first",
                    first_opening,
                    Targets::NEW_TEXT_SIZE,
                ),
                median_with_target(
                    "key to picture, the settings box opened again",
                    later_openings,
                    Targets::NEW_TEXT_SIZE,
                ),
                median_with_target(
                    "key to picture, a font shown first",
                    fonts_shown_first,
                    Targets::NEW_TEXT_SIZE,
                ),
                median_with_target(
                    "key to picture, a font shown again",
                    fonts_shown_again,
                    Targets::NEW_TEXT_SIZE,
                ),
                measured_memory("memory before the settings box", memory_before.whole),
                measured_memory("memory after the fonts", memory_after.whole),
            ],
            window_size,
        })
    }

    fn change_font_on(
        &self,
        line: &FontLine,
        run_folder: &RunFolder,
    ) -> Result<Outcome, Box<dyn Error>> {
        let mut lege = self.open_on_text_page(run_folder)?;
        lege.time_from_key_to_picture(KeyToPress::Character(SETTINGS_BOX_KEY))?;
        lege.wait_for_still_picture();
        let mut time_to_line = Duration::ZERO;
        for _ in 0..line.presses_to_it {
            time_to_line = lege.time_from_key_to_picture(line.key_toward_it)?;
            lege.wait_for_still_picture();
        }
        lege.type_text(line.keys_before_first_new_font)?;
        lege.wait_for_still_picture();
        let [to_new, to_shown] = line.keys_to_new_and_shown_fonts;
        let fonts_shown_first = step(&mut lege, to_new, line.fonts_on_way)?;
        let fonts_shown_again = step(&mut lege, to_shown, line.fonts_on_way)?;
        let memory_after = memory_in_use_of(lege.process_id())?;
        let window_size = lege.window_size();
        lege.time_from_key_to_picture(KeyToPress::Escape)?;
        lege.quit()?;
        Ok(Outcome {
            measured: vec![
                one_time(
                    "key to picture, coming to the line",
                    time_to_line,
                    Targets::NEW_TEXT_SIZE,
                ),
                median_with_target(
                    "key to picture, a font shown first",
                    fonts_shown_first,
                    Targets::NEW_TEXT_SIZE,
                ),
                median_with_target(
                    "key to picture, a font shown again",
                    fonts_shown_again,
                    Targets::NEW_TEXT_SIZE,
                ),
                measured_memory("memory after the fonts", memory_after.whole),
            ],
            window_size,
        })
    }

    fn change_interface_scale(&self, run_folder: &RunFolder) -> Result<Outcome, Box<dyn Error>> {
        let mut lege = self.open_on_text_page(run_folder)?;
        lege.time_from_key_to_picture(KeyToPress::Character(SETTINGS_BOX_KEY))?;
        lege.wait_for_still_picture();
        for _ in 0..INTERFACE_FONT_LINE.presses_to_it {
            lege.time_from_key_to_picture(INTERFACE_FONT_LINE.key_toward_it)?;
            lege.wait_for_still_picture();
        }
        lege.type_text(KEY_FROM_INTERFACE_FONT_TO_SCALE)?;
        lege.wait_for_still_picture();
        let mut times = Vec::new();
        for (key, step_count) in KEYS_THROUGH_EVERY_SCALE {
            times.extend(step(&mut lege, key, step_count)?);
        }
        let window_size = lege.window_size();
        lege.time_from_key_to_picture(KeyToPress::Escape)?;
        lege.quit()?;
        Ok(Outcome {
            measured: vec![median_with_target(
                "key to picture, a new interface scale",
                times,
                Targets::NEW_TEXT_SIZE,
            )],
            window_size,
        })
    }

    fn show_every_font_twice(&self, run_folder: &RunFolder) -> Result<Outcome, Box<dyn Error>> {
        let mut lege = self.open_on_text_page(run_folder)?;
        std::thread::sleep(TIME_BEFORE_REST);
        let before = memory_in_use_of(lege.process_id())?;
        lege.time_from_key_to_picture(KeyToPress::Character(SETTINGS_BOX_KEY))?;
        lege.wait_for_still_picture();
        let fonts_in_first_round = go_through_every_font(&mut lege)?;
        let shown_once = memory_in_use_of(lege.process_id())?;
        let fonts_in_second_round = go_through_every_font(&mut lege)?;
        if fonts_in_first_round != fonts_in_second_round {
            return Err(format!(
                "the first round showed {fonts_in_first_round:?}, and the second {fonts_in_second_round:?}"
            )
            .into());
        }
        let shown_twice = memory_in_use_of(lege.process_id())?;
        let window_size = lege.window_size();
        lege.time_from_key_to_picture(KeyToPress::Escape)?;
        lege.quit()?;
        Ok(Outcome {
            measured: vec![
                measured_memory("memory before the fonts", before.whole),
                measured_memory("memory, every font shown once", shown_once.whole),
                measured_memory("memory, every font shown twice", shown_twice.whole),
                measured_memory(
                    "without file pages, before the fonts",
                    before.without_file_pages,
                ),
                measured_memory(
                    "without file pages, every font shown once",
                    shown_once.without_file_pages,
                ),
                measured_memory(
                    "without file pages, every font shown twice",
                    shown_twice.without_file_pages,
                ),
            ],
            window_size,
        })
    }

    fn jump(&self, run_folder: &RunFolder) -> Result<Outcome, Box<dyn Error>> {
        let mut lege = self.open_on_text_page(run_folder)?;
        wait_for_whole_book_pass(&mut lege)?;
        let mut times = Vec::new();
        for place in FAR_PLACES {
            lege.type_text(&place.0.to_string())?;
            times.push(lege.time_from_key_to_picture(KeyToPress::Character('%'))?);
            lege.wait_for_still_picture();
        }
        let window_size = lege.window_size();
        lege.quit()?;
        Ok(Outcome {
            measured: vec![median_with_target(
                "key to picture, a jump to a far place",
                times,
                Targets::JUMP,
            )],
            window_size,
        })
    }

    fn search(&self, run_folder: &RunFolder) -> Result<Outcome, Box<dyn Error>> {
        let mut lege = self.open_on_text_page(run_folder)?;
        lege.type_text("/")?;
        lege.type_text(WORDS_ONLY_AT_BOOK_END)?;
        let time =
            lege.time_from_key_to_picture_within(KeyToPress::Enter, PATIENCE_FOR_FIRST_MATCH)?;
        let window_size = lege.window_size();
        lege.wait_for_still_picture();
        lege.quit()?;
        Ok(Outcome {
            measured: vec![one_time(
                "first match, at the end of the book",
                time,
                Targets::FIRST_MATCH,
            )],
            window_size,
        })
    }

    fn pass_over_whole_book(&self, run_folder: &RunFolder) -> Result<Outcome, Box<dyn Error>> {
        let mut lege = self.open_book(run_folder)?;
        lege.type_text(&BOOK_MIDDLE.0.to_string())?;
        let time = lege
            .time_from_start_to_picture_of(KeyToPress::Character('%'), PATIENCE_FOR_WHOLE_BOOK)?;
        let window_size = lege.window_size();
        lege.wait_for_still_picture();
        lege.quit()?;
        Ok(Outcome {
            measured: vec![one_time(
                "start to the end of the pass over the whole book",
                time,
                Targets::WHOLE_BOOK,
            )],
            window_size,
        })
    }

    fn rest(&self, run_folder: &RunFolder) -> Result<Outcome, Box<dyn Error>> {
        let mut lege = self.open_on_text_page(run_folder)?;
        press_as_held_key(&mut lege, PAGE_TURN_KEY, PAGES_TURNED)?;
        wait_for_whole_book_pass(&mut lege)?;
        std::thread::sleep(TIME_BEFORE_REST);
        let process = lege.process_id();
        let cpu_time_before = cpu_time_of(process)?;
        std::thread::sleep(REST_TIME);
        let cpu_time_at_rest = cpu_time_of(process)?.saturating_sub(cpu_time_before);
        let cpu_use = Percent(cpu_time_at_rest.div_duration_f64(REST_TIME) * PERCENT_PER_WHOLE);
        let memory = memory_in_use_of(process)?;
        let window_size = lege.window_size();
        lege.quit()?;
        Ok(Outcome {
            measured: vec![
                measured_memory("memory after 200 pages", memory.whole),
                Measured {
                    what: "CPU at rest over 10 s",
                    number: Number::CpuUse(cpu_use),
                    lowest_and_highest: None,
                    target: Targets::CPU_AT_REST,
                },
            ],
            window_size,
        })
    }
}
