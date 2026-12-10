use std::sync::Arc;

use book::{Book, Column};
use content::{ChapterIndex, CharacterCount};
use layout::{Measurer, Page, PageSettings, column_width, lay_out, lay_out_notice};

const WORDS_FOR_A_CHAPTER_THAT_CANNOT_BE_READ: &str = "this chapter cannot be read";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) struct LayoutGeneration(u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Landing {
    FirstPage,
    LastPage,
    PageHolding(CharacterCount),
}

pub struct Job {
    pub(crate) book: Arc<Book>,
    pub(crate) chapter: ChapterIndex,
    pub(crate) landing: Landing,
    pub(crate) generation: LayoutGeneration,
    pub(crate) settings: PageSettings,
}

pub struct WorkResult {
    pub(crate) chapter: ChapterIndex,
    pub(crate) landing: Landing,
    pub(crate) generation: LayoutGeneration,
    pub(crate) pages: Vec<Page>,
}

impl LayoutGeneration {
    pub(crate) fn next(self) -> LayoutGeneration {
        LayoutGeneration(self.0 + 1)
    }
}

impl Job {
    pub fn run(self, measurer: &dyn Measurer) -> WorkResult {
        let column = Column {
            width_in_pixels: column_width(&self.settings, measurer).0,
            text_size_in_pixels: self.settings.text_size.0,
        };
        let pages = match self.book.chapter(self.chapter, column) {
            Ok(content) => lay_out(&content, &self.settings, measurer),
            Err(_) => lay_out_notice(
                WORDS_FOR_A_CHAPTER_THAT_CANNOT_BE_READ,
                &self.settings,
                measurer,
            ),
        };
        WorkResult {
            chapter: self.chapter,
            landing: self.landing,
            generation: self.generation,
            pages,
        }
    }
}
