use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;

use layout::Pixels;

use super::{Settings, save_changes};
use crate::test_session::test_folder;

const CONFIG_FILE: &str = "config.toml";

fn with_text_size(text_size: f32) -> Settings {
    Settings {
        text_size: Pixels(text_size),
        ..Settings::default()
    }
}

fn text_after_change(text: &str, text_size: f32) -> String {
    let folder = test_folder::empty();
    fs::write(folder.join(CONFIG_FILE), text).unwrap();
    save_changes(&folder, &Settings::default(), &with_text_size(text_size)).unwrap();
    text_in(&folder)
}

fn text_in(folder: &Path) -> String {
    fs::read_to_string(folder.join(CONFIG_FILE)).unwrap()
}

#[test]
fn new_text_size_adds_only_its_line_to_file_with_comments_and_unknown_entry() {
    let settings_before_colours =
        "# my settings\ncolumn_width = 50 # narrow\ncolour_of_sky = \"blue\"\n";
    let colours = "\n# my colours\n[theme.dark]\nground = \"#102030\" # night\n";
    assert_eq!(
        text_after_change(&format!("{settings_before_colours}{colours}"), 20.0),
        format!("{settings_before_colours}text_size = 20\n{colours}")
    );
}

#[test]
fn new_text_size_takes_place_of_old_one_and_keeps_its_comments() {
    assert_eq!(
        text_after_change(
            "# for my eyes\ntext_size  =   24   # large\ncolumn_width = 50\n",
            20.0
        ),
        "# for my eyes\ntext_size  =   20   # large\ncolumn_width = 50\n"
    );
}

#[test]
fn new_text_size_is_read_back_from_every_kind_of_file() {
    for (text, changed) in [
        ("", "text_size = 20\n"),
        (
            "# column_width = 50\n",
            "# column_width = 50\ntext_size = 20\n",
        ),
        ("# no line end", "# no line end\ntext_size = 20\n"),
        ("column_width = 50", "column_width = 50\ntext_size = 20\n"),
        (
            "column_width = 50\n# the end\n",
            "column_width = 50\ntext_size = 20\n# the end\n",
        ),
        ("text_size = \"large\"\n", "text_size = 20\n"),
        (
            "[theme.dark]\nground = \"#102030\"\n",
            "text_size = 20\n[theme.dark]\nground = \"#102030\"\n",
        ),
        (
            "theme.dark.ground = \"#102030\"\n",
            "text_size = 20\ntheme.dark.ground = \"#102030\"\n",
        ),
        ("'text_size' = 24", "'text_size' = 20"),
    ] {
        assert_eq!(text_after_change(text, 20.0), changed, "{text}");
    }
    assert_eq!(text_after_change("", 18.5), "text_size = 18.5\n");
}

#[test]
fn file_that_is_not_toml_is_not_touched() {
    let broken = "column_width = 50\nreading_font = \"Inter\n";
    let folder = test_folder::empty();
    fs::write(folder.join(CONFIG_FILE), broken).unwrap();
    let mistake = save_changes(&folder, &Settings::default(), &with_text_size(20.0)).unwrap_err();
    assert_eq!(
        mistake.to_string(),
        "config.toml line 2: the file is not valid TOML"
    );
    assert_eq!(text_in(&folder), broken);
}

#[test]
fn link_to_config_file_stays_and_its_file_changes() {
    let folder = test_folder::empty();
    let real_file = test_folder::empty().join("settings.toml");
    fs::write(&real_file, "column_width = 50\n").unwrap();
    let link = folder.join(CONFIG_FILE);
    std::os::unix::fs::symlink(&real_file, &link).unwrap();
    save_changes(&folder, &Settings::default(), &with_text_size(20.0)).unwrap();
    assert!(link.is_symlink());
    assert_eq!(
        fs::read_to_string(&real_file).unwrap(),
        "column_width = 50\ntext_size = 20\n"
    );
}

#[test]
fn unchanged_settings_write_no_file() {
    let folder = test_folder::empty();
    save_changes(&folder, &Settings::default(), &Settings::default()).unwrap();
    assert!(!folder.join(CONFIG_FILE).exists());
}

#[test]
fn wrong_value_of_another_entry_stops_no_save() {
    for wrong_entry in [
        "column_width = 99999999999999999999\n",
        "big = 0xFFFFFFFFFFFFFFFFFF\n",
        "big = 1e999\n",
        "colours = [1, 2]\n",
    ] {
        let changed = text_after_change(wrong_entry, 20.0);
        assert_eq!(changed.lines().count(), 2);
        assert!(changed.contains(wrong_entry));
        assert!(changed.contains("text_size = 20\n"));
    }
}

#[test]
fn text_size_that_is_table_leaves_file_as_it_is() {
    let text = "# sizes\n[text_size]\nlarge = 1\n";
    let folder = test_folder::empty();
    fs::write(folder.join(CONFIG_FILE), text).unwrap();
    let mistake = save_changes(&folder, &Settings::default(), &with_text_size(20.0)).unwrap_err();
    assert_eq!(
        mistake.to_string(),
        "config.toml line 2: text_size must be a single value"
    );
    assert_eq!(text_in(&folder), text);
}

#[test]
fn line_ends_and_byte_order_mark_stay() {
    assert_eq!(
        text_after_change("\u{feff}column_width = 50\r\n# the end\r\n", 20.0),
        "\u{feff}column_width = 50\r\ntext_size = 20\r\n# the end\r\n"
    );
    assert_eq!(
        text_after_change("\u{feff}[theme.dark]\r\n", 20.0),
        "\u{feff}text_size = 20\r\n[theme.dark]\r\n"
    );
}

#[test]
fn link_to_missing_file_stays_and_its_file_is_created() {
    let folder = test_folder::empty();
    let real_folder = test_folder::empty();
    let second_link = real_folder.join("link.toml");
    std::os::unix::fs::symlink("settings.toml", &second_link).unwrap();
    let link = folder.join(CONFIG_FILE);
    std::os::unix::fs::symlink(&second_link, &link).unwrap();
    save_changes(&folder, &Settings::default(), &with_text_size(20.0)).unwrap();
    assert!(link.is_symlink());
    assert!(second_link.is_symlink());
    assert_eq!(
        fs::read_to_string(real_folder.join("settings.toml")).unwrap(),
        "text_size = 20\n"
    );
}

#[test]
fn permissions_of_config_file_stay() {
    let folder = test_folder::empty();
    let file = folder.join(CONFIG_FILE);
    fs::write(&file, "").unwrap();
    let only_for_owner = fs::Permissions::from_mode(0o600);
    fs::set_permissions(&file, only_for_owner).unwrap();
    save_changes(&folder, &Settings::default(), &with_text_size(20.0)).unwrap();
    let mode = fs::metadata(&file).unwrap().permissions().mode();
    assert_eq!(mode & 0o777, 0o600);
}
