use content::Place;
use laid_out_book::search::{Match, Matches, SearchedText};
use laid_out_book::{BookPage, Direction, LaidOutBook};
use layout::wide_tables::Scroll;

use crate::jump_list::StepCount;
use crate::visual_mode::VisualMode;
use crate::{Session, WindowRequests};

const NOT_FOUND: &str = "not found";
const CONTINUED_FROM_START: &str = "search continued from the start";
const CONTINUED_FROM_END: &str = "search continued from the end";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Step {
    pub(crate) direction: Direction,
    pub(crate) count: StepCount,
}

#[derive(Clone, Copy)]
pub(crate) enum Origin<'a> {
    Cursor(Place),
    ShownPage(&'a BookPage),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct CurrentMatch {
    pub(crate) found: Match,
    pub(crate) number: usize,
    pub(crate) match_count: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Stepped {
    pub(crate) current: CurrentMatch,
    pub(crate) has_passed_end: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) struct HighlightedMatches<'a> {
    pub(crate) on_page: &'a [Match],
    pub(crate) current: Option<&'a Match>,
}

#[derive(Debug)]
pub(crate) struct Search {
    typed: String,
    matches: Matches,
    current: CurrentMatch,
    are_matches_highlighted: bool,
}

impl CurrentMatch {
    fn at(index: usize, matches: &Matches) -> Option<CurrentMatch> {
        Some(CurrentMatch {
            found: matches.at(index)?.clone(),
            number: index + 1,
            match_count: matches.count(),
        })
    }

    fn starts_on(&self, page: &BookPage) -> bool {
        self.found.chapter == page.chapter && page.characters.contains(&self.found.characters.start)
    }
}

impl Search {
    pub(crate) fn start(
        text: &SearchedText,
        typed: &str,
        from: Place,
        laid_out_book: &LaidOutBook,
    ) -> Option<Search> {
        let matches = laid_out_book.matches_of(text);
        let first = matches.first_from(from)?;
        let current = CurrentMatch::at(matches.index_of(first)?, &matches)?;
        Some(Search {
            typed: typed.to_string(),
            matches,
            current,
            are_matches_highlighted: true,
        })
    }

    pub(crate) fn typed(&self) -> &str {
        &self.typed
    }

    pub(crate) fn current(&self) -> &CurrentMatch {
        &self.current
    }

    pub(crate) fn step(&mut self, step: Step, origin: Origin) -> Option<Stepped> {
        let (place, is_on_match) = match origin {
            Origin::Cursor(cursor) => (cursor, self.is_match_at(cursor)),
            Origin::ShownPage(page) if self.current.starts_on(page) => {
                (self.current.found.place(), true)
            }
            Origin::ShownPage(page) => (page.start(), false),
        };
        let matches_before = self.matches.count_before(place) as i64;
        let further_steps = step.count.0.saturating_sub(1) as i64;
        let index = match step.direction {
            Direction::Forward => matches_before + i64::from(is_on_match) + further_steps,
            Direction::Back => matches_before - 1 - further_steps,
        };
        let match_count = self.matches.count() as i64;
        self.current = CurrentMatch::at(index.rem_euclid(match_count) as usize, &self.matches)?;
        self.are_matches_highlighted = true;
        Some(Stepped {
            current: self.current.clone(),
            has_passed_end: !(0..match_count).contains(&index),
        })
    }

    fn is_match_at(&self, place: Place) -> bool {
        self.matches
            .at(self.matches.count_before(place))
            .is_some_and(|found| found.place() == place)
    }

    pub(crate) fn remove_highlights(&mut self) {
        self.are_matches_highlighted = false;
    }

    pub(crate) fn highlighted_on(&self, page: &BookPage) -> HighlightedMatches<'_> {
        if !self.are_matches_highlighted {
            return HighlightedMatches::default();
        }
        let in_chapter = self.matches.in_chapter(page.chapter);
        let first =
            in_chapter.partition_point(|found| found.characters.end <= page.characters.start);
        let after_last =
            in_chapter.partition_point(|found| found.characters.start < page.characters.end);
        let on_page = &in_chapter[first..after_last.max(first)];
        HighlightedMatches {
            on_page,
            current: Some(&self.current.found).filter(|current| on_page.contains(current)),
        }
    }
}

impl Session {
    pub(crate) fn start_search(&mut self, text: &str, typed: &str) -> WindowRequests {
        let cursor = self.visual_mode.as_ref().map(VisualMode::cursor);
        let (Some(text), Some(from), Some(open_book)) = (
            SearchedText::of(text),
            cursor.or(self.shown_page_start()),
            &mut self.open_book,
        ) else {
            return WindowRequests::default();
        };
        open_book.search = Search::start(&text, typed, from, &open_book.laid_out_book);
        match open_book.search.as_ref().map(Search::current).cloned() {
            Some(first) => self.show_match(typed.to_string(), &first),
            None => {
                self.command_box
                    .show_error(NOT_FOUND, Some(typed.to_string()));
                WindowRequests::default()
            }
        }
    }

    pub(crate) fn step_through_matches(&mut self, step: Step) -> WindowRequests {
        let cursor = self.visual_mode.as_ref().map(VisualMode::cursor);
        let Some(open_book) = &mut self.open_book else {
            return WindowRequests::default();
        };
        let origin = match (cursor, &open_book.shown) {
            (None, Some(page)) => Origin::ShownPage(page),
            (cursor, _) => Origin::Cursor(cursor.unwrap_or(open_book.place)),
        };
        let Some(search) = &mut open_book.search else {
            return WindowRequests::default();
        };
        let Some(stepped) = search.step(step, origin) else {
            return WindowRequests::default();
        };
        let typed = search.typed().to_string();
        let requests = self.show_match(typed, &stepped.current);
        if stepped.has_passed_end {
            self.command_box.show_message(match step.direction {
                Direction::Forward => CONTINUED_FROM_START,
                Direction::Back => CONTINUED_FROM_END,
            });
        }
        requests
    }

    fn show_match(&mut self, typed: String, current: &CurrentMatch) -> WindowRequests {
        self.command_box
            .show_match(typed, current.number, current.match_count);
        let requests = self.jump_to_place(current.found.place());
        self.scroll_wide_tables(&Scroll::ToShow(current.found.characters.clone()));
        requests
    }
}

#[cfg(test)]
mod tests;
