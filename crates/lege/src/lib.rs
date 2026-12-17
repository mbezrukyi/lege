mod boxes;
pub mod command_line;
mod fonts;
mod gpui_measurer;
mod icons;
mod pictures;
mod reader_window;
mod shaped_words;
mod theme;

use std::sync::Arc;
use std::time::{Instant, SystemTime};

use gpui::{App, AppContext, WindowOptions};
use laid_out_book::ThreadCount;
use session::{Folders, Session, Start, Time};

use fonts::{FontFamilies, Fonts};
use gpui_measurer::{GpuiMeasurer, WordWidths, shaper_of_a_worker, warm};

pub use fonts::{font_families_of_the_system, load_fonts};
pub use reader_window::ReaderWindow;

const LAID_OUT_BOOK_WORKERS: ThreadCount = ThreadCount(4);

pub fn laid_out_book_resources(threads: ThreadCount) -> laid_out_book::Resources {
    resources_sharing(Arc::default(), threads)
}

fn resources_sharing(widths: Arc<WordWidths>, threads: ThreadCount) -> laid_out_book::Resources {
    laid_out_book::Resources {
        measurer_maker: Arc::new(move |font_families: &laid_out_book::FontFamilies| {
            Box::new(GpuiMeasurer::new(
                shaper_of_a_worker(),
                FontFamilies::of(font_families),
                widths.clone(),
            ))
        }),
        threads,
    }
}

pub fn run(start: Start, folders: Folders) {
    gpui_platform::application().run(move |cx: &mut App| {
        load_fonts(cx);
        let now = Time {
            monotonic: Instant::now(),
            wall_clock: SystemTime::now(),
        };
        let resources = laid_out_book_resources(LAID_OUT_BOOK_WORKERS);
        let session = Session::start(
            start,
            &folders,
            font_families_of_the_system(cx),
            resources,
            now,
        );
        let shaper_of_the_window = cx.text_system().clone();
        let font_families = Fonts::of(&session.view().settings).page;
        cx.background_spawn(async move { warm(shaper_of_the_window, font_families) })
            .detach();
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

#[cfg(test)]
mod tests;
