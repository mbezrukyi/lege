use std::borrow::Cow;

use gpui::{App, SharedString, TextSystem};
use session::{FontFamiliesOfTheSystem, Settings};

const FONT_FILES: [&[u8]; 6] = [
    include_bytes!("../fonts/Literata-Regular.ttf"),
    include_bytes!("../fonts/Literata-Italic.ttf"),
    include_bytes!("../fonts/Literata-Bold.ttf"),
    include_bytes!("../fonts/Literata-BoldItalic.ttf"),
    include_bytes!("../fonts/JetBrainsMono-Regular.ttf"),
    include_bytes!("../fonts/Inter-Regular.ttf"),
];

#[derive(Clone)]
pub(crate) struct FontFamilies {
    pub(crate) reading: SharedString,
    pub(crate) code: SharedString,
}

#[derive(Clone)]
pub(crate) struct Fonts {
    pub(crate) page: FontFamilies,
    pub(crate) interface: SharedString,
}

impl FontFamilies {
    pub(crate) fn of(font_families: &laid_out_book::FontFamilies) -> FontFamilies {
        FontFamilies {
            reading: SharedString::new(font_families.reading.as_str()),
            code: SharedString::new(font_families.code.as_str()),
        }
    }
}

impl Fonts {
    pub(crate) fn of(settings: &Settings) -> Fonts {
        Fonts {
            page: FontFamilies {
                reading: SharedString::new(settings.reading_font.0.as_str()),
                code: SharedString::new(settings.code_font.0.as_str()),
            },
            interface: SharedString::new(settings.interface_font.0.as_str()),
        }
    }
}

pub fn load_fonts(cx: &App) {
    add_the_shipped_fonts_to(cx.text_system());
}

pub(crate) fn add_the_shipped_fonts_to(text_system: &TextSystem) {
    let fonts = FONT_FILES.into_iter().map(Cow::Borrowed).collect();
    if let Err(error) = text_system.add_fonts(fonts) {
        eprintln!("lege: the fonts did not load: {error}");
    }
}

pub fn font_families_of_the_system(cx: &App) -> FontFamiliesOfTheSystem {
    FontFamiliesOfTheSystem(cx.text_system().all_font_names())
}
