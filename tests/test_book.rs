use std::fs::{self, File};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

use zip::CompressionMethod;
use zip::ZipWriter;
use zip::write::SimpleFileOptions;

const MIMETYPE_FILE: &str = "mimetype";

static ZIPPED_COUNT: AtomicUsize = AtomicUsize::new(0);

pub fn zipped(name: &str) -> PathBuf {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/books")
        .join(name);
    let target_folder = std::env::temp_dir().join("lege-test-books");
    fs::create_dir_all(&target_folder).unwrap();
    let target = target_folder.join(format!(
        "{name}-{}-{}.epub",
        std::process::id(),
        ZIPPED_COUNT.fetch_add(1, Ordering::Relaxed)
    ));
    let mut archive = ZipWriter::new(File::create(&target).unwrap());
    let stored = SimpleFileOptions::default().compression_method(CompressionMethod::Stored);
    archive.start_file(MIMETYPE_FILE, stored).unwrap();
    archive
        .write_all(&fs::read(folder.join(MIMETYPE_FILE)).unwrap())
        .unwrap();
    add_folder(&mut archive, &folder, &folder);
    archive.finish().unwrap();
    target
}

fn add_folder(archive: &mut ZipWriter<File>, root: &Path, folder: &Path) {
    let mut entries: Vec<PathBuf> = fs::read_dir(folder)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .collect();
    entries.sort();
    for path in entries {
        if path.is_dir() {
            add_folder(archive, root, &path);
            continue;
        }
        let name_in_archive = path.strip_prefix(root).unwrap().to_str().unwrap();
        if name_in_archive == MIMETYPE_FILE {
            continue;
        }
        archive
            .start_file(name_in_archive, SimpleFileOptions::default())
            .unwrap();
        archive.write_all(&fs::read(&path).unwrap()).unwrap();
    }
}
