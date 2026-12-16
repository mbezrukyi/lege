use std::fs;
use std::path::{Path, PathBuf};

use crate::narrowed_rows::{IndexInTheWholeList, NarrowedRows, Narrowing};
use crate::saved_state::SavedBook;

const EXTENSION_OF_A_BOOK: &str = "epub";
const START_OF_A_HIDDEN_NAME: char = '.';
const VARIABLE_OF_THE_HOME_FOLDER: &str = "HOME";
const SIGN_OF_THE_HOME_FOLDER: &str = "~";
const ROOT_FOLDER: &str = "/";

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum KindOfFile {
    Folder,
    Book,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FilePickerBox<'a> {
    pub folder: &'a str,
    pub narrowing: Option<Narrowing<'a>>,
    pub shown_rows: Vec<FileRow<'a>>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FileRow<'a> {
    pub name: &'a str,
    pub kind: KindOfFile,
    pub is_selected: bool,
}

struct ListedFile {
    name: String,
    kind: KindOfFile,
}

pub(crate) struct ChosenFile {
    pub(crate) path: PathBuf,
    pub(crate) kind: KindOfFile,
}

pub(crate) struct FilePicker {
    folder: PathBuf,
    folder_as_shown: String,
    files: Vec<ListedFile>,
    pub(crate) rows: NarrowedRows,
    pub(crate) moved_book_to_point_to: Option<SavedBook>,
}

fn kind_of(path: &Path) -> Option<KindOfFile> {
    let metadata = fs::metadata(path).ok()?;
    if metadata.is_dir() {
        return Some(KindOfFile::Folder);
    }
    path.extension()
        .is_some_and(|extension| extension.eq_ignore_ascii_case(EXTENSION_OF_A_BOOK))
        .then_some(KindOfFile::Book)
}

fn folders_and_books_in(folder: &Path) -> Vec<ListedFile> {
    let Ok(entries) = fs::read_dir(folder) else {
        return Vec::new();
    };
    let mut files: Vec<ListedFile> = entries
        .filter_map(|entry| {
            let entry = entry.ok()?;
            let name = entry.file_name().to_str()?.to_string();
            if name.starts_with(START_OF_A_HIDDEN_NAME) {
                return None;
            }
            Some(ListedFile {
                kind: kind_of(&entry.path())?,
                name,
            })
        })
        .collect();
    files.sort_by_cached_key(|file| (file.kind, file.name.to_lowercase(), file.name.clone()));
    files
}

fn as_shown(folder: &Path) -> String {
    let inside_the_home_folder = std::env::var_os(VARIABLE_OF_THE_HOME_FOLDER)
        .and_then(|home_folder| folder.strip_prefix(home_folder).ok());
    match inside_the_home_folder {
        Some(inside) if inside.as_os_str().is_empty() => SIGN_OF_THE_HOME_FOLDER.to_string(),
        Some(inside) => format!("{SIGN_OF_THE_HOME_FOLDER}/{}", inside.display()),
        None => folder.display().to_string(),
    }
}

pub(crate) fn folder_to_start_in(path_of_the_open_book: Option<&Path>) -> PathBuf {
    path_of_the_open_book
        .and_then(Path::parent)
        .map(Path::to_path_buf)
        .or_else(|| std::env::current_dir().ok())
        .unwrap_or_else(|| PathBuf::from(ROOT_FOLDER))
}

impl FilePicker {
    pub(crate) fn in_folder(folder: &Path, rows_that_fit_in_the_box: usize) -> FilePicker {
        let folder = fs::canonicalize(folder).unwrap_or_else(|_| folder.to_path_buf());
        let files = folders_and_books_in(&folder);
        let names = files.iter().map(|file| file.name.clone()).collect();
        FilePicker {
            folder_as_shown: as_shown(&folder),
            folder,
            files,
            rows: NarrowedRows::of(names, IndexInTheWholeList(0), rows_that_fit_in_the_box),
            moved_book_to_point_to: None,
        }
    }

    pub(crate) fn for_the_moved_book(
        moved_book: SavedBook,
        rows_that_fit_in_the_box: usize,
    ) -> FilePicker {
        let nearest_folder_that_exists = moved_book
            .path
            .ancestors()
            .skip(1)
            .find(|folder| folder.is_dir())
            .unwrap_or(Path::new(ROOT_FOLDER));
        let file_picker =
            FilePicker::in_folder(nearest_folder_that_exists, rows_that_fit_in_the_box);
        FilePicker {
            moved_book_to_point_to: Some(moved_book),
            ..file_picker
        }
    }

    fn show_folder(
        &mut self,
        folder: &Path,
        name_to_select: Option<&str>,
        rows_that_fit_in_the_box: usize,
    ) {
        let moved_book_to_point_to = self.moved_book_to_point_to.take();
        *self = FilePicker::in_folder(folder, rows_that_fit_in_the_box);
        self.moved_book_to_point_to = moved_book_to_point_to;
        let file_to_select = name_to_select.and_then(|name_to_select| {
            self.files
                .iter()
                .position(|file| file.name == name_to_select)
        });
        if let Some(file_to_select) = file_to_select {
            let names = self.files.iter().map(|file| file.name.clone()).collect();
            self.rows = NarrowedRows::of(
                names,
                IndexInTheWholeList(file_to_select),
                rows_that_fit_in_the_box,
            );
        }
    }

    pub(crate) fn go_into(&mut self, folder: &Path, rows_that_fit_in_the_box: usize) {
        self.show_folder(folder, None, rows_that_fit_in_the_box);
    }

    pub(crate) fn go_up_a_folder(&mut self, rows_that_fit_in_the_box: usize) {
        let folder_left = self.folder.clone();
        let Some(folder_above) = folder_left.parent() else {
            return;
        };
        let name_of_the_folder_left = folder_left.file_name().and_then(|name| name.to_str());
        self.show_folder(
            folder_above,
            name_of_the_folder_left,
            rows_that_fit_in_the_box,
        );
    }

    pub(crate) fn selected(&self) -> Option<ChosenFile> {
        let IndexInTheWholeList(selected) = self.rows.selected()?;
        let file = self.files.get(selected)?;
        Some(ChosenFile {
            path: self.folder.join(&file.name),
            kind: file.kind,
        })
    }

    pub(crate) fn shown(&self, rows_that_fit_in_the_box: usize) -> FilePickerBox<'_> {
        FilePickerBox {
            folder: &self.folder_as_shown,
            narrowing: self.rows.narrowing(),
            shown_rows: self
                .rows
                .shown(rows_that_fit_in_the_box)
                .filter_map(|row| {
                    let file = self.files.get(row.index.0)?;
                    Some(FileRow {
                        name: &file.name,
                        kind: file.kind,
                        is_selected: row.is_selected,
                    })
                })
                .collect(),
        }
    }
}
