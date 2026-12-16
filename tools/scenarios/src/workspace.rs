use std::process::{Command, Stdio};

const NAME_OF_THE_WORKSPACE_FOR_MEASURING: &str = "9";
const BETWEEN_TWO_WORKSPACES_IN_THE_LIST: &str = "},{";
const SIGN_OF_THE_FOCUSED_WORKSPACE: &str = "\"focused\":true";
const START_OF_THE_NAME_OF_A_WORKSPACE: &str = "\"name\":\"";
const END_OF_THE_NAME_OF_A_WORKSPACE: char = '"';

pub struct WorkspaceForMeasuring {
    name_of_the_workspace_before: Option<String>,
}

fn ask_the_window_manager(arguments: &[&str]) -> Option<String> {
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

fn name_of_the_focused_workspace() -> Option<String> {
    let workspaces = ask_the_window_manager(&["-t", "get_workspaces"])?;
    let focused = workspaces
        .split(BETWEEN_TWO_WORKSPACES_IN_THE_LIST)
        .find(|workspace| workspace.contains(SIGN_OF_THE_FOCUSED_WORKSPACE))?;
    let name = focused
        .split_once(START_OF_THE_NAME_OF_A_WORKSPACE)?
        .1
        .split(END_OF_THE_NAME_OF_A_WORKSPACE)
        .next()?;
    Some(name.to_string())
}

fn show_the_workspace(name: &str) {
    ask_the_window_manager(&["workspace", name]);
}

impl WorkspaceForMeasuring {
    pub fn show() -> WorkspaceForMeasuring {
        let name_of_the_workspace_before = name_of_the_focused_workspace()
            .filter(|name| name != NAME_OF_THE_WORKSPACE_FOR_MEASURING);
        if name_of_the_workspace_before.is_some() {
            show_the_workspace(NAME_OF_THE_WORKSPACE_FOR_MEASURING);
        }
        WorkspaceForMeasuring {
            name_of_the_workspace_before,
        }
    }
}

impl Drop for WorkspaceForMeasuring {
    fn drop(&mut self) {
        if let Some(name) = &self.name_of_the_workspace_before {
            show_the_workspace(name);
        }
    }
}
