use std::collections::BTreeMap;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use book::Fingerprint;
use content::{ChapterIndex, CharacterCount, Place};
use serde::{Deserialize, Serialize};

use crate::mark::{MarkLetter, Marks};
use crate::{DEFAULT_TEXT_SIZE, Theme};

const BOOKS_FOLDER: &str = "books";
const FILE_FOR_ALL_BOOKS: &str = "all-books.toml";
const EXTENSION_OF_A_BOOK_FILE: &str = "toml";
const FIRST_NUMBER_OF_A_SECOND_FILE_NAME: usize = 2;

pub(crate) struct SavedState {
    folder: PathBuf,
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct SavedBook {
    file: PathBuf,
    pub(crate) path: PathBuf,
    pub(crate) fingerprint: Fingerprint,
    pub(crate) title: String,
    pub(crate) place: Place,
    pub(crate) last_read: SystemTime,
    pub(crate) progress_in_percent: usize,
    pub(crate) marks: Marks,
}

impl SavedBook {
    pub(crate) fn is_moved(&self) -> bool {
        !self.path.exists()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct ForAllBooks {
    pub(crate) text_size: f32,
    pub(crate) theme: Theme,
}

#[derive(Serialize, Deserialize)]
struct BookFile {
    path: PathBuf,
    fingerprint: String,
    title: String,
    last_read: u64,
    #[serde(default)]
    progress: usize,
    place: PlaceInBookFile,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    marks: BTreeMap<String, PlaceInBookFile>,
}

#[derive(Serialize, Deserialize)]
struct PlaceInBookFile {
    chapter: usize,
    characters: usize,
}

impl PlaceInBookFile {
    fn of(place: Place) -> PlaceInBookFile {
        PlaceInBookFile {
            chapter: place.chapter.0,
            characters: place.characters_from_chapter_start.0,
        }
    }

    fn place(&self) -> Place {
        Place {
            chapter: ChapterIndex(self.chapter),
            characters_from_chapter_start: CharacterCount(self.characters),
        }
    }
}

impl Default for ForAllBooks {
    fn default() -> ForAllBooks {
        ForAllBooks {
            text_size: DEFAULT_TEXT_SIZE.0,
            theme: Theme::default(),
        }
    }
}

impl SavedState {
    pub(crate) fn in_folder(folder: &Path) -> SavedState {
        SavedState {
            folder: folder.to_path_buf(),
        }
    }

    pub(crate) fn book(&self, path: &Path, fingerprint: &Fingerprint, title: &str) -> SavedBook {
        let mut books = self.books();
        let known = books.iter().position(|book| book.path == path).or_else(|| {
            books
                .iter()
                .position(|book| book.fingerprint == *fingerprint && !book.path.exists())
        });
        let mut book = match known {
            Some(index) => books.swap_remove(index),
            None => SavedBook {
                file: self.unused_book_file(fingerprint),
                path: path.to_path_buf(),
                fingerprint: fingerprint.clone(),
                title: title.to_string(),
                place: Place::default(),
                last_read: SystemTime::UNIX_EPOCH,
                progress_in_percent: 0,
                marks: Marks::new(),
            },
        };
        book.path = path.to_path_buf();
        book.fingerprint = fingerprint.clone();
        book.title = title.to_string();
        book
    }

    pub(crate) fn book_taking_the_place_of(
        &self,
        moved_book: SavedBook,
        path: &Path,
        fingerprint: &Fingerprint,
        title: &str,
    ) -> SavedBook {
        for book_of_the_same_file in self
            .books()
            .iter()
            .filter(|book| book.path == path && book.file != moved_book.file)
        {
            if let Err(error) = self.remove_book(book_of_the_same_file) {
                eprintln!("lege: a book was not removed from the saved state: {error}");
            }
        }
        SavedBook {
            path: path.to_path_buf(),
            fingerprint: fingerprint.clone(),
            title: title.to_string(),
            ..moved_book
        }
    }

    pub(crate) fn holds(&self, book: &SavedBook) -> bool {
        book.file.exists()
    }

    pub(crate) fn last_book(&self) -> Option<SavedBook> {
        self.books_most_recent_first().into_iter().next()
    }

    pub(crate) fn newest_time_another_book_was_read(&self, book: &SavedBook) -> Option<SystemTime> {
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

    pub(crate) fn write_book(&self, book: &SavedBook) -> io::Result<()> {
        let last_read = book
            .last_read
            .duration_since(SystemTime::UNIX_EPOCH)
            .unwrap_or_default();
        let book_file = BookFile {
            path: book.path.clone(),
            fingerprint: book.fingerprint.0.clone(),
            title: book.title.clone(),
            last_read: last_read.as_secs(),
            progress: book.progress_in_percent,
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
        fs::read_to_string(self.folder.join(FILE_FOR_ALL_BOOKS))
            .ok()
            .and_then(|text| toml::from_str(&text).ok())
            .unwrap_or_default()
    }

    pub(crate) fn write_for_all_books(&self, for_all_books: &ForAllBooks) -> io::Result<()> {
        replace_in_one_step(
            &self.folder.join(FILE_FOR_ALL_BOOKS),
            &to_toml(for_all_books)?,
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
                    .is_some_and(|extension| extension == EXTENSION_OF_A_BOOK_FILE)
            })
            .collect();
        files.sort();
        files.into_iter().filter_map(read_book).collect()
    }

    fn unused_book_file(&self, fingerprint: &Fingerprint) -> PathBuf {
        let books_folder = self.folder.join(BOOKS_FOLDER);
        let first = books_folder.join(format!("{}.{EXTENSION_OF_A_BOOK_FILE}", fingerprint.0));
        if !first.exists() {
            return first;
        }
        let mut number = FIRST_NUMBER_OF_A_SECOND_FILE_NAME;
        loop {
            let file = books_folder.join(format!(
                "{}-{number}.{EXTENSION_OF_A_BOOK_FILE}",
                fingerprint.0
            ));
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
        title: book_file.title,
        place: book_file.place.place(),
        last_read: SystemTime::UNIX_EPOCH + Duration::from_secs(book_file.last_read),
        progress_in_percent: book_file.progress,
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
    let mut name_of_new_file = file.as_os_str().to_os_string();
    name_of_new_file.push(format!(".new-{}", std::process::id()));
    let new_file = PathBuf::from(name_of_new_file);
    fs::write(&new_file, text)?;
    fs::rename(&new_file, file)
}

#[cfg(test)]
mod tests;
