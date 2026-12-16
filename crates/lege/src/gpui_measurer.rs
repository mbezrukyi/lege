use std::cell::{Cell, RefCell};
use std::ops::Range;
use std::sync::Arc;

use gpui::{Font, Hsla, ShapedLine, SharedString, TextRun, TextSystem, WindowTextSystem, font, px};
use layout::{Measurer, Pixels, TextStyle, Typeface, edges_by_the_widths_of_the_text_before};

use crate::fonts::FontsOfThePage;

const TEXTS_SHAPED_UNTIL_GPUI_FORGETS_THEM: usize = 4096;

pub(crate) struct GpuiMeasurer {
    text_system: Arc<TextSystem>,
    text_system_that_remembers: RefCell<WindowTextSystem>,
    texts_shaped_since_it_forgot: Cell<usize>,
    fonts: FontsOfThePage,
}

impl GpuiMeasurer {
    pub(crate) fn new(text_system: Arc<TextSystem>, fonts: FontsOfThePage) -> GpuiMeasurer {
        GpuiMeasurer {
            fonts,
            text_system_that_remembers: RefCell::new(WindowTextSystem::new(text_system.clone())),
            texts_shaped_since_it_forgot: Cell::new(0),
            text_system,
        }
    }

    fn shaped(&self, text: &str, style: TextStyle) -> ShapedLine {
        if self.texts_shaped_since_it_forgot.get() >= TEXTS_SHAPED_UNTIL_GPUI_FORGETS_THEM {
            self.text_system_that_remembers
                .replace(WindowTextSystem::new(self.text_system.clone()));
            self.texts_shaped_since_it_forgot.set(0);
        }
        self.texts_shaped_since_it_forgot
            .set(self.texts_shaped_since_it_forgot.get() + 1);
        let run = text_run(text, style, Hsla::default(), &self.fonts);
        self.text_system_that_remembers.borrow().shape_line(
            SharedString::new(text),
            px(style.size.0),
            &[run],
            None,
        )
    }
}

impl Measurer for GpuiMeasurer {
    fn width_of(&self, text: &str, style: TextStyle) -> Pixels {
        Pixels(f32::from(self.shaped(text, style).width()))
    }

    fn edges_of_characters(
        &self,
        text: &str,
        style: TextStyle,
        characters_of_the_text: Range<usize>,
    ) -> Range<Pixels> {
        let shaped = self.shaped(text, style);
        let glyphs: Vec<GlyphOfTheText> = shaped
            .runs
            .iter()
            .flat_map(|run| run.glyphs.iter())
            .map(|glyph| GlyphOfTheText {
                first_byte: glyph.index,
                left: f32::from(glyph.position.x),
            })
            .collect();
        let do_the_glyphs_run_from_left_to_right = glyphs
            .is_sorted_by(|one, next| one.first_byte <= next.first_byte && one.left <= next.left);
        if !do_the_glyphs_run_from_left_to_right {
            return edges_by_the_widths_of_the_text_before(
                self,
                text,
                style,
                characters_of_the_text,
            );
        }
        let byte_of = |character: usize| {
            text.char_indices()
                .nth(character)
                .map_or(text.len(), |(byte, _)| byte)
        };
        let first_byte = byte_of(characters_of_the_text.start);
        let byte_after_the_last = byte_of(characters_of_the_text.end);
        let left = glyphs
            .iter()
            .rfind(|glyph| glyph.first_byte <= first_byte)
            .map_or(0.0, |glyph| glyph.left);
        let right = glyphs
            .iter()
            .find(|glyph| glyph.first_byte >= byte_after_the_last)
            .map_or(f32::from(shaped.width()), |glyph| glyph.left);
        Pixels(left)..Pixels(right.max(left))
    }
}

struct GlyphOfTheText {
    first_byte: usize,
    left: f32,
}

pub(crate) fn text_run(
    text: &str,
    style: TextStyle,
    color: Hsla,
    fonts: &FontsOfThePage,
) -> TextRun {
    TextRun {
        len: text.len(),
        font: font_of(style, fonts),
        color,
        background_color: None,
        underline: None,
        strikethrough: None,
    }
}

pub(crate) fn font_family_of(style: TextStyle, fonts: &FontsOfThePage) -> &SharedString {
    match style.typeface {
        Typeface::Reading => &fonts.reading,
        Typeface::Code => &fonts.code,
    }
}

fn font_of(style: TextStyle, fonts: &FontsOfThePage) -> Font {
    let mut font = font(font_family_of(style, fonts).clone());
    if style.is_bold {
        font = font.bold();
    }
    if style.is_italic {
        font = font.italic();
    }
    font
}
