use std::io::{BufRead, BufReader};
use std::process::{Command, Stdio};

use crate::{Display, KilledOnDrop, fullscreen_containers_in, output_of, test_folder, wait_for};

const ENTER_KEY_NAME: &str = "Return";

const WINDOW_MANAGER_CONFIG: &str = "# i3 config file (v4)\n";
const WINDOW_MANAGER_SOCKET_VARIABLE: &str = "I3SOCK";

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

    fn start_with_window_manager() -> HeadlessX11 {
        let mut display = HeadlessX11::start();
        let config = test_folder::empty().join("i3-config");
        std::fs::write(&config, WINDOW_MANAGER_CONFIG).unwrap();
        let window_manager = display
            .command("i3")
            .arg("-c")
            .arg(&config)
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .unwrap();
        display._window_manager = Some(KilledOnDrop(window_manager));
        wait_for("the window manager", || display.window_tree());
        display
    }

    fn window_tree(&self) -> Option<Vec<u8>> {
        output_of(self.command("i3-msg").args(["-t", "get_tree"]))
    }
}

impl Display for HeadlessX11 {
    fn command(&self, program: &str) -> Command {
        let mut command = Command::new(program);
        command
            .env("DISPLAY", &self.display_name)
            .env_remove(WINDOW_MANAGER_SOCKET_VARIABLE)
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
            .args(["key", ENTER_KEY_NAME])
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

    fn has_window_titled(&self, title: &str) -> bool {
        let whole_title = format!("^{title}$");
        output_of(
            self.command("xdotool")
                .args(["search", "--name", &whole_title]),
        )
        .is_some_and(|windows| !windows.is_empty())
    }

    fn fullscreen_containers(&self) -> Option<usize> {
        self.window_tree()
            .map(|tree| fullscreen_containers_in(&tree))
    }
}

#[test]
fn capital_f_toggles_fullscreen() {
    crate::capital_f_toggles_fullscreen(&HeadlessX11::start_with_window_manager());
}

#[test]
fn window_title_is_book_name() {
    crate::window_title_is_book_name(&HeadlessX11::start());
}

#[test]
fn book_opens_page_turns_and_quit_command_quits() {
    crate::book_opens_page_turns_and_quit_command_quits(&HeadlessX11::start());
}

#[test]
fn missing_book_opens_empty_window_and_lege_quits() {
    crate::missing_book_opens_empty_window_and_lege_quits(&HeadlessX11::start());
}

#[test]
fn web_link_opens_in_system_program() {
    crate::web_link_opens_in_system_program(&HeadlessX11::start());
}
