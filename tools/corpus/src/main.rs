mod findings;
mod letters;

use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};

use book::{Book, TableOfContents};
use content::ChapterIndex;
use layout::{
    CharacterWidths, FixedWidthMeasurer, LineHeights, LineSpacing, LongWords, Pixels, pages,
};

use findings::{Finding, Part};
use letters::Letters;

const CORPUS_FOLDER_IN_HOME: &str = ".local/share/lege-corpus";
const FOLDER_WITH_NO_BOOK: &str = "spike";
const BOOK_EXTENSION: &str = "epub";
const NO_FILE_FOR_TABLE_OF_CONTENTS: &str = "the book names no file for it";
const TEXT_SIZE: Pixels = Pixels(18.0);
const COLUMN_WIDTH: CharacterWidths = CharacterWidths(66);
const DIMENSIONS: pages::Dimensions = pages::Dimensions {
    window_width: Pixels(1600.0),
    window_height: Pixels(900.0),
    line_spacing: LineSpacing::WhereBookSetsNone(1.45),
    picked_alignment: None,
    long_words: LongWords::Split,
    vertical_margin: LineHeights(2.0),
};

#[derive(Default)]
struct Report {
    chapter_count: usize,
    findings: Vec<Finding>,
    failures: Vec<String>,
}

enum Outcome {
    ShowsSomething,
    Empty,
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
                    let book_report = report_of(path, &corpus_folder);
                    if let Ok(mut report) = report.lock() {
                        report.chapter_count += book_report.chapter_count;
                        report.findings.extend(book_report.findings);
                        report.failures.extend(book_report.failures);
                    }
                }
            });
        }
    });
    let report = report.into_inner().unwrap_or_default();
    let judgement = findings::judge(report.findings, findings::EXPECTED);
    let mut failures = report.failures;
    failures.extend(judgement.unexpected.iter().map(Finding::to_string));
    failures.extend(
        judgement
            .unmet
            .iter()
            .map(|expectation| expectation.to_string()),
    );
    failures.sort();
    for finding in &judgement.as_expected {
        println!("{}", finding.as_expected());
    }
    for failure in &failures {
        println!("{failure}");
    }
    println!(
        "{} books, {} chapters: {} findings as expected, {} failures",
        books.len(),
        report.chapter_count,
        judgement.as_expected.len(),
        failures.len()
    );
    if failures.is_empty() {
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
                .is_some_and(|extension| extension == BOOK_EXTENSION)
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
    let table_of_contents =
        std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| book.table_of_contents()));
    let table_of_contents_finding = |reason: String| Finding {
        book: name.clone(),
        part: Part::TableOfContentsWithNoEntry,
        reason: Some(reason),
    };
    match table_of_contents {
        Ok(TableOfContents::Entries(_)) => {}
        Ok(TableOfContents::Damaged { reason }) => {
            report.findings.push(table_of_contents_finding(reason));
        }
        Ok(TableOfContents::Absent) => report.findings.push(table_of_contents_finding(
            NO_FILE_FOR_TABLE_OF_CONTENTS.to_string(),
        )),
        Err(_) => report
            .failures
            .push(format!("{name}: the table of contents crashes")),
    }
    let column = pages::window_column(
        DIMENSIONS.window_width,
        TEXT_SIZE,
        COLUMN_WIDTH,
        &FixedWidthMeasurer,
    );
    let mut chapters_that_show_something = 0;
    for index in 0..book.chapter_count() {
        report.chapter_count += 1;
        let outcome = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let chapter = match book.chapter(ChapterIndex(index)) {
                Ok(chapter) => chapter,
                Err(error) => {
                    return Outcome::CannotBeRead {
                        reason: error.to_string(),
                    };
                }
            };
            let pages = pages::lay_out(&chapter, column, &DIMENSIONS, &FixedWidthMeasurer);
            let content_letters = Letters::in_content(&chapter);
            let page_letters = Letters::in_pages(&pages);
            if page_letters != content_letters {
                return Outcome::PagesHoldOtherLetters {
                    difference: page_letters.difference_from(&content_letters),
                };
            }
            if pages.is_empty() {
                Outcome::Empty
            } else {
                Outcome::ShowsSomething
            }
        }));
        match outcome {
            Ok(Outcome::ShowsSomething) => chapters_that_show_something += 1,
            Ok(Outcome::Empty) => report.findings.push(Finding {
                book: name.clone(),
                part: Part::EmptyChapter(ChapterIndex(index)),
                reason: None,
            }),
            Ok(Outcome::CannotBeRead { reason }) => report.findings.push(Finding {
                book: name.clone(),
                part: Part::UnreadableChapter(ChapterIndex(index)),
                reason: Some(reason),
            }),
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
