use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::time::Duration;

use crate::test_folder;
use crate::{Display, KilledOnDrop, fullscreen_containers_in, output_of, wait_for};

const SWAY_CONFIG: &str = "xwayland disable\noutput HEADLESS-1 resolution 1280x800\n";
const WAIT_BEFORE_FIRST_KEY: Duration = Duration::from_millis(500);
const OUTPUT_PIXELS_LENGTH: usize = 1280 * 800 * 3;
const CONTROL_SOCKET_NAME_PREFIX: &str = "sway-ipc.";
const ENTER_KEY_NAME: &str = "Return";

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

fn wait_for_wtype() -> String {
    WAIT_BEFORE_FIRST_KEY.as_millis().to_string()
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
            .args(["-s", &wait_for_wtype(), key])
            .status()
            .unwrap();
        assert!(pressed.success());
    }

    fn press_enter(&self) {
        let pressed = self
            .command("wtype")
            .args(["-s", &wait_for_wtype(), "-k", ENTER_KEY_NAME])
            .status()
            .unwrap();
        assert!(pressed.success());
    }

    fn pixels(&self) -> Option<Vec<u8>> {
        let picture = output_of(self.command("grim").args(["-t", "ppm", "-"]))?;
        let header_length = picture.len().checked_sub(OUTPUT_PIXELS_LENGTH)?;
        Some(picture[header_length..].to_vec())
    }

    fn has_window_titled(&self, title: &str) -> bool {
        let name_in_tree = format!("\"name\": \"{title}\"");
        self.window_tree()
            .is_some_and(|tree| String::from_utf8_lossy(&tree).contains(&name_in_tree))
    }

    fn fullscreen_containers(&self) -> Option<usize> {
        self.window_tree()
            .map(|tree| fullscreen_containers_in(&tree))
    }
}

impl HeadlessWayland {
    fn window_tree(&self) -> Option<Vec<u8>> {
        let control_socket = fs::read_dir(&self.runtime_folder)
            .unwrap()
            .filter_map(|entry| entry.ok())
            .find(|entry| {
                entry
                    .file_name()
                    .to_string_lossy()
                    .starts_with(CONTROL_SOCKET_NAME_PREFIX)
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
fn capital_f_toggles_fullscreen() {
    crate::capital_f_toggles_fullscreen(&HeadlessWayland::start());
}

#[test]
fn window_title_is_book_name() {
    crate::window_title_is_book_name(&HeadlessWayland::start());
}

#[test]
fn book_opens_page_turns_and_quit_command_quits() {
    crate::book_opens_page_turns_and_quit_command_quits(&HeadlessWayland::start());
}

#[test]
fn missing_book_opens_empty_window_and_lege_quits() {
    crate::missing_book_opens_empty_window_and_lege_quits(&HeadlessWayland::start());
}

#[test]
fn web_link_opens_in_system_program() {
    crate::web_link_opens_in_system_program(&HeadlessWayland::start());
}
