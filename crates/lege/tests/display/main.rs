#![allow(clippy::unwrap_used, clippy::expect_used)]

#[path = "../../../../tests/test_book.rs"]
mod test_book;
#[path = "../../../../tests/test_folder.rs"]
mod test_folder;

mod wayland;
mod x11;

use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

const PATIENCE: Duration = Duration::from_secs(30);
const POLL_INTERVAL: Duration = Duration::from_millis(50);
const LIGHT_CHANNEL_THRESHOLD: u8 = 0x80;
const LEAST_LIGHT_PIXELS_OF_A_PAGE: usize = 500;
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

fn shows_a_page(pixels: &[u8]) -> bool {
    let light_pixels = pixels
        .as_chunks::<CHANNELS_OF_A_PIXEL>()
        .0
        .iter()
        .filter(|pixel| pixel[0] > LIGHT_CHANNEL_THRESHOLD)
        .count();
    light_pixels > LEAST_LIGHT_PIXELS_OF_A_PAGE
}

pub fn a_book_opens_a_page_turns_and_lege_quits(display: &dyn Display) {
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

    display.press("q");
    let status = wait_for("lege to quit", || lege.0.try_wait().unwrap());
    assert!(status.success(), "lege ended with {status}");
}
