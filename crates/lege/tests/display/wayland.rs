use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;
use std::process::{Command, Stdio};

use crate::test_folder;
use crate::{
    Display, KilledOnDrop, a_book_opens_a_page_turns_and_the_quit_command_quits,
    a_missing_book_opens_the_empty_window_and_lege_quits,
    a_web_link_opens_in_the_program_of_the_system, capital_f_toggles_fullscreen,
    fullscreen_containers_in, output_of, the_window_title_is_the_name_of_the_book, wait_for,
};

const SWAY_CONFIG: &str = "xwayland disable\noutput HEADLESS-1 resolution 1280x800\n";
const WAIT_BEFORE_THE_FIRST_KEY_IN_MILLISECONDS: &str = "500";
const PIXEL_BYTES_OF_THE_OUTPUT: usize = 1280 * 800 * 3;
const START_OF_THE_NAME_OF_THE_CONTROL_SOCKET: &str = "sway-ipc.";
const NAME_OF_THE_ENTER_KEY: &str = "Return";

struct HeadlessWayland {
    runtime_folder: PathBuf,
    socket_name: String,
    _compositor: KilledOnDrop,
}

impl HeadlessWayland {
    fn start() -> HeadlessWayland {
        let runtime_folder = test_folder::empty();
        fs::set_permissions(&runtime_folder, fs::Permissions::from_mode(0o700)).unwrap();
        let config = runtime_folder.join("sway-config");
        fs::write(&config, SWAY_CONFIG).unwrap();
        let compositor = Command::new("sway")
            .arg("-c")
            .arg(&config)
            .env("XDG_RUNTIME_DIR", &runtime_folder)
            .env("WLR_BACKENDS", "headless")
            .env("WLR_LIBINPUT_NO_DEVICES", "1")
            .env_remove("DISPLAY")
            .env_remove("WAYLAND_DISPLAY")
            .env_remove("SWAYSOCK")
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .unwrap();
        let compositor = KilledOnDrop(compositor);
        let socket_name = wait_for("the socket of sway", || {
            fs::read_dir(&runtime_folder)
                .unwrap()
                .filter_map(|entry| entry.unwrap().file_name().into_string().ok())
                .find(|name| name.starts_with("wayland-") && !name.ends_with(".lock"))
        });
        HeadlessWayland {
            runtime_folder,
            socket_name,
            _compositor: compositor,
        }
    }
}

impl Drop for HeadlessWayland {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.runtime_folder).ok();
    }
}

impl Display for HeadlessWayland {
    fn command(&self, program: &str) -> Command {
        let mut command = Command::new(program);
        command
            .env("XDG_RUNTIME_DIR", &self.runtime_folder)
            .env("WAYLAND_DISPLAY", &self.socket_name)
            .env_remove("DISPLAY")
            .env_remove("SWAYSOCK");
        command
    }

    fn press(&self, key: &str) {
        let pressed = self
            .command("wtype")
            .args(["-s", WAIT_BEFORE_THE_FIRST_KEY_IN_MILLISECONDS, key])
            .status()
            .unwrap();
        assert!(pressed.success());
    }

    fn press_enter(&self) {
        let pressed = self
            .command("wtype")
            .args([
                "-s",
                WAIT_BEFORE_THE_FIRST_KEY_IN_MILLISECONDS,
                "-k",
                NAME_OF_THE_ENTER_KEY,
            ])
            .status()
            .unwrap();
        assert!(pressed.success());
    }

    fn pixels(&self) -> Option<Vec<u8>> {
        let picture = output_of(self.command("grim").args(["-t", "ppm", "-"]))?;
        let header_length = picture.len().checked_sub(PIXEL_BYTES_OF_THE_OUTPUT)?;
        Some(picture[header_length..].to_vec())
    }

    fn has_a_window_titled(&self, title: &str) -> bool {
        let name_in_the_tree = format!("\"name\": \"{title}\"");
        self.tree_of_the_windows()
            .is_some_and(|tree| String::from_utf8_lossy(&tree).contains(&name_in_the_tree))
    }

    fn fullscreen_containers(&self) -> Option<usize> {
        self.tree_of_the_windows()
            .map(|tree| fullscreen_containers_in(&tree))
    }
}

impl HeadlessWayland {
    fn tree_of_the_windows(&self) -> Option<Vec<u8>> {
        let control_socket = fs::read_dir(&self.runtime_folder)
            .unwrap()
            .filter_map(|entry| entry.ok())
            .find(|entry| {
                entry
                    .file_name()
                    .to_string_lossy()
                    .starts_with(START_OF_THE_NAME_OF_THE_CONTROL_SOCKET)
            })?;
        output_of(
            self.command("swaymsg")
                .arg("-s")
                .arg(control_socket.path())
                .args(["-t", "get_tree"]),
        )
    }
}

#[test]
fn on_wayland_capital_f_toggles_fullscreen() {
    capital_f_toggles_fullscreen(&HeadlessWayland::start());
}

#[test]
fn on_wayland_the_window_title_is_the_name_of_the_book() {
    the_window_title_is_the_name_of_the_book(&HeadlessWayland::start());
}

#[test]
fn on_wayland_a_book_opens_a_page_turns_and_the_quit_command_quits() {
    a_book_opens_a_page_turns_and_the_quit_command_quits(&HeadlessWayland::start());
}

#[test]
fn on_wayland_a_missing_book_opens_the_empty_window_and_lege_quits() {
    a_missing_book_opens_the_empty_window_and_lege_quits(&HeadlessWayland::start());
}

#[test]
fn on_wayland_a_web_link_opens_in_the_program_of_the_system() {
    a_web_link_opens_in_the_program_of_the_system(&HeadlessWayland::start());
}
