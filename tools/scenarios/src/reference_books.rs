use std::error::Error;
use std::path::{Path, PathBuf};
use std::process::Command;

const VARIABLE_OF_THE_DATA_HOME: &str = "XDG_DATA_HOME";
const VARIABLE_OF_THE_HOME_FOLDER: &str = "HOME";
const DATA_HOME_INSIDE_THE_HOME_FOLDER: &str = ".local/share";
const NAME_OF_THE_FOLDER_OF_REFERENCE_BOOKS: &str = "lege-reference-books";
const SITE_OF_STANDARD_EBOOKS: &str = "https://standardebooks.org";
const START_OF_THE_ADDRESS_WITH_THE_DOWNLOAD_TOKEN: &str = "url=";
const END_OF_THE_ADDRESS_WITH_THE_DOWNLOAD_TOKEN: char = '"';
const FIRST_BYTES_OF_AN_EPUB: &[u8] = b"PK";
const FILE_OF_THE_TYPICAL_BOOK: &str = "r-m-ballantyne_the-coral-island.epub";
const ADDRESS_OF_THE_TYPICAL_BOOK: &str =
    "/ebooks/r-m-ballantyne/the-coral-island/downloads/r-m-ballantyne_the-coral-island.epub";
const FILE_OF_THE_LARGE_BOOK: &str =
    "edward-gibbon_the-history-of-the-decline-and-fall-of-the-roman-empire.epub";
const ADDRESS_OF_THE_LARGE_BOOK: &str = "/ebooks/edward-gibbon/the-history-of-the-decline-and-fall-of-the-roman-empire/downloads/edward-gibbon_the-history-of-the-decline-and-fall-of-the-roman-empire.epub";

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SizeOfBook {
    Typical,
    Large,
}

impl SizeOfBook {
    pub fn name(self) -> &'static str {
        match self {
            SizeOfBook::Typical => "typical",
            SizeOfBook::Large => "large",
        }
    }

    pub fn named(name: &str) -> Option<SizeOfBook> {
        [SizeOfBook::Typical, SizeOfBook::Large]
            .into_iter()
            .find(|size| size.name() == name)
    }
}

#[derive(Debug, Clone)]
pub struct ReferenceBook {
    pub size: SizeOfBook,
    pub path: PathBuf,
}

fn folder_of_reference_books() -> Result<PathBuf, Box<dyn Error>> {
    let data_home = std::env::var_os(VARIABLE_OF_THE_DATA_HOME)
        .map(PathBuf::from)
        .filter(|data_home| data_home.is_absolute())
        .or_else(|| {
            let home_folder = PathBuf::from(std::env::var_os(VARIABLE_OF_THE_HOME_FOLDER)?);
            Some(home_folder.join(DATA_HOME_INSIDE_THE_HOME_FOLDER))
        })
        .ok_or("there is no folder for the reference books, since HOME is not set")?;
    Ok(data_home.join(NAME_OF_THE_FOLDER_OF_REFERENCE_BOOKS))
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

fn download(address_on_the_site: &str, file: &Path) -> Result<(), Box<dyn Error>> {
    eprintln!("downloading {}", file.display());
    let page = fetched(&format!("{SITE_OF_STANDARD_EBOOKS}{address_on_the_site}"))?;
    let page = String::from_utf8_lossy(&page);
    let address_with_the_download_token = page
        .split_once(START_OF_THE_ADDRESS_WITH_THE_DOWNLOAD_TOKEN)
        .and_then(|(_, rest)| {
            rest.split(END_OF_THE_ADDRESS_WITH_THE_DOWNLOAD_TOKEN)
                .next()
        })
        .ok_or("the page of Standard Ebooks holds no address with a download token")?;
    let book = fetched(&format!(
        "{SITE_OF_STANDARD_EBOOKS}{address_with_the_download_token}"
    ))?;
    if !book.starts_with(FIRST_BYTES_OF_AN_EPUB) {
        return Err(format!("{address_on_the_site} gave no EPUB file").into());
    }
    std::fs::write(file, book)?;
    Ok(())
}

pub fn reference_books() -> Result<Vec<ReferenceBook>, Box<dyn Error>> {
    let folder = folder_of_reference_books()?;
    std::fs::create_dir_all(&folder)?;
    let books = [
        (
            SizeOfBook::Typical,
            FILE_OF_THE_TYPICAL_BOOK,
            ADDRESS_OF_THE_TYPICAL_BOOK,
        ),
        (
            SizeOfBook::Large,
            FILE_OF_THE_LARGE_BOOK,
            ADDRESS_OF_THE_LARGE_BOOK,
        ),
    ];
    books
        .into_iter()
        .map(|(size, file, address_on_the_site)| {
            let path = folder.join(file);
            if !path.exists() {
                download(address_on_the_site, &path)?;
            }
            Ok(ReferenceBook { size, path })
        })
        .collect()
}
