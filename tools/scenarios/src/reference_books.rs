use std::error::Error;
use std::path::{Path, PathBuf};
use std::process::Command;

const DATA_HOME_VARIABLE: &str = "XDG_DATA_HOME";
const HOME_FOLDER_VARIABLE: &str = "HOME";
const DATA_HOME_IN_HOME_FOLDER: &str = ".local/share";
const FOLDER_NAME: &str = "lege-reference-books";
const STANDARD_EBOOKS_SITE: &str = "https://standardebooks.org";
const TOKEN_ADDRESS_START: &str = "url=";
const TOKEN_ADDRESS_END: char = '"';
const EPUB_FIRST_BYTES: &[u8] = b"PK";
const TYPICAL_BOOK_FILE_NAME: &str = "r-m-ballantyne_the-coral-island.epub";
const TYPICAL_BOOK_ADDRESS: &str =
    "/ebooks/r-m-ballantyne/the-coral-island/downloads/r-m-ballantyne_the-coral-island.epub";
const LARGE_BOOK_FILE_NAME: &str =
    "edward-gibbon_the-history-of-the-decline-and-fall-of-the-roman-empire.epub";
const LARGE_BOOK_ADDRESS: &str = "/ebooks/edward-gibbon/the-history-of-the-decline-and-fall-of-the-roman-empire/downloads/edward-gibbon_the-history-of-the-decline-and-fall-of-the-roman-empire.epub";

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum BookSize {
    Typical,
    Large,
}

impl BookSize {
    pub fn name(self) -> &'static str {
        match self {
            BookSize::Typical => "typical",
            BookSize::Large => "large",
        }
    }

    pub fn named(name: &str) -> Option<BookSize> {
        [BookSize::Typical, BookSize::Large]
            .into_iter()
            .find(|size| size.name() == name)
    }
}

#[derive(Debug, Clone)]
pub struct ReferenceBook {
    pub size: BookSize,
    pub path: PathBuf,
}

fn folder() -> Result<PathBuf, Box<dyn Error>> {
    let data_home = std::env::var_os(DATA_HOME_VARIABLE)
        .map(PathBuf::from)
        .filter(|data_home| data_home.is_absolute())
        .or_else(|| {
            let home_folder = PathBuf::from(std::env::var_os(HOME_FOLDER_VARIABLE)?);
            Some(home_folder.join(DATA_HOME_IN_HOME_FOLDER))
        })
        .ok_or("there is no folder for the reference books, since HOME is not set")?;
    Ok(data_home.join(FOLDER_NAME))
}

fn fetched(address: &str) -> Result<Vec<u8>, Box<dyn Error>> {
    let output = Command::new("curl")
        .args(["--silent", "--show-error", "--fail", "--location", address])
        .output()?;
    if !output.status.success() {
        return Err(format!(
            "{address} was not downloaded: {}",
            String::from_utf8_lossy(&output.stderr).trim()
        )
        .into());
    }
    Ok(output.stdout)
}

fn download(address_on_site: &str, file: &Path) -> Result<(), Box<dyn Error>> {
    eprintln!("downloading {}", file.display());
    let page = fetched(&format!("{STANDARD_EBOOKS_SITE}{address_on_site}"))?;
    let page = String::from_utf8_lossy(&page);
    let token_address = page
        .split_once(TOKEN_ADDRESS_START)
        .and_then(|(_, rest)| rest.split(TOKEN_ADDRESS_END).next())
        .ok_or("the page of Standard Ebooks holds no address with a download token")?;
    let book = fetched(&format!("{STANDARD_EBOOKS_SITE}{token_address}"))?;
    if !book.starts_with(EPUB_FIRST_BYTES) {
        return Err(format!("{address_on_site} gave no EPUB file").into());
    }
    std::fs::write(file, book)?;
    Ok(())
}

pub fn all() -> Result<Vec<ReferenceBook>, Box<dyn Error>> {
    let folder = folder()?;
    std::fs::create_dir_all(&folder)?;
    let books = [
        (
            BookSize::Typical,
            TYPICAL_BOOK_FILE_NAME,
            TYPICAL_BOOK_ADDRESS,
        ),
        (BookSize::Large, LARGE_BOOK_FILE_NAME, LARGE_BOOK_ADDRESS),
    ];
    books
        .into_iter()
        .map(|(size, file, address_on_site)| {
            let path = folder.join(file);
            if !path.exists() {
                download(address_on_site, &path)?;
            }
            Ok(ReferenceBook { size, path })
        })
        .collect()
}
