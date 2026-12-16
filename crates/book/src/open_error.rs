use std::fmt;
use std::fs::File;
use std::io::{self, Read};
use std::path::Path;

use zip::ZipArchive;

const FIRST_BYTES_OF_A_ZIP_FILE: [u8; 4] = *b"PK\x03\x04";
const MIMETYPE_FILE: &str = "mimetype";
const MIMETYPE_OF_AN_EPUB: &str = "application/epub+zip";
const CONTAINER_FILE: &str = "META-INF/container.xml";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OpenFailure {
    NotAnEpub,
    Damaged,
    LockedByDrm,
    FileCannotBeRead,
}

#[derive(Debug)]
pub struct OpenError {
    pub failure: OpenFailure,
    reason: String,
}

impl OpenError {
    pub(crate) fn new(failure: OpenFailure, reason: impl fmt::Display) -> OpenError {
        OpenError {
            failure,
            reason: reason.to_string(),
        }
    }

    pub(crate) fn of_file_that_rbook_refused(path: &Path, reason_of_rbook: String) -> OpenError {
        match failure_of_file(path) {
            Ok(failure) => OpenError::new(failure, reason_of_rbook),
            Err(error) => OpenError::new(OpenFailure::FileCannotBeRead, error),
        }
    }
}

pub(crate) fn file_that_can_be_read(path: &Path) -> Result<(), OpenError> {
    let mut first_byte = [0];
    File::open(path)
        .and_then(|mut file| file.read(&mut first_byte))
        .map(|_| ())
        .map_err(|error| OpenError::new(OpenFailure::FileCannotBeRead, error))
}

fn failure_of_file(path: &Path) -> io::Result<OpenFailure> {
    let mut file = File::open(path)?;
    let mut first_bytes = Vec::new();
    file.by_ref()
        .take(FIRST_BYTES_OF_A_ZIP_FILE.len() as u64)
        .read_to_end(&mut first_bytes)?;
    if first_bytes != FIRST_BYTES_OF_A_ZIP_FILE {
        return Ok(OpenFailure::NotAnEpub);
    }
    let Ok(mut archive) = ZipArchive::new(file) else {
        return Ok(OpenFailure::Damaged);
    };
    let has_container_file = archive.by_name(CONTAINER_FILE).is_ok();
    let mut mimetype = String::new();
    let has_mimetype_of_an_epub = archive
        .by_name(MIMETYPE_FILE)
        .is_ok_and(|mut file| file.read_to_string(&mut mimetype).is_ok())
        && mimetype.trim() == MIMETYPE_OF_AN_EPUB;
    if has_container_file || has_mimetype_of_an_epub {
        Ok(OpenFailure::Damaged)
    } else {
        Ok(OpenFailure::NotAnEpub)
    }
}

impl fmt::Display for OpenError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.reason)
    }
}

impl std::error::Error for OpenError {}
