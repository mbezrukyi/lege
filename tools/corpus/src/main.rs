mod letters;

use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};

use book::{Book, Column};
use content::ChapterIndex;
use layout::{FixedWidthMeasurer, PageSettings, Pixels, column_width, lay_out};

use letters::Letters;

const CORPUS_FOLDER_IN_HOME: &str = ".local/share/lege-corpus";
const FOLDER_WITH_NO_BOOK: &str = "spike";
const EXTENSION_OF_A_BOOK: &str = "epub";
const SETTINGS: PageSettings = PageSettings {
    window_width: Pixels(1600.0),
    window_height: Pixels(900.0),
    text_size: Pixels(18.0),
    line_spacing: 1.45,
    column_width_in_characters: 66,
    vertical_margin_in_lines: 2.0,
};

#[derive(Default)]
struct Report {
    chapter_count: usize,
    chapters_that_show_nothing: Vec<String>,
    failures: Vec<String>,
}

enum Outcome {
    ShowsSomething,
    ShowsNothing,
    CannotBeRead { reason: String },
    PagesHoldOtherLetters { difference: String },
}

fn main() -> ExitCode {
    let Some(corpus_folder) = std::env::var_os("HOME")
        .map(|home| PathBuf::from(home).join(CORPUS_FOLDER_IN_HOME))
        .filter(|folder| folder.is_dir())
    else {
        eprintln!("the corpus is not on this machine: ~/{CORPUS_FOLDER_IN_HOME} is no folder");
        return ExitCode::FAILURE;
    };
    let books = books_in(&corpus_folder);
    if books.is_empty() {
        eprintln!("the corpus holds no book: {}", corpus_folder.display());
        return ExitCode::FAILURE;
    }
    let next_book = AtomicUsize::new(0);
    let report = Mutex::new(Report::default());
    std::panic::set_hook(Box::new(|_| {}));
    std::thread::scope(|scope| {
        let worker_count = std::thread::available_parallelism().map_or(1, |count| count.get());
        for _ in 0..worker_count {
            scope.spawn(|| {
                while let Some(path) = books.get(next_book.fetch_add(1, Ordering::Relaxed)) {
                    let of_book = report_of(path, &corpus_folder);
                    if let Ok(mut report) = report.lock() {
                        report.chapter_count += of_book.chapter_count;
                        report
                            .chapters_that_show_nothing
                            .extend(of_book.chapters_that_show_nothing);
                        report.failures.extend(of_book.failures);
                    }
                }
            });
        }
    });
    let mut report = report.into_inner().unwrap_or_default();
    report.chapters_that_show_nothing.sort();
    report.failures.sort();
    for chapter in &report.chapters_that_show_nothing {
        println!("{chapter} shows nothing");
    }
    for failure in &report.failures {
        println!("{failure}");
    }
    println!(
        "{} books, {} chapters: {} show nothing, {} failures",
        books.len(),
        report.chapter_count,
        report.chapters_that_show_nothing.len(),
        report.failures.len()
    );
    if report.failures.is_empty() {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}

fn books_in(corpus_folder: &Path) -> Vec<PathBuf> {
    let entries_of = |folder: &Path| -> Vec<PathBuf> {
        std::fs::read_dir(folder)
            .map(|entries| entries.flatten().map(|entry| entry.path()).collect())
            .unwrap_or_default()
    };
    let mut books: Vec<PathBuf> = entries_of(corpus_folder)
        .into_iter()
        .filter(|folder| folder.is_dir() && !folder.ends_with(FOLDER_WITH_NO_BOOK))
        .flat_map(|folder| entries_of(&folder))
        .filter(|path| {
            path.extension()
                .is_some_and(|extension| extension == EXTENSION_OF_A_BOOK)
        })
        .collect();
    books.sort();
    books
}

fn report_of(path: &Path, corpus_folder: &Path) -> Report {
    let name = path
        .strip_prefix(corpus_folder)
        .unwrap_or(path)
        .display()
        .to_string();
    let mut report = Report::default();
    let book = match Book::open(path) {
        Ok(book) => book,
        Err(error) => {
            report
                .failures
                .push(format!("{name}: does not open: {error}"));
            return report;
        }
    };
    let column = Column {
        width_in_pixels: column_width(&SETTINGS, &FixedWidthMeasurer).0,
        text_size_in_pixels: SETTINGS.text_size.0,
    };
    let mut chapters_that_show_something = 0;
    for index in 0..book.chapter_count() {
        report.chapter_count += 1;
        let outcome = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let chapter = match book.chapter(ChapterIndex(index), column) {
                Ok(chapter) => chapter,
                Err(error) => {
                    return Outcome::CannotBeRead {
                        reason: error.to_string(),
                    };
                }
            };
            let pages = lay_out(&chapter, &SETTINGS, &FixedWidthMeasurer);
            let letters_of_the_content = Letters::of_content(&chapter);
            let letters_of_the_pages = Letters::of_pages(&pages);
            if letters_of_the_pages != letters_of_the_content {
                return Outcome::PagesHoldOtherLetters {
                    difference: letters_of_the_pages.difference_from(&letters_of_the_content),
                };
            }
            let shows_something = pages
                .iter()
                .any(|page| !page.lines.is_empty() || !page.pictures.is_empty());
            if shows_something {
                Outcome::ShowsSomething
            } else {
                Outcome::ShowsNothing
            }
        }));
        match outcome {
            Ok(Outcome::ShowsSomething) => chapters_that_show_something += 1,
            Ok(Outcome::ShowsNothing) => report
                .chapters_that_show_nothing
                .push(format!("{name}: chapter {index}")),
            Ok(Outcome::CannotBeRead { reason }) => report
                .failures
                .push(format!("{name}: chapter {index} cannot be read: {reason}")),
            Ok(Outcome::PagesHoldOtherLetters { difference }) => report.failures.push(format!(
                "{name}: chapter {index}: the pages hold other letters than the content, \
                 as counts on the pages/in the content: {difference}"
            )),
            Err(_) => report
                .failures
                .push(format!("{name}: chapter {index} crashes")),
        }
    }
    if chapters_that_show_something == 0 {
        report
            .failures
            .push(format!("{name}: no chapter shows anything"));
    }
    report
}
