use std::sync::Arc;

use book::Book;
use content::{ChapterIndex, CharacterCount};
use layout::{Measurer, Page, PageSettings, lay_out};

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
        let content = self.book.chapter(self.chapter).unwrap_or_default();
        WorkResult {
            chapter: self.chapter,
            landing: self.landing,
            generation: self.generation,
            pages: lay_out(&content, &self.settings, measurer),
        }
    }
}
