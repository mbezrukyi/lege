use std::sync::Arc;

use book::{Book, Column};
use content::{ChapterIndex, CharacterCount};
use layout::{Measurer, Page, PageSettings, column_width, lay_out, lay_out_notice, page_holding};

const WORDS_FOR_A_CHAPTER_THAT_CANNOT_BE_READ: &str = "this chapter cannot be read";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) struct LayoutGeneration(u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct PageCount(pub(crate) usize);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Landing {
    PagesAfterTheFirst(PageCount),
    PagesBeforeTheLast(PageCount),
    PageHolding(CharacterCount),
}

impl Landing {
    pub(crate) const FIRST_PAGE: Landing = Landing::PagesAfterTheFirst(PageCount(0));
    pub(crate) const LAST_PAGE: Landing = Landing::PagesBeforeTheLast(PageCount(0));

    pub(crate) fn page_among(self, pages: &[Page]) -> usize {
        let last_page = pages.len().saturating_sub(1);
        match self {
            Landing::PagesAfterTheFirst(PageCount(pages_to_pass)) => pages_to_pass.min(last_page),
            Landing::PagesBeforeTheLast(PageCount(pages_to_pass)) => {
                last_page - pages_to_pass.min(last_page)
            }
            Landing::PageHolding(characters) => page_holding(pages, characters),
        }
    }

    pub(crate) fn past_the_chapter(
        self,
        chapter: ChapterIndex,
        pages_of_the_chapter: usize,
        chapter_count: usize,
    ) -> Option<(ChapterIndex, Landing)> {
        let stops_in_the_chapter = pages_of_the_chapter.max(1);
        match self {
            Landing::PagesAfterTheFirst(PageCount(pages_to_pass))
                if pages_to_pass >= stops_in_the_chapter && chapter.0 + 1 < chapter_count =>
            {
                Some((
                    ChapterIndex(chapter.0 + 1),
                    Landing::PagesAfterTheFirst(PageCount(pages_to_pass - stops_in_the_chapter)),
                ))
            }
            Landing::PagesBeforeTheLast(PageCount(pages_to_pass))
                if pages_to_pass >= stops_in_the_chapter && chapter.0 > 0 =>
            {
                Some((
                    ChapterIndex(chapter.0 - 1),
                    Landing::PagesBeforeTheLast(PageCount(pages_to_pass - stops_in_the_chapter)),
                ))
            }
            _ => None,
        }
    }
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
