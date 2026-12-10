use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime};

use gpui::{AppContext, HeadlessAppContext, Keystroke, WindowHandle, px, size};
use image::RgbaImage;
use lege::ReaderWindow;
use session::{Session, Theme, Time};

use crate::{test_book, test_folder};

const WINDOW_WIDTH: f32 = 900.0;
const WINDOW_HEIGHT: f32 = 700.0;
const FALLBACK_FONT_FAMILY: &str = "Literata";

pub struct TestReader {
    cx: HeadlessAppContext,
    window: WindowHandle<ReaderWindow>,
    book_path: PathBuf,
    data_folder: PathBuf,
}

impl TestReader {
    pub fn open(test_book_name: &str) -> TestReader {
        TestReader::open_at(&test_book::zipped(test_book_name), &test_folder::empty())
    }

    pub fn start_again(&self) -> TestReader {
        TestReader::open_at(&self.book_path, &self.data_folder)
    }

    fn open_at(book_path: &Path, data_folder: &Path) -> TestReader {
        let text_system = Arc::new(gpui_wgpu::CosmicTextSystem::new(FALLBACK_FONT_FAMILY));
        let mut cx = HeadlessAppContext::with_platform(text_system, Arc::new(()), || {
            gpui_platform::current_headless_renderer()
        });
        cx.update(|cx| lege::load_fonts(cx));
        let now = Time {
            monotonic: Instant::now(),
            wall_clock: SystemTime::now(),
        };
        let session = Session::open(book_path, data_folder, now).unwrap();
        let window = cx
            .open_window(size(px(WINDOW_WIDTH), px(WINDOW_HEIGHT)), |window, cx| {
                cx.new(|cx| ReaderWindow::new(session, window, cx))
            })
            .unwrap();
        let mut reader = TestReader {
            cx,
            window,
            book_path: book_path.to_path_buf(),
            data_folder: data_folder.to_path_buf(),
        };
        reader.settle();
        reader
    }

    pub fn press(&mut self, key: &'static str) {
        let keystroke = Keystroke::parse(key).unwrap();
        self.cx
            .update_window(self.window.into(), |_, window, cx| {
                window.dispatch_keystroke(keystroke, cx);
            })
            .ok();
        self.settle();
    }

    pub fn wait(&mut self, duration: Duration) {
        self.cx.advance_clock(duration);
        self.settle();
    }

    pub fn theme(&mut self) -> Theme {
        self.cx
            .read_window(&self.window, |reader, cx| reader.read(cx).view().theme)
            .unwrap()
    }

    pub fn is_open(&mut self) -> bool {
        self.cx.update(|cx| !cx.windows().is_empty())
    }

    pub fn lines_of_the_page(&mut self) -> String {
        self.cx
            .read_window(&self.window, |reader, cx| {
                let view = reader.read(cx).view();
                let Some(page) = view.page else {
                    return "no page".to_string();
                };
                let mut text = String::new();
                for line in &page.lines {
                    let words: Vec<&str> =
                        line.words.iter().map(|word| word.text.as_str()).collect();
                    let left = line.words.first().map_or(0.0, |word| word.left.0);
                    let right = line
                        .words
                        .last()
                        .map_or(0.0, |word| (word.left + word.width).0);
                    text.push_str(&format!(
                        "top {:>4} from {:>4} to {:>4}  {}\n",
                        line.top.0.round(),
                        left.round(),
                        right.round(),
                        words.join(" ")
                    ));
                }
                for picture in &page.pictures {
                    text.push_str(&format!(
                        "top {:>4} from {:>4} to {:>4}  picture {} high, {}\n",
                        picture.top.0.round(),
                        picture.left.0.round(),
                        (picture.left + picture.width).0.round(),
                        picture.height.0.round(),
                        picture.href.0
                    ));
                }
                text
            })
            .unwrap()
    }

    pub fn picture_of_the_window(&mut self) -> RgbaImage {
        self.cx.capture_screenshot(self.window.into()).unwrap()
    }

    pub fn share_of_pixels_lighter_than_the_ground(&mut self) -> f32 {
        let picture = self.picture_of_the_window();
        let light = picture
            .pixels()
            .filter(|pixel| pixel.0[0] > LIGHT_CHANNEL_THRESHOLD)
            .count();
        light as f32 / (picture.width() * picture.height()) as f32
    }

    fn settle(&mut self) {
        for _ in 0..DRAWS_TO_SETTLE {
            self.cx.run_until_parked();
            self.cx
                .update_window(self.window.into(), |_, window, cx| {
                    window.draw(cx).clear(cx);
                })
                .ok();
        }
        self.cx.run_until_parked();
    }
}

const DRAWS_TO_SETTLE: usize = 3;
const LIGHT_CHANNEL_THRESHOLD: u8 = 0x80;
