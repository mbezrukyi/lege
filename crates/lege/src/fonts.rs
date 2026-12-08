use std::borrow::Cow;

use gpui::App;

pub(crate) const READING_FONT_FAMILY: &str = "Literata";

const READING_FONT_FILES: [&[u8]; 4] = [
    include_bytes!("../fonts/Literata-Regular.ttf"),
    include_bytes!("../fonts/Literata-Italic.ttf"),
    include_bytes!("../fonts/Literata-Bold.ttf"),
    include_bytes!("../fonts/Literata-BoldItalic.ttf"),
];

pub fn load_fonts(cx: &App) {
    let fonts = READING_FONT_FILES.into_iter().map(Cow::Borrowed).collect();
    if let Err(error) = cx.text_system().add_fonts(fonts) {
        eprintln!("lege: the reading font did not load: {error}");
    }
}
