mod fonts;
mod gpui_measurer;
mod pictures;
mod reader_window;
mod theme;

use std::path::Path;

use gpui::{App, AppContext, WindowOptions};
use session::{OpenError, Session};

pub use fonts::load_fonts;
pub use reader_window::ReaderWindow;

pub fn run(path: &Path) -> Result<(), OpenError> {
    let session = Session::open(path)?;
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
    Ok(())
}
