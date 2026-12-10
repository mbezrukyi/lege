use crate::Key;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Command {
    End,
    Larger,
    NextPage,
    PreviousPage,
    Quit,
    Smaller,
    Start,
    SwitchTheme,
    OpenCommandBox,
}

pub(crate) struct NamedCommand {
    pub(crate) name: &'static str,
    pub(crate) command: Command,
}

pub(crate) const COMMANDS_IN_ALPHABETICAL_ORDER: [NamedCommand; 8] = [
    NamedCommand {
        name: "end",
        command: Command::End,
    },
    NamedCommand {
        name: "larger",
        command: Command::Larger,
    },
    NamedCommand {
        name: "next-page",
        command: Command::NextPage,
    },
    NamedCommand {
        name: "previous-page",
        command: Command::PreviousPage,
    },
    NamedCommand {
        name: "quit",
        command: Command::Quit,
    },
    NamedCommand {
        name: "smaller",
        command: Command::Smaller,
    },
    NamedCommand {
        name: "start",
        command: Command::Start,
    },
    NamedCommand {
        name: "theme",
        command: Command::SwitchTheme,
    },
];

struct Binding {
    keys: &'static [Key],
    command: Command,
}

const BINDINGS_OF_NORMAL_MODE: [Binding; 9] = [
    Binding {
        keys: &[Key::Character('j')],
        command: Command::NextPage,
    },
    Binding {
        keys: &[Key::Character('k')],
        command: Command::PreviousPage,
    },
    Binding {
        keys: &[Key::Character('g'), Key::Character('g')],
        command: Command::Start,
    },
    Binding {
        keys: &[Key::Character('G')],
        command: Command::End,
    },
    Binding {
        keys: &[Key::Character(':')],
        command: Command::OpenCommandBox,
    },
    Binding {
        keys: &[Key::Character('+')],
        command: Command::Larger,
    },
    Binding {
        keys: &[Key::Character('-')],
        command: Command::Smaller,
    },
    Binding {
        keys: &[Key::Control('r')],
        command: Command::SwitchTheme,
    },
    Binding {
        keys: &[Key::Character('q')],
        command: Command::Quit,
    },
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Bound {
    Command(Command),
    MoreKeysToCome,
    Nothing,
}

pub(crate) fn bound_in_normal_mode(keys: &[Key]) -> Bound {
    let mut bound = Bound::Nothing;
    for binding in &BINDINGS_OF_NORMAL_MODE {
        if binding.keys == keys {
            return Bound::Command(binding.command);
        }
        if binding.keys.starts_with(keys) {
            bound = Bound::MoreKeysToCome;
        }
    }
    bound
}

pub(crate) fn names_starting_with(typed_name: &str) -> impl Iterator<Item = &'static str> {
    COMMANDS_IN_ALPHABETICAL_ORDER
        .iter()
        .map(|named| named.name)
        .filter(move |name| name.starts_with(typed_name))
}

pub(crate) fn command_named(name: &str) -> Option<Command> {
    COMMANDS_IN_ALPHABETICAL_ORDER
        .iter()
        .find(|named| named.name == name)
        .map(|named| named.command)
}
