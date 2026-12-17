use super::{Binding, PendingKeys, Pressed};
use crate::Key;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum TestAction {
    Down,
    ToStart,
    ToLineStart,
    HalfPageDown,
    ToPercent(usize),
    JumpToMark,
    Leave,
}

struct TestBinding {
    keys: &'static [Key],
    action: fn(Option<usize>) -> Option<TestAction>,
}

impl Binding for TestBinding {
    type Action = TestAction;

    fn key_count(&self) -> usize {
        self.keys.len()
    }

    fn starts_with(&self, keys: &[Key]) -> bool {
        self.keys.starts_with(keys)
    }

    fn action(&self, _: &[Key], count: Option<usize>) -> Option<TestAction> {
        (self.action)(count)
    }
}

const BINDINGS: [TestBinding; 7] = [
    TestBinding {
        keys: &[Key::Character('j')],
        action: |_| Some(TestAction::Down),
    },
    TestBinding {
        keys: &[Key::Character('g'), Key::Character('g')],
        action: |_| Some(TestAction::ToStart),
    },
    TestBinding {
        keys: &[Key::Character('0')],
        action: |_| Some(TestAction::ToLineStart),
    },
    TestBinding {
        keys: &[Key::Control('d')],
        action: |_| Some(TestAction::HalfPageDown),
    },
    TestBinding {
        keys: &[Key::Character('%')],
        action: |count| count.map(TestAction::ToPercent),
    },
    TestBinding {
        keys: &[Key::Character('\''), Key::Character('a')],
        action: |_| Some(TestAction::JumpToMark),
    },
    TestBinding {
        keys: &[Key::Escape],
        action: |_| Some(TestAction::Leave),
    },
];

fn press_characters(pending_keys: &mut PendingKeys, characters: &str) -> Pressed<TestAction> {
    characters
        .chars()
        .map(|character| pending_keys.press(Key::Character(character), &BINDINGS))
        .last()
        .unwrap()
}

fn acted(action: TestAction, count: Option<usize>, typed: &str) -> Pressed<TestAction> {
    Pressed::Action {
        action,
        count,
        typed: typed.to_string(),
    }
}

#[test]
fn action_comes_with_its_count_and_typed_keys() {
    let mut pending_keys = PendingKeys::default();
    assert_eq!(
        press_characters(&mut pending_keys, "j"),
        acted(TestAction::Down, None, "j")
    );
    assert_eq!(
        press_characters(&mut pending_keys, "12gg"),
        acted(TestAction::ToStart, Some(12), "12gg")
    );
    assert_eq!(pending_keys.text(), "");
}

#[test]
fn keys_wait_until_binding_is_whole() {
    let mut pending_keys = PendingKeys::default();
    assert_eq!(
        press_characters(&mut pending_keys, "3"),
        Pressed::MoreKeysToCome
    );
    assert_eq!(pending_keys.text(), "3");
    assert_eq!(
        press_characters(&mut pending_keys, "g"),
        Pressed::MoreKeysToCome
    );
    assert_eq!(pending_keys.text(), "3g");
}

#[test]
fn keys_bound_to_nothing_are_dropped_with_their_count() {
    for characters in ["x", "5x", "gj", "5gj", "g1"] {
        let mut pending_keys = PendingKeys::default();
        assert_eq!(
            press_characters(&mut pending_keys, characters),
            Pressed::Nothing,
            "{characters}"
        );
        assert_eq!(pending_keys.text(), "", "{characters}");
    }
}

#[test]
fn binding_that_refuses_its_count_is_nothing() {
    let mut pending_keys = PendingKeys::default();
    assert_eq!(press_characters(&mut pending_keys, "%"), Pressed::Nothing);
    assert_eq!(
        press_characters(&mut pending_keys, "50%"),
        acted(TestAction::ToPercent(50), Some(50), "50%")
    );
}

#[test]
fn first_zero_is_key_and_later_zero_is_digit() {
    let mut pending_keys = PendingKeys::default();
    assert_eq!(
        press_characters(&mut pending_keys, "0"),
        acted(TestAction::ToLineStart, None, "0")
    );
    assert_eq!(
        press_characters(&mut pending_keys, "10j"),
        acted(TestAction::Down, Some(10), "10j")
    );
}

#[test]
fn count_takes_at_most_five_digits() {
    let mut pending_keys = PendingKeys::default();
    assert_eq!(
        press_characters(&mut pending_keys, "123456"),
        Pressed::MoreKeysToCome
    );
    assert_eq!(pending_keys.text(), "12345");
    assert_eq!(
        press_characters(&mut pending_keys, "j"),
        acted(TestAction::Down, Some(12345), "12345j")
    );
}

#[test]
fn escape_drops_what_is_pending_and_then_acts() {
    let mut pending_keys = PendingKeys::default();
    press_characters(&mut pending_keys, "5g");
    assert_eq!(
        pending_keys.press(Key::Escape, &BINDINGS),
        acted(TestAction::Leave, None, "")
    );
    assert_eq!(pending_keys.text(), "");
}

#[test]
fn control_key_is_typed_by_its_name() {
    let mut pending_keys = PendingKeys::default();
    press_characters(&mut pending_keys, "3");
    assert_eq!(
        pending_keys.press(Key::Control('d'), &BINDINGS),
        acted(TestAction::HalfPageDown, Some(3), "3Ctrl-d")
    );
}

#[test]
fn drop_leaves_nothing_pending() {
    let mut pending_keys = PendingKeys::default();
    press_characters(&mut pending_keys, "5g");
    pending_keys.drop();
    assert_eq!(pending_keys.text(), "");
    assert_eq!(
        press_characters(&mut pending_keys, "gg"),
        acted(TestAction::ToStart, None, "gg")
    );
}

#[test]
fn quote_awaits_mark_to_jump_to_until_next_key() {
    let mut pending_keys = PendingKeys::default();
    assert!(!pending_keys.is_awaiting_mark_to_jump_to());
    press_characters(&mut pending_keys, "g");
    assert!(!pending_keys.is_awaiting_mark_to_jump_to());
    pending_keys.drop();
    press_characters(&mut pending_keys, "3'");
    assert!(pending_keys.is_awaiting_mark_to_jump_to());
    press_characters(&mut pending_keys, "a");
    assert!(!pending_keys.is_awaiting_mark_to_jump_to());
}
