use std::io::{BufRead, BufReader};
use std::process::{Command, Stdio};

use crate::{
    Display, KilledOnDrop, a_book_opens_a_page_turns_and_the_quit_command_quits,
    a_missing_book_opens_the_empty_window_and_lege_quits,
    a_web_link_opens_in_the_program_of_the_system, output_of,
    the_window_title_is_the_name_of_the_book,
};

const NAME_OF_THE_ENTER_KEY: &str = "Return";

struct HeadlessX11 {
    display_name: String,
    _server: KilledOnDrop,
}

impl HeadlessX11 {
    fn start() -> HeadlessX11 {
        let mut server = Command::new("Xvfb")
            .args([
                "-displayfd",
                "1",
                "-screen",
                "0",
                "1280x800x24",
                "-nolisten",
                "tcp",
            ])
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .unwrap();
        let mut display_number = String::new();
        BufReader::new(server.stdout.take().unwrap())
            .read_line(&mut display_number)
            .unwrap();
        HeadlessX11 {
            display_name: format!(":{}", display_number.trim()),
            _server: KilledOnDrop(server),
        }
    }
}

impl Display for HeadlessX11 {
    fn command(&self, program: &str) -> Command {
        let mut command = Command::new(program);
        command
            .env("DISPLAY", &self.display_name)
            .env_remove("WAYLAND_DISPLAY");
        command
    }

    fn press(&self, key: &str) {
        let pressed = self
            .command("xdotool")
            .args(["type", key])
            .status()
            .unwrap();
        assert!(pressed.success());
    }

    fn press_enter(&self) {
        let pressed = self
            .command("xdotool")
            .args(["key", NAME_OF_THE_ENTER_KEY])
            .status()
            .unwrap();
        assert!(pressed.success());
    }

    fn pixels(&self) -> Option<Vec<u8>> {
        output_of(
            self.command("import")
                .args(["-window", "root", "-depth", "8", "rgb:-"]),
        )
    }

    fn has_a_window_titled(&self, title: &str) -> bool {
        let whole_title = format!("^{title}$");
        output_of(
            self.command("xdotool")
                .args(["search", "--name", &whole_title]),
        )
        .is_some_and(|windows| !windows.is_empty())
    }
}

#[test]
fn on_x11_the_window_title_is_the_name_of_the_book() {
    the_window_title_is_the_name_of_the_book(&HeadlessX11::start());
}

#[test]
fn on_x11_a_book_opens_a_page_turns_and_the_quit_command_quits() {
    a_book_opens_a_page_turns_and_the_quit_command_quits(&HeadlessX11::start());
}

#[test]
fn on_x11_a_missing_book_opens_the_empty_window_and_lege_quits() {
    a_missing_book_opens_the_empty_window_and_lege_quits(&HeadlessX11::start());
}

#[test]
fn on_x11_a_web_link_opens_in_the_program_of_the_system() {
    a_web_link_opens_in_the_program_of_the_system(&HeadlessX11::start());
}
