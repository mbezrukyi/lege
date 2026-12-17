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
const LEAST_LIGHT_PIXELS_ON_PAGE: usize = 500;
const LEAST_LIGHT_PIXELS_IN_EMPTY_WINDOW: usize = 100;
const CHANNELS_PER_PIXEL: usize = 3;
const DATA_HOME_VARIABLE: &str = "XDG_DATA_HOME";
const PROGRAM_FOLDERS_VARIABLE: &str = "PATH";
const OPENED_ADDRESS_VARIABLE: &str = "LEGE_TEST_OPENED_ADDRESS";
const WEB_ADDRESS_OPENER: &str = "xdg-open";
const OPENER_THAT_WRITES_ITS_ADDRESS: &str =
    "#!/bin/sh\nprintf '%s' \"$1\" > \"$LEGE_TEST_OPENED_ADDRESS\"\n";
const THREE_CHAPTERS_TITLE: &str = "Three Chapters";
const FULLSCREEN_KEY: &str = "F";
const FULLSCREEN_CONTAINER_IN_TREE: &str = "\"fullscreen_mode\":1";
const LINK_LABELS_KEY: &str = "f";
const WEB_LINK_LABEL: &str = "b";
const WEB_LINK_ADDRESS: &str = "https://example.org/tides";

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
    fn has_window_titled(&self, title: &str) -> bool;
    fn fullscreen_containers(&self) -> Option<usize>;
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
        .as_chunks::<CHANNELS_PER_PIXEL>()
        .0
        .iter()
        .filter(|pixel| pixel[0] > LIGHT_CHANNEL_THRESHOLD)
        .count()
}

fn shows_page(pixels: &[u8]) -> bool {
    light_pixels(pixels) > LEAST_LIGHT_PIXELS_ON_PAGE
}

fn shows_empty_window(pixels: &[u8]) -> bool {
    light_pixels(pixels) > LEAST_LIGHT_PIXELS_IN_EMPTY_WINDOW
}

pub fn missing_book_opens_empty_window_and_lege_quits(display: &dyn Display) {
    let data_home = test_folder::empty();
    let mut lege = KilledOnDrop(
        display
            .command(env!("CARGO_BIN_EXE_lege"))
            .arg(data_home.join("missing.epub"))
            .env(DATA_HOME_VARIABLE, &data_home)
            .stderr(Stdio::piped())
            .spawn()
            .unwrap(),
    );
    wait_for("the empty window", || {
        display.pixels().filter(|pixels| shows_empty_window(pixels))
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

pub fn book_opens_page_turns_and_quit_command_quits(display: &dyn Display) {
    let book = test_book::zipped("three-chapters");
    let mut lege = KilledOnDrop(
        display
            .command(env!("CARGO_BIN_EXE_lege"))
            .arg(&book)
            .env(DATA_HOME_VARIABLE, test_folder::empty())
            .spawn()
            .unwrap(),
    );
    let first_page = wait_for("the first page", || {
        display.pixels().filter(|pixels| shows_page(pixels))
    });

    display.press("j");
    wait_for("the second page", || {
        display
            .pixels()
            .filter(|pixels| shows_page(pixels) && *pixels != first_page)
    });

    display.press(":");
    display.press("q");
    display.press_enter();
    let status = wait_for("lege to quit", || lege.0.try_wait().unwrap());
    assert!(status.success(), "lege ended with {status}");
}

pub fn window_title_is_book_name(display: &dyn Display) {
    let _lege = KilledOnDrop(
        display
            .command(env!("CARGO_BIN_EXE_lege"))
            .arg(test_book::zipped("three-chapters"))
            .env(DATA_HOME_VARIABLE, test_folder::empty())
            .spawn()
            .unwrap(),
    );
    wait_for("a window titled as the book", || {
        display
            .has_window_titled(THREE_CHAPTERS_TITLE)
            .then_some(())
    });
}

pub fn fullscreen_containers_in(window_tree: &[u8]) -> usize {
    String::from_utf8_lossy(window_tree)
        .replace(' ', "")
        .matches(FULLSCREEN_CONTAINER_IN_TREE)
        .count()
}

pub fn capital_f_toggles_fullscreen(display: &dyn Display) {
    let _lege = KilledOnDrop(
        display
            .command(env!("CARGO_BIN_EXE_lege"))
            .arg(test_book::zipped("three-chapters"))
            .env(DATA_HOME_VARIABLE, test_folder::empty())
            .spawn()
            .unwrap(),
    );
    wait_for("the first page", || {
        display.pixels().filter(|pixels| shows_page(pixels))
    });
    let containers_before = display.fullscreen_containers().unwrap();

    display.press(FULLSCREEN_KEY);
    wait_for("the window to be fullscreen", || {
        (display.fullscreen_containers() == Some(containers_before + 1)).then_some(())
    });
    display.press(FULLSCREEN_KEY);
    wait_for("the window to leave fullscreen", || {
        (display.fullscreen_containers() == Some(containers_before)).then_some(())
    });
}

pub fn web_link_opens_in_system_program(display: &dyn Display) {
    use std::os::unix::fs::PermissionsExt;
    let folder = test_folder::empty();
    let program = folder.join(WEB_ADDRESS_OPENER);
    std::fs::write(&program, OPENER_THAT_WRITES_ITS_ADDRESS).unwrap();
    std::fs::set_permissions(&program, std::fs::Permissions::from_mode(0o755)).unwrap();
    let opened_address = folder.join("opened-address");
    let mut program_folders = vec![folder.clone()];
    program_folders.extend(std::env::split_paths(
        &std::env::var_os(PROGRAM_FOLDERS_VARIABLE).unwrap(),
    ));
    let _lege = KilledOnDrop(
        display
            .command(env!("CARGO_BIN_EXE_lege"))
            .arg(test_book::zipped("links"))
            .env(DATA_HOME_VARIABLE, test_folder::empty())
            .env(
                PROGRAM_FOLDERS_VARIABLE,
                std::env::join_paths(program_folders).unwrap(),
            )
            .env(OPENED_ADDRESS_VARIABLE, &opened_address)
            .spawn()
            .unwrap(),
    );
    let first_page = wait_for("the first page", || {
        display.pixels().filter(|pixels| shows_page(pixels))
    });

    display.press(LINK_LABELS_KEY);
    wait_for("the link labels", || {
        display.pixels().filter(|pixels| *pixels != first_page)
    });
    display.press(WEB_LINK_LABEL);
    let address = wait_for("the web address to be opened", || {
        std::fs::read_to_string(&opened_address)
            .ok()
            .filter(|address| !address.is_empty())
    });
    assert_eq!(address, WEB_LINK_ADDRESS);
}
