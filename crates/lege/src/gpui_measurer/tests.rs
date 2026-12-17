use std::sync::Arc;

use gpui::{SharedString, TextSystem};
use layout::{Measurer, Pixels};

use super::{GpuiMeasurer, page_styles, worker_text_system};
use crate::fonts::{FontFamilies, add_shipped_fonts};

const TEXT_SIZE: Pixels = Pixels(18.0);
const MISSING_FONT_FAMILY: &str = "No Such Font Family";
const WORDS_IN_MANY_SCRIPTS: [&str; 8] = [
    "harbour",
    "office",
    "AVATAR",
    "гавань",
    "λιμάνι",
    "נמל",
    "港口",
    "⚓🙂",
];

fn window_text_system() -> Arc<TextSystem> {
    let text_system = TextSystem::new(gpui_platform::current_platform(true).text_system());
    add_shipped_fonts(&text_system);
    Arc::new(text_system)
}

fn assert_text_systems_give_same_widths(reading: &'static str, code: &'static str) {
    let font_families = FontFamilies {
        reading: SharedString::new(reading),
        code: SharedString::new(code),
    };
    let window_measurer =
        GpuiMeasurer::new(window_text_system(), font_families.clone(), Arc::default());
    let worker_measurer = GpuiMeasurer::new(worker_text_system(), font_families, Arc::default());
    for style in page_styles(TEXT_SIZE) {
        for word in WORDS_IN_MANY_SCRIPTS {
            let width = window_measurer.width_of(word, style);
            assert!(width > Pixels(0.0));
            assert_eq!(
                worker_measurer.width_of(word, style),
                width,
                "{word} {style:?}"
            );
        }
    }
}

#[test]
fn worker_and_window_text_systems_give_same_widths() {
    assert_text_systems_give_same_widths("Literata", "JetBrains Mono");
}

#[test]
fn missing_font_falls_back_in_worker_as_in_window() {
    assert_text_systems_give_same_widths(MISSING_FONT_FAMILY, MISSING_FONT_FAMILY);
}
