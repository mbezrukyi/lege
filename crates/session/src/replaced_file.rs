use std::fs;
use std::io;
use std::path::{Path, PathBuf};

pub(crate) fn replace_in_one_step(file: &Path, text: &str) -> io::Result<()> {
    if let Some(folder) = file.parent() {
        fs::create_dir_all(folder)?;
    }
    let mut new_file_name = file.as_os_str().to_os_string();
    new_file_name.push(format!(".new-{}", std::process::id()));
    let new_file = PathBuf::from(new_file_name);
    fs::write(&new_file, text)?;
    if let Ok(old_file) = fs::metadata(file) {
        fs::set_permissions(&new_file, old_file.permissions())?;
    }
    fs::rename(&new_file, file)
}
