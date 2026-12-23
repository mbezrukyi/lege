use std::borrow::Cow;
use std::sync::Arc;

use gpui::{App, SharedString, TextSystem};

use crate::page_fonts::PageFonts;

pub(crate) const FONT_FILES: [&[u8]; 6] = [
    include_bytes!("../fonts/Literata-Regular.ttf"),
    include_bytes!("../fonts/Literata-Italic.ttf"),
    include_bytes!("../fonts/Literata-Bold.ttf"),
    include_bytes!("../fonts/Literata-BoldItalic.ttf"),
    include_bytes!("../fonts/JetBrainsMono-Regular.ttf"),
    include_bytes!("../fonts/Inter-Regular.ttf"),
];

#[derive(Clone)]
pub(crate) struct Fonts {
    pub(crate) page: Arc<PageFonts>,
    pub(crate) interface: SharedString,
}

pub fn load(cx: &App) {
    add_shipped_fonts(cx.text_system());
}

pub(crate) fn add_shipped_fonts(text_system: &TextSystem) {
    let fonts = FONT_FILES.into_iter().map(Cow::Borrowed).collect();
    if let Err(error) = text_system.add_fonts(fonts) {
        eprintln!("lege: the fonts did not load: {error}");
    }
}

#[cfg(test)]
mod tests;
