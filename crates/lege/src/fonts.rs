use std::borrow::Cow;

use gpui::App;

pub(crate) const READING_FONT_FAMILY: &str = "Literata";
pub(crate) const CODE_FONT_FAMILY: &str = "JetBrains Mono";
pub(crate) const INTERFACE_FONT_FAMILY: &str = "Inter";

const FONT_FILES: [&[u8]; 6] = [
    include_bytes!("../fonts/Literata-Regular.ttf"),
    include_bytes!("../fonts/Literata-Italic.ttf"),
    include_bytes!("../fonts/Literata-Bold.ttf"),
    include_bytes!("../fonts/Literata-BoldItalic.ttf"),
    include_bytes!("../fonts/JetBrainsMono-Regular.ttf"),
    include_bytes!("../fonts/Inter-Regular.ttf"),
];

pub fn load_fonts(cx: &App) {
    let fonts = FONT_FILES.into_iter().map(Cow::Borrowed).collect();
    if let Err(error) = cx.text_system().add_fonts(fonts) {
        eprintln!("lege: the fonts did not load: {error}");
    }
}
