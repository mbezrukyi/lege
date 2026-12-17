use super::{Action, bindings_of};
use crate::list_box::Motion;
use crate::pending_keys::{PendingKeys, Pressed};
use crate::{Key, boxes};

fn action_of(characters: &str, kind: boxes::Kind) -> Option<Action> {
    let mut pending_keys = PendingKeys::default();
    let pressed = characters
        .chars()
        .map(|character| pending_keys.press(Key::Character(character), bindings_of(kind)))
        .last()?;
    match pressed {
        Pressed::Action { action, .. } => Some(action),
        Pressed::MoreKeysToCome | Pressed::Nothing => None,
    }
}

#[test]
fn g_waits_for_a_second_g_in_a_box() {
    assert_eq!(action_of("g", boxes::Kind::TableOfContents), None);
    assert_eq!(
        action_of("gg", boxes::Kind::TableOfContents),
        Some(Action::Move(Motion::ToTheFirstRow))
    );
}

#[test]
fn a_key_of_normal_mode_does_nothing_in_a_box() {
    for key in ["?", "t", ":"] {
        assert_eq!(action_of(key, boxes::Kind::TableOfContents), None, "{key}");
    }
}

#[test]
fn each_box_has_its_own_keys_beside_the_keys_of_every_box() {
    assert_eq!(action_of("/", boxes::Kind::TableOfContents), None);
    assert_eq!(
        action_of("/", boxes::Kind::RecentBooks),
        Some(Action::Narrow)
    );
    assert_eq!(
        action_of("dd", boxes::Kind::RecentBooks),
        Some(Action::RemoveSelectedRow)
    );
    assert_eq!(action_of("dd", boxes::Kind::FilePicker), None);
    assert_eq!(
        action_of("h", boxes::Kind::FilePicker),
        Some(Action::GoUpFolder)
    );
    assert_eq!(action_of("h", boxes::Kind::RecentBooks), None);
}
