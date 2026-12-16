use std::sync::Arc;
use std::thread;

use crate::held_chapters::Piece;
use crate::{Shared, ThreadCount};

const NAME_OF_A_WORKER_THREAD: &str = "laid-out book";

pub(crate) fn start(shared: &Arc<Shared>, ThreadCount(count): ThreadCount) {
    for _ in 0..count {
        let shared = shared.clone();
        let started = thread::Builder::new()
            .name(NAME_OF_A_WORKER_THREAD.to_string())
            .spawn(move || work_until_the_book_is_closed(&shared));
        if let Err(error) = started {
            eprintln!("lege: a thread for the layout did not start: {error}");
        }
    }
}

fn work_until_the_book_is_closed(shared: &Shared) {
    let mut measurer = None;
    while let Some(piece) = next_piece(shared) {
        match piece {
            Piece::LayOut(to_lay_out) => shared.lay_out(to_lay_out, &mut measurer),
            Piece::Search(to_search) => shared.search_chapter(&to_search.search, to_search.chapter),
            Piece::Drop(out_of_date) => drop(out_of_date),
            Piece::Read(chapter) => drop(shared.read(chapter)),
        }
    }
}

fn next_piece(shared: &Shared) -> Option<Piece> {
    let mut held_chapters = shared.held_chapters();
    loop {
        if held_chapters.is_closed() {
            return None;
        }
        if let Some(piece) = held_chapters.take_the_next_piece_of_work() {
            return Some(piece);
        }
        held_chapters = shared.wait_for_work(held_chapters);
    }
}
