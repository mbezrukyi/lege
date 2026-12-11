mod boxes;
pub mod command_line;
mod fonts;
mod gpui_measurer;
mod icons;
mod pictures;
mod reader_window;
mod theme;

use std::path::Path;
use std::time::{Instant, SystemTime};

use gpui::{App, AppContext, WindowOptions};
use session::{Session, Start, Time};

pub use fonts::load_fonts;
pub use reader_window::ReaderWindow;

pub fn run(start: Start, data_folder: &Path) {
    let now = Time {
        monotonic: Instant::now(),
        wall_clock: SystemTime::now(),
    };
    let session = Session::start(start, data_folder, now);
    gpui_platform::application().run(move |cx: &mut App| {
        load_fonts(cx);
        cx.on_window_closed(|cx, _| {
            if cx.windows().is_empty() {
                cx.quit();
            }
        })
        .detach();
        let opened = cx.open_window(WindowOptions::default(), |window, cx| {
            cx.new(|cx| ReaderWindow::new(session, window, cx))
        });
        cx.spawn(async move |cx| {
            if let Err(error) = opened.await {
                eprintln!("lege: {error}");
                cx.update(|cx| cx.quit());
            }
        })
        .detach();
        cx.activate(true);
    });
}
