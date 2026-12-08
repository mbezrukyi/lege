mod job;

use std::path::Path;
use std::sync::Arc;
use std::time::Instant;

use book::Book;
pub use book::OpenError;
use content::{ChapterIndex, CharacterCount, PictureHref};
use layout::{Page, PageSettings, Pixels, page_holding};

pub use job::{Job, WorkResult};
use job::{Landing, LayoutGeneration};

const TEXT_SIZE: Pixels = Pixels(18.0);
const LINE_SPACING: f32 = 1.45;
const COLUMN_WIDTH_IN_CHARACTERS: usize = 66;
const VERTICAL_MARGIN_IN_LINES: f32 = 2.0;
const TITLE_OF_A_BOOK_WITH_NO_TITLE: &str = "lege";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Key {
    Character(char),
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WindowSize {
    pub width: Pixels,
    pub height: Pixels,
}

pub enum Event {
    Key(Key),
    Resized(WindowSize),
    WorkFinished(WorkResult),
    CloseRequested,
}

#[derive(Default)]
pub struct Response {
    pub should_quit: bool,
    pub jobs: Vec<Job>,
}

pub struct View<'a> {
    pub title: &'a str,
    pub page: Option<&'a Page>,
}

#[derive(Clone)]
pub struct Pictures {
    book: Arc<Book>,
}

impl Pictures {
    pub fn bytes_of(&self, href: &PictureHref) -> Option<Vec<u8>> {
        self.book.picture(href)
    }
}

struct ShownChapter {
    index: ChapterIndex,
    pages: Vec<Page>,
    page: usize,
}

pub struct Session {
    book: Arc<Book>,
    title: String,
    window_size: Option<WindowSize>,
    shown: Option<ShownChapter>,
    generation: LayoutGeneration,
    is_layout_running: bool,
}

impl Session {
    pub fn open(book_path: &Path) -> Result<Session, OpenError> {
        let book = Book::open(book_path)?;
        Ok(Session {
            title: book
                .title()
                .unwrap_or_else(|| TITLE_OF_A_BOOK_WITH_NO_TITLE.to_string()),
            book: Arc::new(book),
            window_size: None,
            shown: None,
            generation: LayoutGeneration::default(),
            is_layout_running: false,
        })
    }

    pub fn handle(&mut self, event: Event, _now: Instant) -> Response {
        match event {
            Event::Key(Key::Character('j')) => self.turn_forward(),
            Event::Key(Key::Character('k')) => self.turn_back(),
            Event::Key(Key::Character('q')) | Event::CloseRequested => Response {
                should_quit: true,
                ..Response::default()
            },
            Event::Key(Key::Character(_)) => Response::default(),
            Event::Resized(window_size) => self.resize(window_size),
            Event::WorkFinished(result) => {
                self.take(result);
                Response::default()
            }
        }
    }

    pub fn view(&self) -> View<'_> {
        View {
            title: &self.title,
            page: self
                .shown
                .as_ref()
                .and_then(|shown| shown.pages.get(shown.page)),
        }
    }

    pub fn pictures(&self) -> Pictures {
        Pictures {
            book: self.book.clone(),
        }
    }

    fn turn_forward(&mut self) -> Response {
        let Some(shown) = &mut self.shown else {
            return Response::default();
        };
        if shown.page + 1 < shown.pages.len() {
            shown.page += 1;
            return Response::default();
        }
        let next = ChapterIndex(shown.index.0 + 1);
        if next.0 < self.book.chapter_count() {
            return self.start_layout(next, Landing::FirstPage);
        }
        Response::default()
    }

    fn turn_back(&mut self) -> Response {
        let Some(shown) = &mut self.shown else {
            return Response::default();
        };
        if shown.page > 0 {
            shown.page -= 1;
            return Response::default();
        }
        match shown.index.0.checked_sub(1) {
            Some(previous) => self.start_layout(ChapterIndex(previous), Landing::LastPage),
            None => Response::default(),
        }
    }

    fn resize(&mut self, window_size: WindowSize) -> Response {
        if self.window_size == Some(window_size) {
            return Response::default();
        }
        self.window_size = Some(window_size);
        self.generation = self.generation.next();
        self.is_layout_running = false;
        let (chapter, landing) = match &self.shown {
            Some(shown) => (
                shown.index,
                Landing::PageHolding(
                    shown
                        .pages
                        .get(shown.page)
                        .map_or(CharacterCount(0), |page| page.start),
                ),
            ),
            None => (ChapterIndex(0), Landing::FirstPage),
        };
        self.start_layout(chapter, landing)
    }

    fn start_layout(&mut self, chapter: ChapterIndex, landing: Landing) -> Response {
        let Some(window_size) = self.window_size else {
            return Response::default();
        };
        if self.is_layout_running {
            return Response::default();
        }
        self.is_layout_running = true;
        Response {
            should_quit: false,
            jobs: vec![Job {
                book: self.book.clone(),
                chapter,
                landing,
                generation: self.generation,
                settings: PageSettings {
                    window_width: window_size.width,
                    window_height: window_size.height,
                    text_size: TEXT_SIZE,
                    line_spacing: LINE_SPACING,
                    column_width_in_characters: COLUMN_WIDTH_IN_CHARACTERS,
                    vertical_margin_in_lines: VERTICAL_MARGIN_IN_LINES,
                },
            }],
        }
    }

    fn take(&mut self, result: WorkResult) {
        if result.generation != self.generation {
            return;
        }
        self.is_layout_running = false;
        let page = match result.landing {
            Landing::FirstPage => 0,
            Landing::LastPage => result.pages.len().saturating_sub(1),
            Landing::PageHolding(characters) => page_holding(&result.pages, characters),
        };
        self.shown = Some(ShownChapter {
            index: result.chapter,
            pages: result.pages,
            page,
        });
    }
}

#[cfg(test)]
mod tests;
