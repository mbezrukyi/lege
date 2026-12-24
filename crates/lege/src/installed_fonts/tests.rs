use std::collections::BTreeSet;
use std::sync::{Arc, LazyLock};

use session::config::{FontFamily, SystemFontFamilies};
use session::system_fonts::{LetterWidths, SystemFonts};

use super::{InstalledFonts, system_and_shipped_fonts};
use crate::gpui_measurer::worker_text_system;

fn installed_fonts() -> InstalledFonts {
    InstalledFonts {
        families: SystemFontFamilies(worker_text_system().all_font_names()),
        database: Arc::new(LazyLock::new(system_and_shipped_fonts)),
        found: Arc::default(),
    }
}

fn families_with(letters: &str, letter_widths: LetterWidths) -> Vec<String> {
    let letters: BTreeSet<char> = letters.chars().collect();
    let families = installed_fonts().families_with(&letters, letter_widths);
    families.into_iter().map(|FontFamily(name)| name).collect()
}

#[test]
fn families_have_every_asked_letter() {
    let has = |letters: &str, name: &str| {
        families_with(letters, LetterWidths::Any)
            .iter()
            .any(|has| has == name)
    };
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
    let families = families_with("harbour", LetterWidths::Any);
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

#[test]
fn font_with_letters_of_different_widths_is_not_offered_for_code() {
    let families = families_with("Wide,lines", LetterWidths::Same);
    let has = |name: &str| families.iter().any(|family| family == name);
    assert!(has("JetBrains Mono"));
    assert!(!has("Inter"));
    assert!(!has("Literata"));
}

#[test]
fn font_that_draws_nothing_for_asked_character_is_left_out() {
    let every_sign: String = ('!'..='~').collect();
    let families = families_with(&every_sign, LetterWidths::Any);
    assert!(families.iter().any(|family| family == "Inter"));
    assert!(
        !families
            .iter()
            .any(|family| family.starts_with("Font Awesome"))
    );
}

#[test]
fn each_question_keeps_its_own_answer() {
    let fonts = installed_fonts();
    let characters: BTreeSet<char> = "harbour".chars().collect();
    for _ in 0..2 {
        let any = fonts.families_with(&characters, LetterWidths::Any);
        let same = fonts.families_with(&characters, LetterWidths::Same);
        let inter = FontFamily("Inter".to_string());
        assert!(any.contains(&inter));
        assert!(!same.contains(&inter));
    }
}
