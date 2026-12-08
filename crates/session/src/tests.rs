#[path = "../../../tests/test_book.rs"]
mod test_book;

use std::time::Instant;

use layout::{FixedWidthMeasurer, Pixels};

use crate::{Event, Key, Response, Session, WindowSize};

const WINDOW: WindowSize = WindowSize {
    width: Pixels(900.0),
    height: Pixels(700.0),
};

struct Reader {
    session: Session,
}

impl Reader {
    fn open() -> Reader {
        Reader::open_book("three-chapters")
    }

    fn open_book(test_book_name: &str) -> Reader {
        let mut reader = Reader {
            session: Session::open(&test_book::zipped(test_book_name)).unwrap(),
        };
        reader.send(Event::Resized(WINDOW));
        reader
    }

    fn send(&mut self, event: Event) -> Response {
        let mut response = self.session.handle(event, Instant::now());
        for job in std::mem::take(&mut response.jobs) {
            let result = job.run(&FixedWidthMeasurer);
            self.session
                .handle(Event::WorkFinished(result), Instant::now());
        }
        response
    }

    fn press(&mut self, keys: &str) {
        for character in keys.chars() {
            self.send(Event::Key(Key::Character(character)));
        }
    }

    fn first_line(&self) -> String {
        self.lines().remove(0)
    }

    fn lines(&self) -> Vec<String> {
        let page = self.session.view().page.unwrap();
        page.lines
            .iter()
            .map(|line| {
                let words: Vec<&str> = line.words.iter().map(|word| word.text.as_str()).collect();
                words.join(" ")
            })
            .collect()
    }

    fn turn_to_the_page_that_starts_with(&mut self, first_line: &str) {
        let mut turned_pages = 0;
        while self.first_line() != first_line {
            self.press("j");
            turned_pages += 1;
            assert!(turned_pages < 50, "no page starts with {first_line}");
        }
    }
}

#[test]
fn a_session_shows_no_page_before_it_knows_the_window() {
    let session = Session::open(&test_book::zipped("three-chapters")).unwrap();
    assert!(session.view().page.is_none());
    assert_eq!(session.view().title, "Three Chapters");
}

#[test]
fn the_book_opens_at_its_first_page() {
    assert_eq!(Reader::open().first_line(), "The Harbour");
}

#[test]
fn j_and_k_turn_a_page_forward_and_back() {
    let mut reader = Reader::open();
    reader.press("j");
    let second_page = reader.first_line();
    assert_ne!(second_page, "The Harbour");
    reader.press("j");
    assert_ne!(reader.first_line(), second_page);
    reader.press("k");
    assert_eq!(reader.first_line(), second_page);
    reader.press("k");
    assert_eq!(reader.first_line(), "The Harbour");
}

#[test]
fn k_on_the_first_page_of_the_book_does_nothing() {
    let mut reader = Reader::open();
    reader.press("k");
    assert_eq!(reader.first_line(), "The Harbour");
}

#[test]
fn j_past_the_last_page_of_a_chapter_opens_the_next_chapter() {
    let mut reader = Reader::open();
    let mut pages_of_first_chapter = 0;
    let mut last_page_of_first_chapter = String::new();
    while reader.first_line() != "The Crossing" {
        last_page_of_first_chapter = reader.first_line();
        reader.press("j");
        pages_of_first_chapter += 1;
        assert!(pages_of_first_chapter < 50);
    }
    assert!(pages_of_first_chapter > 1);
    reader.press("k");
    assert_eq!(reader.first_line(), last_page_of_first_chapter);
    reader.press("j");
    assert_eq!(reader.first_line(), "The Crossing");
}

#[test]
fn j_on_the_last_page_of_the_book_does_nothing() {
    let mut reader = Reader::open();
    reader.press(&"j".repeat(60));
    let last_page = reader.first_line();
    reader.press("j");
    assert_eq!(reader.first_line(), last_page);
}

#[test]
fn q_and_a_closed_window_ask_to_quit() {
    let mut reader = Reader::open();
    assert!(!reader.send(Event::Key(Key::Character('j'))).should_quit);
    assert!(reader.send(Event::Key(Key::Character('q'))).should_quit);
    assert!(reader.send(Event::CloseRequested).should_quit);
}

#[test]
fn a_resize_keeps_the_text_that_was_at_the_top_of_the_page() {
    let mut reader = Reader::open();
    reader.press("jj");
    let start_before = reader.session.view().page.unwrap().start;
    reader.send(Event::Resized(WindowSize {
        width: Pixels(500.0),
        height: Pixels(400.0),
    }));
    assert!(reader.session.view().page.unwrap().start <= start_before);
    reader.press("j");
    assert!(reader.session.view().page.unwrap().start > start_before);
}

#[test]
fn a_result_laid_out_for_an_old_window_size_is_dropped() {
    let mut session = Session::open(&test_book::zipped("three-chapters")).unwrap();
    let mut first = session.handle(Event::Resized(WINDOW), Instant::now());
    let mut second = session.handle(
        Event::Resized(WindowSize {
            width: Pixels(500.0),
            height: Pixels(400.0),
        }),
        Instant::now(),
    );
    let stale = first.jobs.remove(0).run(&FixedWidthMeasurer);
    session.handle(Event::WorkFinished(stale), Instant::now());
    assert!(session.view().page.is_none());
    let fresh = second.jobs.remove(0).run(&FixedWidthMeasurer);
    session.handle(Event::WorkFinished(fresh), Instant::now());
    assert!(session.view().page.is_some());
}

#[test]
fn a_chapter_that_cannot_be_read_is_one_page_that_says_so() {
    let mut reader = Reader::open_book("code-tables-pictures");
    reader.turn_to_the_page_that_starts_with("The Log");
    reader.turn_to_the_page_that_starts_with("this chapter cannot be read");
    assert_eq!(reader.lines().len(), 1);
    let chapter_start = reader.session.view().page.unwrap().start;
    assert_eq!(chapter_start.0, 0);
    reader.press("j");
    assert_ne!(reader.first_line(), "this chapter cannot be read");
    reader.press("k");
    assert_eq!(reader.first_line(), "this chapter cannot be read");
    reader.press("k");
    assert_ne!(reader.first_line(), "this chapter cannot be read");
}

#[test]
fn the_bytes_of_a_picture_of_the_page_come_from_the_session() {
    let reader = Reader::open_book("code-tables-pictures");
    let page = reader.session.view().page.unwrap();
    let bytes = reader.session.pictures().bytes_of(&page.pictures[0].href);
    assert!(bytes.is_some_and(|bytes| bytes.starts_with(b"\x89PNG")));
}
