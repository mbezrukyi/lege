use std::sync::Arc;
use std::thread;

use crate::chapters::Work;
use crate::{Shared, ThreadCount};

const THREAD_NAME: &str = "laid-out book";

pub(crate) fn start(shared: &Arc<Shared>, ThreadCount(count): ThreadCount) {
    for _ in 0..count {
        let shared = shared.clone();
        let started = thread::Builder::new()
            .name(THREAD_NAME.to_string())
            .spawn(move || work_until_book_is_closed(&shared));
        if let Err(error) = started {
            eprintln!("lege: a thread for the layout did not start: {error}");
        }
    }
}

fn work_until_book_is_closed(shared: &Shared) {
    let mut thread_measurer = None;
    while let Some(work) = next_work(shared) {
        match work {
            Work::LayOut(to_lay_out) => shared.lay_out(to_lay_out, &mut thread_measurer),
            Work::Search(to_search) => shared.search_chapter(&to_search.search, to_search.chapter),
            Work::Drop(outdated_pages) => drop(outdated_pages),
            Work::Read(chapter) => drop(shared.read(chapter)),
        }
    }
}

fn next_work(shared: &Shared) -> Option<Work> {
    let mut chapters = shared.chapters();
    loop {
        if chapters.is_closed() {
            return None;
        }
        if let Some(work) = chapters.take_next_work() {
            return Some(work);
        }
        chapters = shared.wait_for_work(chapters);
    }
}
