use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};

static FOLDER_COUNT: AtomicUsize = AtomicUsize::new(0);

pub fn empty() -> PathBuf {
    let folder = std::env::temp_dir().join("lege-test-folders").join(format!(
        "{}-{}",
        std::process::id(),
        FOLDER_COUNT.fetch_add(1, Ordering::Relaxed)
    ));
    fs::remove_dir_all(&folder).ok();
    fs::create_dir_all(&folder).unwrap();
    folder
}
