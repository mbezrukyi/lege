use std::fs::File;
use std::io::{self, Read, Seek, SeekFrom};
use std::path::Path;

const BYTES_READ_FROM_THE_END_OF_THE_FILE: u64 = 64 * 1024;
const FNV_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME: u64 = 0x0000_0100_0000_01b3;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Fingerprint(pub String);

impl Fingerprint {
    pub(crate) fn of_file(path: &Path) -> io::Result<Fingerprint> {
        let mut file = File::open(path)?;
        let length = file.metadata()?.len();
        let start_of_the_end = length.saturating_sub(BYTES_READ_FROM_THE_END_OF_THE_FILE);
        file.seek(SeekFrom::Start(start_of_the_end))?;
        let mut end_of_the_file = Vec::new();
        file.read_to_end(&mut end_of_the_file)?;
        let mut hash = FNV_OFFSET_BASIS;
        for byte in length.to_le_bytes().iter().chain(&end_of_the_file) {
            hash = (hash ^ u64::from(*byte)).wrapping_mul(FNV_PRIME);
        }
        Ok(Fingerprint(format!("{hash:016x}")))
    }
}
