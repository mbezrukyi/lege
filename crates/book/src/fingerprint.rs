use std::fs::File;
use std::io::{self, Read, Seek, SeekFrom};
use std::path::Path;

const FILE_END_LENGTH: u64 = 64 * 1024;
const FNV_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME: u64 = 0x0000_0100_0000_01b3;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Fingerprint(pub String);

impl Fingerprint {
    pub(crate) fn of(path: &Path) -> io::Result<Fingerprint> {
        let mut file = File::open(path)?;
        let file_length = file.metadata()?.len();
        let file_end_start = file_length.saturating_sub(FILE_END_LENGTH);
        file.seek(SeekFrom::Start(file_end_start))?;
        let mut file_end = Vec::new();
        file.read_to_end(&mut file_end)?;
        let mut hash = FNV_OFFSET_BASIS;
        for byte in file_length.to_le_bytes().iter().chain(&file_end) {
            hash = (hash ^ u64::from(*byte)).wrapping_mul(FNV_PRIME);
        }
        Ok(Fingerprint(format!("{hash:016x}")))
    }
}
