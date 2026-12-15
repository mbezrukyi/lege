use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread;

use content::{Chapter, CharacterCount};
use layout::{
    Measurer, Page, character_at, column_of_window, lay_out, lay_out_notice, length_of, texts_of,
};

use crate::held_chapters::{
    ChapterToLayOut, ChapterToSearch, CharacterFound, Holding, LaidOutChapter, Piece,
    PointToLookUnder, SearchedChapter,
};
use crate::search::MatchesOfTheSearch;
use crate::{
    FontFamiliesOfThePage, MakerOfMeasurers, Shared, WORDS_FOR_A_CHAPTER_THAT_CANNOT_BE_READ,
};

const NAME_OF_A_WORKER_THREAD: &str = "laid-out book";
const WORKER_COUNT: usize = 4;

pub trait Workers: Send + Sync {
    fn start_on(&self, work: Work);
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PieceOfWork {
    Done,
    NoneToDo,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Wait {
    ThereIsWork,
    TheBookIsClosed,
}

struct MeasurerOfFonts {
    fonts: FontFamiliesOfThePage,
    measurer: Box<dyn Measurer + Send>,
}

pub struct Work {
    shared: Arc<Shared>,
    measurer: Option<MeasurerOfFonts>,
}

fn measurer_of<'a>(
    fonts: &FontFamiliesOfThePage,
    held_measurer: &'a mut Option<MeasurerOfFonts>,
    measurers: &MakerOfMeasurers,
) -> &'a (dyn Measurer + Send) {
    let is_measurer_of_these_fonts = held_measurer
        .as_ref()
        .is_some_and(|of_fonts| of_fonts.fonts == *fonts);
    if !is_measurer_of_these_fonts {
        *held_measurer = None;
    }
    &*held_measurer
        .get_or_insert_with(|| MeasurerOfFonts {
            fonts: fonts.clone(),
            measurer: measurers(fonts),
        })
        .measurer
}

impl Work {
    pub(crate) fn of(shared: Arc<Shared>) -> Work {
        Work {
            shared,
            measurer: None,
        }
    }

    pub(crate) fn for_another_worker(&self) -> Work {
        Work::of(self.shared.clone())
    }

    pub fn is_of_a_closed_book(&self) -> bool {
        self.shared.held_chapters().is_closed()
    }

    pub fn wait_for_a_piece(&self) -> Wait {
        let mut held_chapters = self.shared.held_chapters();
        loop {
            if held_chapters.is_closed() {
                return Wait::TheBookIsClosed;
            }
            if held_chapters.has_a_piece_of_work() {
                return Wait::ThereIsWork;
            }
            held_chapters = self
                .shared
                .has_work_or_is_closed
                .wait(held_chapters)
                .unwrap_or_else(PoisonError::into_inner);
        }
    }

    pub fn do_the_next_piece(&mut self) -> PieceOfWork {
        let piece = self.shared.held_chapters().take_the_next_piece_of_work();
        match piece {
            Some(Piece::LookUnderAPoint(to_look_under)) => self.look_under_a_point(to_look_under),
            Some(Piece::LayOut(to_lay_out)) => self.lay_out(to_lay_out),
            Some(Piece::Drop(out_of_date)) => drop(out_of_date),
            Some(Piece::Search(to_search)) => self.search(to_search),
            None => return PieceOfWork::NoneToDo,
        }
        PieceOfWork::Done
    }

    fn look_under_a_point(&mut self, to_look_under: PointToLookUnder) {
        let measurer = measurer_of(
            &to_look_under.fonts,
            &mut self.measurer,
            &self.shared.measurers,
        );
        let point = to_look_under.point;
        let character = character_at(&point.word, point.left, measurer);
        let holding = self.shared.held_chapters().hold_character(CharacterFound {
            point,
            number_of_the_settings: to_look_under.number_of_the_settings,
            character,
        });
        if holding == Holding::Held {
            self.shared.signal.raise();
        }
    }

    fn search(&mut self, to_search: ChapterToSearch) {
        let settings = &to_search.settings;
        let measurer_of_the_fonts =
            measurer_of(&settings.fonts, &mut self.measurer, &self.shared.measurers);
        let measurer = &to_search.widths_of_words.remembering(measurer_of_the_fonts);
        let column = column_of_window(
            settings.page.window_width,
            settings.text_size,
            settings.column_width_in_characters,
            measurer,
        );
        let chapter_index = to_search.chapter;
        let content = self.shared.held_chapters().content_for(
            chapter_index,
            to_search.number_of_the_settings,
            column,
        );
        let Some(content) = content else {
            return;
        };
        let book = &self.shared.book;
        let chapter = catch_unwind(AssertUnwindSafe(|| {
            content.read_once_with(|| book.chapter(chapter_index, column).ok())
        }))
        .ok()
        .flatten();
        let matches = chapter.map_or_else(Vec::new, |chapter| {
            to_search
                .text
                .matches_in(chapter_index, &texts_of(&chapter))
        });
        let searched = SearchedChapter {
            chapter: chapter_index,
            number_of_the_search: to_search.number_of_the_search,
            matches: matches.into(),
        };
        let matches_of_the_search = self.shared.held_chapters().hold_searched(searched);
        self.shared.has_work_or_is_closed.notify_all();
        if matches_of_the_search == MatchesOfTheSearch::Grew {
            self.shared.signal.raise();
        }
    }

    fn lay_out(&mut self, to_lay_out: ChapterToLayOut) {
        let settings = &to_lay_out.settings;
        let measurer_of_the_fonts =
            measurer_of(&settings.fonts, &mut self.measurer, &self.shared.measurers);
        let measurer = &to_lay_out
            .widths_of_words
            .remembering(measurer_of_the_fonts);
        let column = column_of_window(
            settings.page.window_width,
            settings.text_size,
            settings.column_width_in_characters,
            measurer,
        );
        let pages_of_the_notice = || {
            lay_out_notice(
                WORDS_FOR_A_CHAPTER_THAT_CANNOT_BE_READ,
                column,
                &settings.page,
                measurer,
            )
        };
        let chapter_index = to_lay_out.chapter;
        let content = self.shared.held_chapters().content_for(
            chapter_index,
            to_lay_out.number_of_the_settings,
            column,
        );
        let Some(content) = content else {
            return;
        };
        let book = &self.shared.book;
        let laid_out = catch_unwind(AssertUnwindSafe(|| -> (Option<Arc<Chapter>>, Vec<Page>) {
            let chapter = content.read_once_with(|| book.chapter(chapter_index, column).ok());
            let pages = match &chapter {
                Some(chapter) => lay_out(chapter, column, &settings.page, measurer),
                None => pages_of_the_notice(),
            };
            (chapter, pages)
        }));
        let did_the_layout_panic = laid_out.is_err();
        let (content, pages) = laid_out.unwrap_or_else(|_| (None, pages_of_the_notice()));
        let length = content.as_deref().map_or(CharacterCount(0), length_of);
        let held_or_out_of_date = self.shared.held_chapters().hold(LaidOutChapter {
            chapter: chapter_index,
            number_of_the_settings: to_lay_out.number_of_the_settings,
            content,
            pages,
            length,
        });
        if did_the_layout_panic {
            self.measurer = None;
        }
        self.shared.has_work_or_is_closed.notify_all();
        if held_or_out_of_date.is_ok() {
            self.shared.signal.raise();
        }
    }
}

#[derive(Debug, Clone, Copy, Default)]
pub struct Threads;

impl Workers for Threads {
    fn start_on(&self, work: Work) {
        for _ in 0..WORKER_COUNT {
            let mut work = work.for_another_worker();
            let started = thread::Builder::new()
                .name(NAME_OF_A_WORKER_THREAD.to_string())
                .spawn(move || {
                    while work.wait_for_a_piece() == Wait::ThereIsWork {
                        work.do_the_next_piece();
                    }
                });
            if let Err(error) = started {
                eprintln!("lege: a thread for the layout did not start: {error}");
            }
        }
    }
}

#[derive(Default)]
pub struct ByHand {
    works: Mutex<Vec<Work>>,
}

impl Workers for ByHand {
    fn start_on(&self, work: Work) {
        self.works
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(work);
    }
}

impl ByHand {
    pub fn do_the_next_piece_of_work(&self) -> PieceOfWork {
        let mut works = self.works.lock().unwrap_or_else(PoisonError::into_inner);
        works.retain(|work| !work.is_of_a_closed_book());
        let is_a_piece_done = works
            .iter_mut()
            .any(|work| work.do_the_next_piece() == PieceOfWork::Done);
        if is_a_piece_done {
            PieceOfWork::Done
        } else {
            PieceOfWork::NoneToDo
        }
    }
}
