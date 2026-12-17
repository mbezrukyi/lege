use gpui::Keystroke;
use session::Key;

const ENTER_NAME: &str = "enter";
const TAB_NAME: &str = "tab";
const BACKSPACE_NAME: &str = "backspace";
const ESCAPE_NAME: &str = "escape";

pub(crate) fn key_of(keystroke: &Keystroke) -> Option<Key> {
    let modifiers = keystroke.modifiers;
    if modifiers.alt || modifiers.platform {
        return None;
    }
    if modifiers.control {
        return only_character_of(&keystroke.key).map(Key::Control);
    }
    match keystroke.key.as_str() {
        ENTER_NAME => Some(Key::Enter),
        TAB_NAME => Some(Key::Tab),
        BACKSPACE_NAME => Some(Key::Backspace),
        ESCAPE_NAME => Some(Key::Escape),
        _ => keystroke
            .key_char
            .as_deref()
            .and_then(only_character_of)
            .map(Key::Character),
    }
}

fn only_character_of(typed: &str) -> Option<char> {
    let mut characters = typed.chars();
    match (characters.next(), characters.next()) {
        (Some(character), None) => Some(character),
        _ => None,
    }
}
