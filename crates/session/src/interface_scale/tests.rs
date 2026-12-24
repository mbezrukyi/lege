use layout::Pixels;

use crate::test_session::{TestSession, WINDOW, write_config_file};
use crate::{Event, InterfaceScale, WindowSize, boxes};

fn keys_box_row_count(session: &mut TestSession, scale: &str) -> usize {
    write_config_file(
        &session.data_folder,
        &format!("interface_scale = {scale}\n"),
    );
    session.run("reload");
    session.press("?");
    let Some(boxes::View::Keys(keys_box)) = session.view().shown_box else {
        panic!("the keys box does not show");
    };
    session.press_key(crate::Key::Escape);
    keys_box.shown_rows.len()
}

#[test]
fn fewer_rows_fit_in_box_at_larger_scale() {
    let mut session = TestSession::open();
    let rows_at_whole_scale = keys_box_row_count(&mut session, "100");
    let height_for_rows = WINDOW.height.0 * 0.6;
    assert_eq!(rows_at_whole_scale, (height_for_rows / 28.0) as usize);
    assert_eq!(
        keys_box_row_count(&mut session, "200"),
        (height_for_rows / 56.0) as usize
    );
    assert!(keys_box_row_count(&mut session, "80") > rows_at_whole_scale);
}

#[test]
fn scale_is_chosen_one_in_every_window() {
    let mut session = TestSession::open();
    write_config_file(&session.data_folder, "interface_scale = 200\n");
    session.run("reload");
    session.press("s");
    for (window_width, window_height, box_width) in [
        (1300.0, 900.0, 1120.0),
        (900.0, 700.0, 852.0),
        (640.0, 400.0, 744.0),
        (250.0, 700.0, 744.0),
        (1300.0, 180.0, 1120.0),
    ] {
        session.send(Event::Resized(WindowSize {
            width: Pixels(window_width),
            height: Pixels(window_height),
        }));
        let view = session.view();
        assert_eq!(view.settings.interface_scale, InterfaceScale(200.0));
        let Some(boxes::View::Settings(settings_box)) = view.shown_box else {
            panic!("the settings box does not show");
        };
        assert_eq!(settings_box.width, Pixels(box_width));
    }
}

#[test]
fn rows_in_low_window_have_chosen_scale() {
    let mut session = TestSession::open();
    let height = Pixels(280.0);
    session.send(Event::Resized(WindowSize { height, ..WINDOW }));
    assert_eq!(keys_box_row_count(&mut session, "100"), 6);
    assert_eq!(keys_box_row_count(&mut session, "200"), 3);
}
