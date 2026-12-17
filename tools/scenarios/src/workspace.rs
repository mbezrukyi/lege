use std::process::{Command, Stdio};

const MEASURING_WORKSPACE_NAME: &str = "9";
const WORKSPACE_SEPARATOR: &str = "},{";
const FOCUSED_SIGN: &str = "\"focused\":true";
const NAME_START: &str = "\"name\":\"";
const NAME_END: char = '"';

pub struct MeasuringWorkspace {
    previous_workspace_name: Option<String>,
}

fn ask_window_manager(arguments: &[&str]) -> Option<String> {
    let output = Command::new("i3-msg")
        .args(arguments)
        .stderr(Stdio::null())
        .output()
        .ok()?;
    output
        .status
        .success()
        .then(|| String::from_utf8_lossy(&output.stdout).into_owned())
}

fn focused_workspace_name() -> Option<String> {
    let workspaces = ask_window_manager(&["-t", "get_workspaces"])?;
    let focused = workspaces
        .split(WORKSPACE_SEPARATOR)
        .find(|workspace| workspace.contains(FOCUSED_SIGN))?;
    let name = focused.split_once(NAME_START)?.1.split(NAME_END).next()?;
    Some(name.to_string())
}

fn show_workspace(name: &str) {
    ask_window_manager(&["workspace", name]);
}

impl MeasuringWorkspace {
    pub fn show() -> MeasuringWorkspace {
        let previous_workspace_name =
            focused_workspace_name().filter(|name| name != MEASURING_WORKSPACE_NAME);
        if previous_workspace_name.is_some() {
            show_workspace(MEASURING_WORKSPACE_NAME);
        }
        MeasuringWorkspace {
            previous_workspace_name,
        }
    }
}

impl Drop for MeasuringWorkspace {
    fn drop(&mut self) {
        if let Some(name) = &self.previous_workspace_name {
            show_workspace(name);
        }
    }
}
