use std::collections::BTreeMap;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use book::Fingerprint;
use content::{ChapterIndex, CharacterCount, Name, Place, TextDirection};
use serde::{Deserialize, Serialize};

use crate::mark::{MarkLetter, Marks};
use crate::open_book::OpenBook;
use crate::percent::Percent;
use crate::replaced_file::replace_in_one_step;
use crate::{Session, Time};

const BOOKS_FOLDER: &str = "books";
const BOOK_FILE_EXTENSION: &str = "toml";
const SECOND_FILE_NUMBER: usize = 2;
const LAST_READ_STEP: Duration = Duration::from_secs(1);

pub(crate) struct SavedState {
    folder: PathBuf,
    written_book: Option<WrittenBook>,
}

#[derive(Clone)]
struct WrittenBook {
    book: SavedBook,
    newest_time_another_book_was_read: Option<SystemTime>,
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

impl SavedState {
    pub(crate) fn in_folder(folder: &Path) -> SavedState {
        SavedState {
            folder: folder.to_path_buf(),
            written_book: None,
        }
    }

    pub(crate) fn write_now(&mut self, now: Time, current: &CurrentBook) {
        if let Err(error) = self.write_current_book(now, current) {
            eprintln!("lege: the saved state was not written: {error}");
        }
    }

    pub(crate) fn is_unsaved(&self, current: &CurrentBook) -> bool {
        let written = self
            .written(current.found)
            .map_or(current.found, |written| &written.book);
        written.place != current.place || written.marks != *current.marks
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

impl Session {
    pub(crate) fn is_saved_state_unsaved(&self) -> bool {
        self.open_book
            .as_ref()
            .and_then(OpenBook::to_save)
            .is_some_and(|current| self.saved_state.is_unsaved(&current))
    }

    pub(crate) fn write_saved_state(&mut self) {
        if let Some(current) = self.open_book.as_ref().and_then(OpenBook::to_save) {
            self.saved_state.write_now(self.now, &current);
        }
    }
}

#[cfg(test)]
mod tests;
