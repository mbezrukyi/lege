use std::sync::Arc;

use gpui::{Font, Hsla, SharedString, TextRun, TextSystem, WindowTextSystem, font, px};
use layout::{Measurer, Pixels, TextStyle, Typeface};

use crate::fonts::{CODE_FONT_FAMILY, READING_FONT_FAMILY};

pub(crate) struct GpuiMeasurer {
    text_system: WindowTextSystem,
}

impl GpuiMeasurer {
    pub(crate) fn new(text_system: Arc<TextSystem>) -> GpuiMeasurer {
        GpuiMeasurer {
            text_system: WindowTextSystem::new(text_system),
        }
    }
}

impl Measurer for GpuiMeasurer {
    fn width_of(&self, text: &str, style: TextStyle) -> Pixels {
        let run = text_run(text, style, Hsla::default());
        let shaped =
            self.text_system
                .shape_line(SharedString::new(text), px(style.size.0), &[run], None);
        Pixels(f32::from(shaped.width()))
    }
}

pub(crate) fn text_run(text: &str, style: TextStyle, color: Hsla) -> TextRun {
    TextRun {
        len: text.len(),
        font: font_of(style),
        color,
        background_color: None,
        underline: None,
        strikethrough: None,
    }
}

fn font_of(style: TextStyle) -> Font {
    let mut font = font(match style.typeface {
        Typeface::Reading => READING_FONT_FAMILY,
        Typeface::Code => CODE_FONT_FAMILY,
    });
    if style.is_bold {
        font = font.bold();
    }
    if style.is_italic {
        font = font.italic();
    }
    font
}
