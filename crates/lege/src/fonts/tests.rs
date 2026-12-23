use std::path::Path;

use cosmic_text::FontSystem;
use fontdb::{Database, Weight};

const FONT_FILE: &str = "fonts/Literata-Regular.ttf";
const LOCALE: &str = "en-US";

fn font_system() -> FontSystem {
    let mut database = Database::new();
    let file = Path::new(env!("CARGO_MANIFEST_DIR")).join(FONT_FILE);
    database.load_font_file(file).unwrap();
    FontSystem::new_with_locale_and_db(LOCALE.to_string(), database)
}

#[test]
fn font_systems_share_memory_that_holds_font_file() {
    let [one_font, other_font] = [font_system(), font_system()].map(|mut font_system| {
        let face = font_system.db().faces().next().unwrap().id;
        font_system.get_font(face, Weight::NORMAL).unwrap()
    });
    assert_eq!(one_font.data().as_ptr(), other_font.data().as_ptr());
}
