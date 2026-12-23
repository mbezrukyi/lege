use std::collections::BTreeMap;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime};

use book::Fingerprint;
use content::{ChapterIndex, CharacterCount, Name, Place, TextDirection};
use layout::Pixels;
use serde::{Deserialize, Serialize};

use crate::laying_out::{DEFAULT_TEXT_SIZE, LARGEST_TEXT_SIZE, SMALLEST_TEXT_SIZE};
use crate::mark::{MarkLetter, Marks};
use crate::open_book::OpenBook;
use crate::percent::Percent;
use crate::{Session, Theme, Time};

const BOOKS_FOLDER: &str = "books";
const FILE_FOR_ALL_BOOKS: &str = "all-books.toml";
const BOOK_FILE_EXTENSION: &str = "toml";
const SECOND_FILE_NUMBER: usize = 2;
const WAIT_AFTER_LAST_KEY: Duration = Duration::from_secs(1);
const LAST_READ_STEP: Duration = Duration::from_secs(1);

pub(crate) struct SavedState {
    folder: PathBuf,
    written_for_all_books: ForAllBooks,
    written_book: Option<WrittenBook>,
    write_due: Option<Instant>,
}

#[derive(Clone)]
struct WrittenBook {
    book: SavedBook,
    newest_time_another_book_was_read: Option<SystemTime>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Cause {
    Key,
    Other,
}

pub(crate) struct Current<'a> {
    pub(crate) book: Option<CurrentBook<'a>>,
    pub(crate) for_all_books: ForAllBooks,
}

pub(crate) struct CurrentBook<'a> {
    pub(crate) found: &'a SavedBook,
    pub(crate) place: Place,
    pub(crate) marks: &'a Marks,
    pub(crate) count_percent: Box<dyn Fn() -> Percent + 'a>,
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct SavedBook {
    file: PathBuf,
    pub(crate) path: PathBuf,
    pub(crate) fingerprint: Fingerprint,
    pub(crate) title: Name,
    pub(crate) place: Place,
    pub(crate) last_read: SystemTime,
    pub(crate) progress: Percent,
    pub(crate) is_progress_outdated: bool,
    pub(crate) marks: Marks,
}

impl SavedBook {
    pub(crate) fn is_moved(&self) -> bool {
        !self.path.exists()
    }

    pub(crate) fn found_at(
        self,
        path: &Path,
        fingerprint: &Fingerprint,
        title: &Name,
    ) -> SavedBook {
        SavedBook {
            is_progress_outdated: self.fingerprint != *fingerprint,
            path: path.to_path_buf(),
            fingerprint: fingerprint.clone(),
            title: title.clone(),
            ..self
        }
    }

    fn is_same_book_as(&self, other: &SavedBook) -> bool {
        self.file == other.file && self.path == other.path && self.fingerprint == other.fingerprint
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct ForAllBooks {
    pub(crate) text_size: Pixels,
    pub(crate) theme: Theme,
}

#[derive(Serialize, Deserialize)]
struct BookFile {
    path: PathBuf,
    fingerprint: String,
    title: String,
    title_text_direction: Option<TextDirection>,
    last_read: u64,
    #[serde(default)]
    progress: Percent,
    place: PlaceInBookFile,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    marks: BTreeMap<String, PlaceInBookFile>,
}

#[derive(Serialize, Deserialize)]
struct PlaceInBookFile {
    chapter: usize,
    distance_from_chapter_start: usize,
}

impl PlaceInBookFile {
    fn of(place: Place) -> PlaceInBookFile {
        PlaceInBookFile {
            chapter: place.chapter.0,
            distance_from_chapter_start: place.distance_from_chapter_start.0,
        }
    }

    fn place(&self) -> Place {
        Place {
            chapter: ChapterIndex(self.chapter),
            distance_from_chapter_start: CharacterCount(self.distance_from_chapter_start),
        }
    }
}

impl Default for ForAllBooks {
    fn default() -> ForAllBooks {
        ForAllBooks {
            text_size: DEFAULT_TEXT_SIZE,
            theme: Theme::default(),
        }
    }
}

impl SavedState {
    pub(crate) fn in_folder(folder: &Path) -> SavedState {
        SavedState {
            folder: folder.to_path_buf(),
            written_for_all_books: read_for_all_books(folder),
            written_book: None,
            write_due: None,
        }
    }

    pub(crate) fn after_event(
        &mut self,
        now: Time,
        cause: Cause,
        current: &Current,
    ) -> Option<Instant> {
        if !self.is_unsaved(current) {
            self.write_due = None;
            return None;
        }
        match self.write_due.filter(|_| cause != Cause::Key) {
            Some(due) if due <= now.monotonic => self.write_now(now, current),
            Some(_) => {}
            None => self.write_due = Some(now.monotonic + WAIT_AFTER_LAST_KEY),
        }
        self.write_due
    }

    pub(crate) fn write_now(&mut self, now: Time, current: &Current) {
        let mut written = Ok(());
        if let Some(book) = &current.book {
            written = self.write_current_book(now, book);
        }
        if current.for_all_books != self.written_for_all_books {
            written = written.and(self.write_for_all_books(current.for_all_books));
        }
        if let Err(error) = written {
            eprintln!("lege: the saved state was not written: {error}");
        }
        self.write_due = None;
    }

    fn is_unsaved(&self, current: &Current) -> bool {
        let is_book_unsaved = current.book.as_ref().is_some_and(|book| {
            let written = self
                .written(book.found)
                .map_or(book.found, |written| &written.book);
            written.place != book.place || written.marks != *book.marks
        });
        is_book_unsaved || current.for_all_books != self.written_for_all_books
    }

    fn written(&self, found: &SavedBook) -> Option<&WrittenBook> {
        self.written_book
            .as_ref()
            .filter(|written| written.book.is_same_book_as(found))
    }

    fn write_current_book(&mut self, now: Time, current: &CurrentBook) -> io::Result<()> {
        let WrittenBook {
            mut book,
            newest_time_another_book_was_read,
        } = match self.written(current.found) {
            Some(written) => written.clone(),
            None => {
                self.remove_other_books_at_same_path(current.found);
                WrittenBook {
                    book: current.found.clone(),
                    newest_time_another_book_was_read: self
                        .newest_time_another_book_was_read(current.found),
                }
            }
        };
        if book.is_progress_outdated || book.place != current.place {
            book.progress = (current.count_percent)();
            book.is_progress_outdated = false;
        }
        book.place = current.place;
        book.marks.clone_from(current.marks);
        let earliest_last_read = newest_time_another_book_was_read
            .map_or(SystemTime::UNIX_EPOCH, |newest| newest + LAST_READ_STEP);
        book.last_read = now.wall_clock.max(earliest_last_read);
        let written = self.write_book(&book);
        self.written_book = Some(WrittenBook {
            book,
            newest_time_another_book_was_read,
        });
        written
    }

    pub(crate) fn book(&self, path: &Path, fingerprint: &Fingerprint, title: &Name) -> SavedBook {
        let mut books = self.books();
        let known = books.iter().position(|book| book.path == path).or_else(|| {
            books
                .iter()
                .position(|book| book.fingerprint == *fingerprint && !book.path.exists())
        });
        match known {
            Some(index) => books.swap_remove(index).found_at(path, fingerprint, title),
            None => SavedBook {
                file: self.unused_book_file(fingerprint),
                path: path.to_path_buf(),
                fingerprint: fingerprint.clone(),
                title: title.clone(),
                place: Place::default(),
                last_read: SystemTime::UNIX_EPOCH,
                progress: Percent::ZERO,
                is_progress_outdated: false,
                marks: Marks::new(),
            },
        }
    }

    fn remove_other_books_at_same_path(&self, book: &SavedBook) {
        for other_book in self
            .books()
            .iter()
            .filter(|other_book| other_book.path == book.path && other_book.file != book.file)
        {
            if let Err(error) = self.remove_book(other_book) {
                eprintln!("lege: a book was not removed from the saved state: {error}");
            }
        }
    }

    pub(crate) fn last_book(&self) -> Option<SavedBook> {
        self.books_most_recent_first().into_iter().next()
    }

    fn newest_time_another_book_was_read(&self, book: &SavedBook) -> Option<SystemTime> {
        self.books()
            .iter()
            .filter(|another_book| another_book.file != book.file)
            .map(|another_book| another_book.last_read)
            .max()
    }

    pub(crate) fn books_most_recent_first(&self) -> Vec<SavedBook> {
        let mut books = self.books();
        books.reverse();
        books.sort_by_key(|book| std::cmp::Reverse(book.last_read));
        books
    }

    pub(crate) fn remove_book(&self, book: &SavedBook) -> io::Result<()> {
        fs::remove_file(&book.file)
    }

    fn write_book(&self, book: &SavedBook) -> io::Result<()> {
        let last_read = book
            .last_read
            .duration_since(SystemTime::UNIX_EPOCH)
            .unwrap_or_default();
        let book_file = BookFile {
            path: book.path.clone(),
            fingerprint: book.fingerprint.0.clone(),
            title: book.title.text.clone(),
            title_text_direction: Some(book.title.text_direction),
            last_read: last_read.as_secs(),
            progress: book.progress,
            place: PlaceInBookFile::of(book.place),
            marks: book
                .marks
                .iter()
                .map(|(letter, place)| {
                    (letter.character().to_string(), PlaceInBookFile::of(*place))
                })
                .collect(),
        };
        replace_in_one_step(&book.file, &to_toml(&book_file)?)
    }

    pub(crate) fn for_all_books(&self) -> ForAllBooks {
        self.written_for_all_books
    }

    fn write_for_all_books(&mut self, for_all_books: ForAllBooks) -> io::Result<()> {
        self.written_for_all_books = for_all_books;
        replace_in_one_step(
            &self.folder.join(FILE_FOR_ALL_BOOKS),
            &to_toml(&for_all_books)?,
        )
    }

    fn books(&self) -> Vec<SavedBook> {
        let Ok(entries) = fs::read_dir(self.folder.join(BOOKS_FOLDER)) else {
            return Vec::new();
        };
        let mut files: Vec<PathBuf> = entries
            .filter_map(|entry| entry.ok().map(|entry| entry.path()))
            .filter(|file| {
                file.extension()
                    .is_some_and(|extension| extension == BOOK_FILE_EXTENSION)
            })
            .collect();
        files.sort();
        files.into_iter().filter_map(read_book).collect()
    }

    fn unused_book_file(&self, fingerprint: &Fingerprint) -> PathBuf {
        let books_folder = self.folder.join(BOOKS_FOLDER);
        let first = books_folder.join(format!("{}.{BOOK_FILE_EXTENSION}", fingerprint.0));
        if !first.exists() {
            return first;
        }
        let mut number = SECOND_FILE_NUMBER;
        loop {
            let file =
                books_folder.join(format!("{}-{number}.{BOOK_FILE_EXTENSION}", fingerprint.0));
            if !file.exists() {
                return file;
            }
            number += 1;
        }
    }
}

fn read_for_all_books(folder: &Path) -> ForAllBooks {
    let read: ForAllBooks = fs::read_to_string(folder.join(FILE_FOR_ALL_BOOKS))
        .ok()
        .and_then(|text| toml::from_str(&text).ok())
        .filter(|read: &ForAllBooks| !read.text_size.0.is_nan())
        .unwrap_or_default();
    ForAllBooks {
        text_size: read
            .text_size
            .max(SMALLEST_TEXT_SIZE)
            .min(LARGEST_TEXT_SIZE),
        ..read
    }
}

fn read_book(file: PathBuf) -> Option<SavedBook> {
    let book_file: BookFile = toml::from_str(&fs::read_to_string(&file).ok()?).ok()?;
    Some(SavedBook {
        file,
        path: book_file.path,
        fingerprint: Fingerprint(book_file.fingerprint),
        title: Name::new(book_file.title, book_file.title_text_direction),
        place: book_file.place.place(),
        last_read: SystemTime::UNIX_EPOCH + Duration::from_secs(book_file.last_read),
        progress: book_file.progress,
        is_progress_outdated: false,
        marks: book_file
            .marks
            .iter()
            .filter_map(|(letter, place)| {
                Some((MarkLetter::only_character_of(letter)?, place.place()))
            })
            .collect(),
    })
}

fn to_toml(value: &impl Serialize) -> io::Result<String> {
    toml::to_string(value).map_err(io::Error::other)
}

fn replace_in_one_step(file: &Path, text: &str) -> io::Result<()> {
    if let Some(folder) = file.parent() {
        fs::create_dir_all(folder)?;
    }
    let mut new_file_name = file.as_os_str().to_os_string();
    new_file_name.push(format!(".new-{}", std::process::id()));
    let new_file = PathBuf::from(new_file_name);
    fs::write(&new_file, text)?;
    fs::rename(&new_file, file)
}

impl Session {
    pub(crate) fn save_after_event(&mut self, cause: Cause) -> Option<Instant> {
        let current = current_values(self.open_book.as_ref(), self.text_size, self.theme);
        self.saved_state.after_event(self.now, cause, &current)
    }

    pub(crate) fn write_saved_state(&mut self) {
        let current = current_values(self.open_book.as_ref(), self.text_size, self.theme);
        self.saved_state.write_now(self.now, &current);
    }
}

fn current_values(open_book: Option<&OpenBook>, text_size: Pixels, theme: Theme) -> Current<'_> {
    Current {
        book: open_book.and_then(OpenBook::to_save),
        for_all_books: ForAllBooks { text_size, theme },
    }
}

#[cfg(test)]
mod tests;
