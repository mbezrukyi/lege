use layout::Pixels;

use crate::test_session::{TestSession, WINDOW, write_config_file};
use crate::{Event, InterfaceScale, WindowSize, boxes};

fn shown_scale(chosen: f32, width: f32, height: f32) -> f32 {
    let window_size = WindowSize {
        width: Pixels(width),
        height: Pixels(height),
    };
    InterfaceScale(chosen).that_fits_in(window_size).0
}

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
fn scale_shrinks_to_what_fits_in_small_window_and_never_below_whole() {
    assert_eq!(shown_scale(200.0, 900.0, 700.0), 200.0);
    assert_eq!(shown_scale(200.0, 630.0, 700.0), 150.0);
    assert_eq!(shown_scale(200.0, 900.0, 300.0), 125.0);
    assert_eq!(shown_scale(110.0, 630.0, 360.0), 110.0);
    assert_eq!(shown_scale(200.0, 300.0, 100.0), 100.0);
    assert_eq!(shown_scale(80.0, 300.0, 100.0), 80.0);
}

#[test]
fn shown_scale_follows_window_and_chosen_one_stays() {
    let mut session = TestSession::open();
    write_config_file(&session.data_folder, "interface_scale = 200\n");
    session.run("reload");
    assert_eq!(session.view().interface_scale, InterfaceScale(200.0));
    session.send(Event::Resized(WindowSize {
        width: Pixels(420.0),
        ..WINDOW
    }));
    let view = session.view();
    assert_eq!(view.interface_scale, InterfaceScale::WHOLE);
    assert_eq!(view.settings.interface_scale, InterfaceScale(200.0));
    session.send(Event::Resized(WINDOW));
    assert_eq!(session.view().interface_scale, InterfaceScale(200.0));
}
