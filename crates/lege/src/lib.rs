mod boxes;
pub mod command_line;
mod fonts;
mod gpui_measurer;
mod icons;
mod pictures;
mod reader_window;
mod shaped_words;
mod shapers;
mod theme;

use std::sync::Arc;
use std::time::{Instant, SystemTime};

use gpui::{App, AppContext, WindowOptions};
use session::{
    Folders, FontFamiliesOfThePage, Session, Signal, Start, Threads, Time, WorkOfLaidOutBooks,
    Workers,
};

use fonts::{Fonts, FontsOfThePage};
use gpui_measurer::GpuiMeasurer;
use shapers::{shaper_of_a_worker, warm};

pub use fonts::{font_families_of_the_system, load_fonts};
pub use reader_window::ReaderWindow;

const SIGNALS_KEPT_UNTIL_THE_WINDOW_WAKES: usize = 1;

pub struct SignalsOfLaidOutBooks(pub(crate) async_channel::Receiver<()>);

pub fn work_of_laid_out_books(
    workers: Arc<dyn Workers>,
) -> (WorkOfLaidOutBooks, SignalsOfLaidOutBooks) {
    let (raised_signals, signals) = async_channel::bounded(SIGNALS_KEPT_UNTIL_THE_WINDOW_WAKES);
    let work = WorkOfLaidOutBooks {
        measurers: Arc::new(|families: &FontFamiliesOfThePage| {
            Box::new(GpuiMeasurer::new(
                shaper_of_a_worker(),
                FontsOfThePage::of(families),
            ))
        }),
        signal: Signal::raising(move || {
            raised_signals.try_send(()).ok();
        }),
        workers,
    };
    (work, SignalsOfLaidOutBooks(signals))
}

pub fn run(start: Start, folders: Folders) {
    gpui_platform::application().run(move |cx: &mut App| {
        load_fonts(cx);
        let now = Time {
            monotonic: Instant::now(),
            wall_clock: SystemTime::now(),
        };
        let (work, signals) = work_of_laid_out_books(Arc::new(Threads));
        let session = Session::start(start, &folders, font_families_of_the_system(cx), work, now);
        let shaper_of_the_window = cx.text_system().clone();
        let fonts_of_the_page = Fonts::of(session.view().settings).of_the_page;
        cx.background_spawn(async move { warm(shaper_of_the_window, fonts_of_the_page) })
            .detach();
        cx.on_window_closed(|cx, _| {
            if cx.windows().is_empty() {
                cx.quit();
            }
        })
        .detach();
        let opened = cx.open_window(WindowOptions::default(), |window, cx| {
            cx.new(|cx| ReaderWindow::new(session, signals, window, cx))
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
