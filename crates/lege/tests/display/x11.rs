use std::io::{BufRead, BufReader};
use std::process::{Command, Stdio};

use crate::{
    Display, KilledOnDrop, a_book_opens_a_page_turns_and_the_quit_command_quits,
    a_missing_book_opens_the_empty_window_and_lege_quits,
    a_web_link_opens_in_the_program_of_the_system, capital_f_toggles_fullscreen,
    fullscreen_containers_in, output_of, test_folder, the_window_title_is_the_name_of_the_book,
    wait_for,
};

const NAME_OF_THE_ENTER_KEY: &str = "Return";

const CONFIG_OF_THE_WINDOW_MANAGER: &str = "# i3 config file (v4)\n";
const VARIABLE_OF_THE_SOCKET_OF_THE_WINDOW_MANAGER: &str = "I3SOCK";

struct HeadlessX11 {
    display_name: String,
    _window_manager: Option<KilledOnDrop>,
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
            _window_manager: None,
            _server: KilledOnDrop(server),
        }
    }

    fn start_with_a_window_manager() -> HeadlessX11 {
        let mut display = HeadlessX11::start();
        let config = test_folder::empty().join("i3-config");
        std::fs::write(&config, CONFIG_OF_THE_WINDOW_MANAGER).unwrap();
        let window_manager = display
            .command("i3")
            .arg("-c")
            .arg(&config)
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .unwrap();
        display._window_manager = Some(KilledOnDrop(window_manager));
        wait_for("the window manager", || display.tree_of_the_windows());
        display
    }

    fn tree_of_the_windows(&self) -> Option<Vec<u8>> {
        output_of(self.command("i3-msg").args(["-t", "get_tree"]))
    }
}

impl Display for HeadlessX11 {
    fn command(&self, program: &str) -> Command {
        let mut command = Command::new(program);
        command
            .env("DISPLAY", &self.display_name)
            .env_remove(VARIABLE_OF_THE_SOCKET_OF_THE_WINDOW_MANAGER)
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

    fn fullscreen_containers(&self) -> Option<usize> {
        self.tree_of_the_windows()
            .map(|tree| fullscreen_containers_in(&tree))
    }
}

#[test]
fn on_x11_capital_f_toggles_fullscreen() {
    capital_f_toggles_fullscreen(&HeadlessX11::start_with_a_window_manager());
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
