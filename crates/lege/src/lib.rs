mod borders;
mod boxes;
mod bytes;
mod command_box;
pub mod command_line;
mod empty_window;
mod font_file;
pub mod fonts;
mod gpui_measurer;
mod icons;
pub mod installed_fonts;
mod keys;
mod link_label;
mod page;
mod page_fonts;
mod pending_key;
mod pictures;
mod shadow;
mod shaped_words;
mod theme;
mod wheel;
mod window;

use std::sync::Arc;
use std::thread;
use std::time::{Instant, SystemTime};

use book::Book;
use gpui::{App, AppContext, TextSystem, WindowOptions};
use laid_out_book::ThreadCount;
use session::{Folders, Session, Start, Time};

use gpui_measurer::{GpuiMeasurer, WordWidths};
use installed_fonts::InstalledFonts;
use page_fonts::PageFonts;

pub use window::Window;

const LAID_OUT_BOOK_WORKERS: ThreadCount = ThreadCount(4);

pub fn laid_out_book_resources(cx: &App, threads: ThreadCount) -> laid_out_book::Resources {
    resources_sharing(Arc::default(), cx.text_system().clone(), threads)
}

fn resources_sharing(
    widths: Arc<WordWidths>,
    window_text_system: Arc<TextSystem>,
    threads: ThreadCount,
) -> laid_out_book::Resources {
    let window_thread = thread::current().id();
    laid_out_book::Resources {
        measurer_maker: Arc::new(
            move |book: Option<&Arc<Book>>, font_families: &laid_out_book::FontFamilies| {
                let text_system = match thread::current().id() == window_thread {
                    true => window_text_system.clone(),
                    false => gpui_measurer::text_system_warmed_in_turn(font_families.clone()),
                };
                let page_fonts = PageFonts::new(text_system, font_families.clone(), book.cloned());
                Box::new(GpuiMeasurer::new(Arc::new(page_fonts), widths.clone()))
            },
        ),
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
        let resources = laid_out_book_resources(cx, LAID_OUT_BOOK_WORKERS);
        let installed_fonts = InstalledFonts::of(cx);
        let session = Session::start(
            start,
            &folders,
            Box::new(installed_fonts.clone()),
            resources,
            now,
        );
        let text_system = cx.text_system().clone();
        let font_families = session.view().settings.font_families();
        cx.background_spawn(async move {
            gpui_measurer::warm(text_system, font_families);
            installed_fonts.warm();
        })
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
