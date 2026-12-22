mod borders;
mod boxes;
mod bytes;
mod command_box;
pub mod command_line;
mod empty_window;
pub mod fonts;
mod gpui_measurer;
mod icons;
mod keys;
mod link_label;
mod page;
mod pending_key;
mod pictures;
mod shadow;
mod shaped_words;
mod theme;
mod wheel;
mod window;

use std::sync::Arc;
use std::time::{Instant, SystemTime};

use gpui::{App, AppContext, WindowOptions};
use laid_out_book::ThreadCount;
use session::{Folders, Session, Start, Time};

use fonts::{FontFamilies, Fonts};
use gpui_measurer::{GpuiMeasurer, WordWidths};

pub use window::Window;

const LAID_OUT_BOOK_WORKERS: ThreadCount = ThreadCount(4);

pub fn laid_out_book_resources(threads: ThreadCount) -> laid_out_book::Resources {
    resources_sharing(Arc::default(), threads)
}

fn resources_sharing(widths: Arc<WordWidths>, threads: ThreadCount) -> laid_out_book::Resources {
    laid_out_book::Resources {
        measurer_maker: Arc::new(move |font_families: &laid_out_book::FontFamilies| {
            Box::new(GpuiMeasurer::new(
                gpui_measurer::worker_text_system(),
                FontFamilies::of(font_families),
                widths.clone(),
            ))
        }),
        threads,
    }
}

pub fn run(start: Start, folders: Folders) {
    gpui_platform::application().run(move |cx: &mut App| {
        fonts::load(cx);
        let now = Time {
            monotonic: Instant::now(),
            wall_clock: SystemTime::now(),
        };
        let resources = laid_out_book_resources(LAID_OUT_BOOK_WORKERS);
        let session = Session::start(
            start,
            &folders,
            fonts::system_font_families(cx),
            resources,
            now,
        );
        let text_system = cx.text_system().clone();
        let font_families = Fonts::of(&session.view().settings).page;
        cx.background_spawn(async move { gpui_measurer::warm(text_system, font_families) })
            .detach();
        cx.on_window_closed(|cx, _| {
            if cx.windows().is_empty() {
                cx.quit();
            }
        })
        .detach();
        let opened = cx.open_window(WindowOptions::default(), |window, cx| {
            cx.new(|cx| Window::new(session, window, cx))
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

#[cfg(test)]
mod tests;
