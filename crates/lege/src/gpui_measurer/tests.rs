use std::sync::Arc;

use gpui::{SharedString, TextSystem};
use layout::{Measurer, Pixels};

use super::{GpuiMeasurer, shaper_of_a_worker, styles_of_the_page};
use crate::fonts::{FontFamilies, add_the_shipped_fonts_to};

const TEXT_SIZE: Pixels = Pixels(18.0);
const FAMILY_THAT_NO_SYSTEM_HAS: &str = "No Such Font Family";
const WORDS_OF_MANY_SCRIPTS: [&str; 8] = [
    "harbour",
    "office",
    "AVATAR",
    "гавань",
    "λιμάνι",
    "נמל",
    "港口",
    "⚓🙂",
];

fn shaper_of_the_window() -> Arc<TextSystem> {
    let shaper = TextSystem::new(gpui_platform::current_platform(true).text_system());
    add_the_shipped_fonts_to(&shaper);
    Arc::new(shaper)
}

fn assert_both_shapers_give_the_same_widths(reading: &'static str, code: &'static str) {
    let font_families = FontFamilies {
        reading: SharedString::new(reading),
        code: SharedString::new(code),
    };
    let of_the_window = GpuiMeasurer::new(
        shaper_of_the_window(),
        font_families.clone(),
        Arc::default(),
    );
    let of_a_worker = GpuiMeasurer::new(shaper_of_a_worker(), font_families, Arc::default());
    for style in styles_of_the_page(TEXT_SIZE) {
        for word in WORDS_OF_MANY_SCRIPTS {
            let width = of_the_window.width_of(word, style);
            assert!(width > Pixels(0.0));
            assert_eq!(of_a_worker.width_of(word, style), width, "{word} {style:?}");
        }
    }
}

#[test]
fn the_shaper_of_a_worker_gives_the_widths_of_the_shaper_of_the_window() {
    assert_both_shapers_give_the_same_widths("Literata", "JetBrains Mono");
}

#[test]
fn a_missing_font_falls_back_in_a_worker_as_in_the_window() {
    assert_both_shapers_give_the_same_widths(FAMILY_THAT_NO_SYSTEM_HAS, FAMILY_THAT_NO_SYSTEM_HAS);
}
