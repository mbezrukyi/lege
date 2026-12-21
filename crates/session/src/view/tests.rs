use crate::test_session::{TestSession, WINDOW, test_book};
use crate::{Event, Key, view};

#[test]
fn view_holds_picture_bytes_for_its_page() {
    let mut session = TestSession::open();
    let book_path = test_book::zipped("code-tables-pictures");
    session.run(&format!("open {}", book_path.display()));
    let view = session.view();
    let page = view.page.unwrap();
    let href = page.pictures().next().unwrap().href().unwrap();
    let bytes = view.pictures.unwrap().bytes_of(href);
    assert!(bytes.is_some_and(|bytes| bytes.starts_with(b"\x89PNG")));
}

#[test]
fn view_with_no_page_holds_no_pictures() {
    let session = TestSession::start_with_no_window("code-tables-pictures");
    assert!(session.view().page.is_none());
    assert!(session.view().pictures.is_none());
}

fn session_on_first_page() -> TestSession {
    let mut session = TestSession::start_with_no_window("three-chapters");
    let response = session.send(Event::Resized(WINDOW));
    assert_eq!(response.view_change, view::Change::Changed);
    assert!(session.view().page.is_some());
    session
}

#[test]
fn key_that_does_nothing_changes_nothing_to_draw() {
    let mut session = session_on_first_page();
    let response = session.press_key(Key::Escape);
    assert_eq!(response.view_change, view::Change::Unchanged);
}

#[test]
fn page_turn_changes_view() {
    let mut session = session_on_first_page();
    let response = session.press_key(Key::Character('j'));
    assert_eq!(response.view_change, view::Change::Changed);
}

#[test]
fn theme_switch_changes_view() {
    let mut session = session_on_first_page();
    let response = session.press_control('r');
    assert_eq!(response.view_change, view::Change::Changed);
}
