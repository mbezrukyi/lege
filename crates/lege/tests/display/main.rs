#![allow(clippy::unwrap_used, clippy::expect_used)]

#[path = "../../../../tests/test_book.rs"]
mod test_book;
#[path = "../../../../tests/test_folder.rs"]
mod test_folder;

mod command_line;
mod wayland;
mod x11;

use std::io::Read;
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

const PATIENCE: Duration = Duration::from_secs(30);
const POLL_INTERVAL: Duration = Duration::from_millis(50);
const LIGHT_CHANNEL_THRESHOLD: u8 = 0x80;
const LEAST_LIGHT_PIXELS_OF_A_PAGE: usize = 500;
const LEAST_LIGHT_PIXELS_OF_THE_EMPTY_WINDOW: usize = 100;
const CHANNELS_OF_A_PIXEL: usize = 3;
const VARIABLE_OF_THE_DATA_HOME: &str = "XDG_DATA_HOME";

pub struct KilledOnDrop(pub Child);

impl Drop for KilledOnDrop {
    fn drop(&mut self) {
        self.0.kill().ok();
        self.0.wait().ok();
    }
}

pub trait Display {
    fn command(&self, program: &str) -> Command;
    fn press(&self, key: &str);
    fn press_enter(&self);
    fn pixels(&self) -> Option<Vec<u8>>;
}

pub fn wait_for<T>(what: &str, mut attempt: impl FnMut() -> Option<T>) -> T {
    let start = Instant::now();
    loop {
        if let Some(value) = attempt() {
            return value;
        }
        assert!(start.elapsed() < PATIENCE, "gave up waiting for {what}");
        std::thread::sleep(POLL_INTERVAL);
    }
}

pub fn output_of(command: &mut Command) -> Option<Vec<u8>> {
    let output = command.stderr(Stdio::null()).output().ok()?;
    output.status.success().then_some(output.stdout)
}

fn light_pixels(pixels: &[u8]) -> usize {
    pixels
        .as_chunks::<CHANNELS_OF_A_PIXEL>()
        .0
        .iter()
        .filter(|pixel| pixel[0] > LIGHT_CHANNEL_THRESHOLD)
        .count()
}

fn shows_a_page(pixels: &[u8]) -> bool {
    light_pixels(pixels) > LEAST_LIGHT_PIXELS_OF_A_PAGE
}

fn shows_the_empty_window(pixels: &[u8]) -> bool {
    light_pixels(pixels) > LEAST_LIGHT_PIXELS_OF_THE_EMPTY_WINDOW
}

pub fn a_missing_book_opens_the_empty_window_and_lege_quits(display: &dyn Display) {
    let data_home = test_folder::empty();
    let mut lege = KilledOnDrop(
        display
            .command(env!("CARGO_BIN_EXE_lege"))
            .arg(data_home.join("missing.epub"))
            .env(VARIABLE_OF_THE_DATA_HOME, &data_home)
            .stderr(Stdio::piped())
            .spawn()
            .unwrap(),
    );
    wait_for("the empty window", || {
        display
            .pixels()
            .filter(|pixels| shows_the_empty_window(pixels))
    });

    display.press("q");
    let status = wait_for("lege to quit", || lege.0.try_wait().unwrap());
    assert!(status.success(), "lege ended with {status}");
    let mut standard_error = String::new();
    lege.0
        .stderr
        .take()
        .unwrap()
        .read_to_string(&mut standard_error)
        .unwrap();
    assert!(
        standard_error.contains("lege: no such file: "),
        "the standard error output was {standard_error:?}"
    );
    assert!(std::fs::read_dir(&data_home).unwrap().next().is_none());
}

pub fn a_book_opens_a_page_turns_and_the_quit_command_quits(display: &dyn Display) {
    let book = test_book::zipped("three-chapters");
    let mut lege = KilledOnDrop(
        display
            .command(env!("CARGO_BIN_EXE_lege"))
            .arg(&book)
            .env(VARIABLE_OF_THE_DATA_HOME, test_folder::empty())
            .spawn()
            .unwrap(),
    );
    let first_page = wait_for("the first page", || {
        display.pixels().filter(|pixels| shows_a_page(pixels))
    });

    display.press("j");
    wait_for("the second page", || {
        display
            .pixels()
            .filter(|pixels| shows_a_page(pixels) && *pixels != first_page)
    });

    display.press(":");
    display.press("q");
    display.press_enter();
    let status = wait_for("lege to quit", || lege.0.try_wait().unwrap());
    assert!(status.success(), "lege ended with {status}");
}
