use std::fmt;
use std::fs::File;
use std::io::{self, Read};
use std::path::Path;

use zip::ZipArchive;

const ZIP_FIRST_BYTES: [u8; 4] = *b"PK\x03\x04";
const MIMETYPE_FILE: &str = "mimetype";
const EPUB_MIMETYPE: &str = "application/epub+zip";
const CONTAINER_FILE: &str = "META-INF/container.xml";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Failure {
    NotEpub,
    Damaged,
    LockedByDrm,
    FileCannotBeRead,
}

#[derive(Debug)]
pub struct OpenError {
    pub failure: Failure,
    reason: String,
}

impl OpenError {
    pub(crate) fn new(failure: Failure, reason: impl fmt::Display) -> OpenError {
        OpenError {
            failure,
            reason: reason.to_string(),
        }
    }

    pub(crate) fn for_refused_file(path: &Path, rbook_reason: String) -> OpenError {
        match failure_of(path) {
            Ok(failure) => OpenError::new(failure, rbook_reason),
            Err(error) => OpenError::new(Failure::FileCannotBeRead, error),
        }
    }
}

pub(crate) fn check_readable(path: &Path) -> Result<(), OpenError> {
    let mut first_byte = [0];
    File::open(path)
        .and_then(|mut file| file.read(&mut first_byte))
        .map(|_| ())
        .map_err(|error| OpenError::new(Failure::FileCannotBeRead, error))
}

fn failure_of(path: &Path) -> io::Result<Failure> {
    let mut file = File::open(path)?;
    let mut first_bytes = Vec::new();
    file.by_ref()
        .take(ZIP_FIRST_BYTES.len() as u64)
        .read_to_end(&mut first_bytes)?;
    if first_bytes != ZIP_FIRST_BYTES {
        return Ok(Failure::NotEpub);
    }
    let Ok(mut archive) = ZipArchive::new(file) else {
        return Ok(Failure::Damaged);
    };
    let has_container_file = archive.by_name(CONTAINER_FILE).is_ok();
    let mut mimetype = String::new();
    let has_epub_mimetype = archive
        .by_name(MIMETYPE_FILE)
        .is_ok_and(|mut file| file.read_to_string(&mut mimetype).is_ok())
        && mimetype.trim() == EPUB_MIMETYPE;
    if has_container_file || has_epub_mimetype {
        Ok(Failure::Damaged)
    } else {
        Ok(Failure::NotEpub)
    }
}

impl fmt::Display for OpenError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.reason)
    }
}

impl std::error::Error for OpenError {}
