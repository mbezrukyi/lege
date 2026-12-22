mod directed_text;
mod word_widths;

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::ops::Range;
use std::sync::Arc;

use gpui::{Font, Hsla, LineLayout, SharedString, TextRun, TextSystem, WindowTextSystem, font, px};
use gpui_wgpu::CosmicTextSystem;
use layout::{
    FontMetrics, Measurer, Pixels, TextDirection, TextStyle, Typeface,
    edges_by_preceding_text_width,
};

use crate::fonts::{FontFamilies, add_shipped_fonts};

use directed_text::DirectedText;
pub(crate) use word_widths::WordWidths;

const MOST_REMEMBERED_TEXTS: usize = 4096;
const WINDOW_FALLBACK_FONT_FAMILY: &str = "IBM Plex Sans";
const WORD_THAT_WARMS: &str = "harbour";
const TEXT_SIZE_THAT_WARMS: Pixels = Pixels(18.0);
const LETTER_THAT_MEASURES_FONT: &str = "x";

#[derive(Clone, PartialEq, Eq, Hash)]
pub(crate) struct WordLook {
    font_family: SharedString,
    size_bits: u32,
    is_italic: bool,
    is_bold: bool,
    text_direction: TextDirection,
}

impl WordLook {
    pub(crate) fn of(style: TextStyle, font_families: &FontFamilies) -> WordLook {
        WordLook {
            font_family: font_family_of(style, font_families).clone(),
            size_bits: style.size.0.to_bits(),
            is_italic: style.is_italic,
            is_bold: style.is_bold,
            text_direction: style.text_direction,
        }
    }
}

pub(crate) struct GpuiMeasurer {
    text_system: Arc<TextSystem>,
    window_text_system: RefCell<WindowTextSystem>,
    remembered_text_count: Cell<usize>,
    font_families: FontFamilies,
    widths: Arc<WordWidths>,
    font_metrics: RefCell<HashMap<WordLook, FontMetrics>>,
}

impl GpuiMeasurer {
    pub(crate) fn new(
        text_system: Arc<TextSystem>,
        font_families: FontFamilies,
        widths: Arc<WordWidths>,
    ) -> GpuiMeasurer {
        GpuiMeasurer {
            font_families,
            window_text_system: RefCell::new(WindowTextSystem::new(text_system.clone())),
            remembered_text_count: Cell::new(0),
            text_system,
            widths,
            font_metrics: RefCell::default(),
        }
    }

    fn shaped(&self, text: &str, style: TextStyle) -> Arc<LineLayout> {
        if self.remembered_text_count.get() >= MOST_REMEMBERED_TEXTS {
            self.window_text_system
                .replace(WindowTextSystem::new(self.text_system.clone()));
            self.remembered_text_count.set(0);
        }
        self.remembered_text_count
            .set(self.remembered_text_count.get() + 1);
        shaped_in(
            &self.window_text_system.borrow(),
            text,
            style,
            &self.font_families,
        )
    }
}

impl Measurer for GpuiMeasurer {
    fn width_of(&self, text: &str, style: TextStyle) -> Pixels {
        let look = WordLook::of(style, &self.font_families);
        self.widths.width_of(text, &look, || {
            Pixels(f32::from(self.shaped(text, style).width))
        })
    }

    fn font_metrics(&self, style: TextStyle) -> FontMetrics {
        let look = WordLook::of(style, &self.font_families);
        if let Some(metrics) = self.font_metrics.borrow().get(&look) {
            return *metrics;
        }
        let shaped = self.shaped(LETTER_THAT_MEASURES_FONT, style);
        let font_id = self
            .text_system
            .resolve_font(&font_of(style, &self.font_families));
        let metrics = FontMetrics {
            ascent: Pixels(f32::from(shaped.ascent)),
            descent: Pixels(f32::from(shaped.descent)),
            x_height: Pixels(f32::from(
                self.text_system.x_height(font_id, px(style.size.0)),
            )),
            cap_height: Pixels(f32::from(
                self.text_system.cap_height(font_id, px(style.size.0)),
            )),
        };
        self.font_metrics.borrow_mut().insert(look, metrics);
        metrics
    }

    fn character_edges(
        &self,
        text: &str,
        style: TextStyle,
        characters: Range<usize>,
    ) -> Range<Pixels> {
        if style.text_direction == TextDirection::RightToLeft {
            return edges_by_preceding_text_width(self, text, style, characters);
        }
        let shaped = self.shaped(text, style);
        let text_start = DirectedText::of(text, style.text_direction).start;
        let glyphs: Vec<Glyph> = shaped
            .runs
            .iter()
            .flat_map(|run| run.glyphs.iter())
            .map(|glyph| Glyph {
                first_byte: glyph.index.saturating_sub(text_start),
                left: f32::from(glyph.position.x),
            })
            .collect();
        let are_glyphs_left_to_right = glyphs
            .is_sorted_by(|one, next| one.first_byte <= next.first_byte && one.left <= next.left);
        if !are_glyphs_left_to_right {
            return edges_by_preceding_text_width(self, text, style, characters);
        }
        let byte_of = |character: usize| {
            text.char_indices()
                .nth(character)
                .map_or(text.len(), |(byte, _)| byte)
        };
        let first_byte = byte_of(characters.start);
        let end_byte = byte_of(characters.end);
        let left = glyphs
            .iter()
            .rfind(|glyph| glyph.first_byte <= first_byte)
            .map_or(0.0, |glyph| glyph.left);
        let right = glyphs
            .iter()
            .find(|glyph| glyph.first_byte >= end_byte)
            .map_or(f32::from(shaped.width), |glyph| glyph.left);
        Pixels(left)..Pixels(right.max(left))
    }
}

struct Glyph {
    first_byte: usize,
    left: f32,
}

pub(crate) fn shaped_in(
    text_system: &WindowTextSystem,
    text: &str,
    style: TextStyle,
    font_families: &FontFamilies,
) -> Arc<LineLayout> {
    let text = DirectedText::of(text, style.text_direction).characters;
    let run = TextRun {
        len: text.len(),
        font: font_of(style, font_families),
        color: Hsla::default(),
        background_color: None,
        underline: None,
        strikethrough: None,
    };
    text_system.layout_line(text, px(style.size.0), &[run], None)
}

fn font_family_of(style: TextStyle, font_families: &FontFamilies) -> &SharedString {
    match style.typeface {
        Typeface::Reading => &font_families.reading,
        Typeface::Code => &font_families.code,
    }
}

fn font_of(style: TextStyle, font_families: &FontFamilies) -> Font {
    let mut font = font(font_family_of(style, font_families).clone());
    if style.is_bold {
        font = font.bold();
    }
    if style.is_italic {
        font = font.italic();
    }
    font
}

pub(crate) fn worker_text_system() -> Arc<TextSystem> {
    let text_system = TextSystem::new(Arc::new(CosmicTextSystem::new(WINDOW_FALLBACK_FONT_FAMILY)));
    add_shipped_fonts(&text_system);
    Arc::new(text_system)
}

pub(crate) fn warm(text_system: Arc<TextSystem>, font_families: FontFamilies) {
    let measurer = GpuiMeasurer::new(text_system, font_families, Arc::default());
    for style in page_styles(TEXT_SIZE_THAT_WARMS) {
        measurer.width_of(WORD_THAT_WARMS, style);
    }
}

fn page_styles(size: Pixels) -> impl Iterator<Item = TextStyle> {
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
