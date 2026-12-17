use std::fs;
use std::path::{Path, PathBuf};

use crate::narrowed_rows::{NarrowedRows, Narrowing, WholeListIndex};
use crate::saved_state::SavedBook;

const BOOK_EXTENSION: &str = "epub";
const HIDDEN_NAME_PREFIX: char = '.';
const HOME_FOLDER_VARIABLE: &str = "HOME";
const HOME_FOLDER_SIGN: &str = "~";
const ROOT_FOLDER: &str = "/";

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum FileKind {
    Folder,
    Book,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct View {
    pub folder: String,
    pub narrowing: Option<Narrowing>,
    pub shown_rows: Vec<Row>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Row {
    pub name: String,
    pub kind: FileKind,
    pub is_selected: bool,
}

struct ListedFile {
    name: String,
    kind: FileKind,
}

pub(crate) struct ChosenFile {
    pub(crate) path: PathBuf,
    pub(crate) kind: FileKind,
}

pub(crate) struct FilePicker {
    folder: PathBuf,
    folder_as_shown: String,
    files: Vec<ListedFile>,
    pub(crate) rows: NarrowedRows,
    pub(crate) moved_book_to_point_to: Option<SavedBook>,
}

fn kind_of(path: &Path) -> Option<FileKind> {
    let metadata = fs::metadata(path).ok()?;
    if metadata.is_dir() {
        return Some(FileKind::Folder);
    }
    path.extension()
        .is_some_and(|extension| extension.eq_ignore_ascii_case(BOOK_EXTENSION))
        .then_some(FileKind::Book)
}

fn folders_and_books_in(folder: &Path) -> Vec<ListedFile> {
    let Ok(entries) = fs::read_dir(folder) else {
        return Vec::new();
    };
    let mut files: Vec<ListedFile> = entries
        .filter_map(|entry| {
            let entry = entry.ok()?;
            let name = entry.file_name().to_str()?.to_string();
            if name.starts_with(HIDDEN_NAME_PREFIX) {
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
    let inside_home_folder = std::env::var_os(HOME_FOLDER_VARIABLE)
        .and_then(|home_folder| folder.strip_prefix(home_folder).ok());
    match inside_home_folder {
        Some(inside) if inside.as_os_str().is_empty() => HOME_FOLDER_SIGN.to_string(),
        Some(inside) => format!("{HOME_FOLDER_SIGN}/{}", inside.display()),
        None => folder.display().to_string(),
    }
}

pub(crate) fn folder_to_start_in(open_book_path: Option<&Path>) -> PathBuf {
    open_book_path
        .and_then(Path::parent)
        .map(Path::to_path_buf)
        .or_else(|| std::env::current_dir().ok())
        .unwrap_or_else(|| PathBuf::from(ROOT_FOLDER))
}

impl FilePicker {
    pub(crate) fn in_folder(folder: &Path, rows_that_fit: usize) -> FilePicker {
        let folder = fs::canonicalize(folder).unwrap_or_else(|_| folder.to_path_buf());
        let files = folders_and_books_in(&folder);
        let names = files.iter().map(|file| file.name.clone()).collect();
        FilePicker {
            folder_as_shown: as_shown(&folder),
            folder,
            files,
            rows: NarrowedRows::of(names, WholeListIndex(0), rows_that_fit),
            moved_book_to_point_to: None,
        }
    }

    pub(crate) fn for_moved_book(moved_book: SavedBook, rows_that_fit: usize) -> FilePicker {
        let nearest_folder_that_exists = moved_book
            .path
            .ancestors()
            .skip(1)
            .find(|folder| folder.is_dir())
            .unwrap_or(Path::new(ROOT_FOLDER));
        let file_picker = FilePicker::in_folder(nearest_folder_that_exists, rows_that_fit);
        FilePicker {
            moved_book_to_point_to: Some(moved_book),
            ..file_picker
        }
    }

    fn show_folder(&mut self, folder: &Path, name_to_select: Option<&str>, rows_that_fit: usize) {
        let moved_book_to_point_to = self.moved_book_to_point_to.take();
        *self = FilePicker::in_folder(folder, rows_that_fit);
        self.moved_book_to_point_to = moved_book_to_point_to;
        let file_to_select = name_to_select.and_then(|name_to_select| {
            self.files
                .iter()
                .position(|file| file.name == name_to_select)
        });
        if let Some(file_to_select) = file_to_select {
            let names = self.files.iter().map(|file| file.name.clone()).collect();
            self.rows = NarrowedRows::of(names, WholeListIndex(file_to_select), rows_that_fit);
        }
    }

    pub(crate) fn go_into(&mut self, folder: &Path, rows_that_fit: usize) {
        self.show_folder(folder, None, rows_that_fit);
    }

    pub(crate) fn go_up_folder(&mut self, rows_that_fit: usize) {
        let previous_folder = self.folder.clone();
        let Some(folder_above) = previous_folder.parent() else {
            return;
        };
        let previous_folder_name = previous_folder.file_name().and_then(|name| name.to_str());
        self.show_folder(folder_above, previous_folder_name, rows_that_fit);
    }

    pub(crate) fn selected(&self) -> Option<ChosenFile> {
        let WholeListIndex(selected) = self.rows.selected()?;
        let file = self.files.get(selected)?;
        Some(ChosenFile {
            path: self.folder.join(&file.name),
            kind: file.kind,
        })
    }

    pub(crate) fn view(&self, rows_that_fit: usize) -> View {
        View {
            folder: self.folder_as_shown.clone(),
            narrowing: self.rows.narrowing(),
            shown_rows: self
                .rows
                .shown(rows_that_fit)
                .filter_map(|row| {
                    let file = self.files.get(row.index.0)?;
                    Some(Row {
                        name: file.name.clone(),
                        kind: file.kind,
                        is_selected: row.is_selected,
                    })
                })
                .collect(),
        }
    }
}
