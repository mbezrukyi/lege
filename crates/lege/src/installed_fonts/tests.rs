use std::collections::BTreeSet;
use std::sync::{Arc, LazyLock};

use session::config::{FontFamily, SystemFontFamilies};
use session::system_fonts::SystemFonts;

use super::{InstalledFonts, system_and_shipped_fonts};
use crate::gpui_measurer::worker_text_system;

fn installed_fonts() -> InstalledFonts {
    InstalledFonts {
        families: SystemFontFamilies(worker_text_system().all_font_names()),
        database: Arc::new(LazyLock::new(system_and_shipped_fonts)),
    }
}

fn families_with(letters: &str) -> Vec<String> {
    let letters: BTreeSet<char> = letters.chars().collect();
    let families = installed_fonts().families_with(&letters);
    families.into_iter().map(|FontFamily(name)| name).collect()
}

#[test]
fn families_have_every_asked_letter() {
    let has = |letters: &str, name: &str| families_with(letters).iter().any(|has| has == name);
    for name in ["Inter", "JetBrains Mono", "Literata"] {
        assert!(has("harbour", name), "{name}");
    }
    assert!(has("harbourℂ", "JetBrains Mono"));
    assert!(!has("harbourℂ", "Inter"));
    assert!(!has("harbourℂ", "Literata"));
    assert!(has("harbourϞ", "Literata"));
    assert!(!has("harbourϞ", "Inter"));
}

#[test]
fn each_family_is_one_that_text_system_shows_and_stands_once() {
    let families = families_with("harbour");
    let text_system = worker_text_system();
    let known = text_system.all_font_names();
    for family in &families {
        assert!(known.contains(family), "{family}");
        let font = gpui::font(family.clone());
        let id = text_system.resolve_font(&font);
        assert_eq!(text_system.get_font_for_id(id), Some(font));
    }
    let different: BTreeSet<&String> = families.iter().collect();
    assert_eq!(different.len(), families.len());
}
