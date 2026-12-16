use std::sync::Arc;

use gpui::TextSystem;
use gpui_wgpu::CosmicTextSystem;
use layout::{Measurer, Pixels, TextStyle, Typeface};

use crate::fonts::{FontsOfThePage, add_the_shipped_fonts_to};
use crate::gpui_measurer::GpuiMeasurer;

const SYSTEM_FONT_FAMILY_OF_THE_WINDOW: &str = "IBM Plex Sans";
const WORD_THAT_WARMS: &str = "harbour";
const TEXT_SIZE_THAT_WARMS: Pixels = Pixels(18.0);

pub(crate) fn shaper_of_a_worker() -> Arc<TextSystem> {
    let shaper = TextSystem::new(Arc::new(CosmicTextSystem::new(
        SYSTEM_FONT_FAMILY_OF_THE_WINDOW,
    )));
    add_the_shipped_fonts_to(&shaper);
    Arc::new(shaper)
}

pub(crate) fn warm(shaper: Arc<TextSystem>, fonts: FontsOfThePage) {
    let measurer = GpuiMeasurer::new(shaper, fonts);
    for style in styles_of_the_page(TEXT_SIZE_THAT_WARMS) {
        measurer.width_of(WORD_THAT_WARMS, style);
    }
}

fn styles_of_the_page(size: Pixels) -> impl Iterator<Item = TextStyle> {
    [Typeface::Reading, Typeface::Code]
        .into_iter()
        .flat_map(move |typeface| {
            [(false, false), (true, false), (false, true), (true, true)].map(
                |(is_italic, is_bold)| TextStyle {
                    is_italic,
                    is_bold,
                    typeface,
                    ..TextStyle::reading(size)
                },
            )
        })
}

#[cfg(test)]
mod tests;
