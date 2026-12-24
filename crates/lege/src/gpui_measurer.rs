mod directed_text;
mod word_widths;

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::ops::Range;
use std::sync::{Arc, Mutex, PoisonError};

use gpui::{LineLayout, TextSystem, WindowTextSystem, px};
use gpui_wgpu::CosmicTextSystem;
use laid_out_book::FontFamilies;
use layout::{
    FontMetrics, FontSetting, FontWeight, Measurer, Pixels, TextDirection, TextSizes, TextStyle,
    Typeface, edges_by_preceding_text_width,
};

use crate::fonts::add_shipped_fonts;
use crate::page_fonts::{ListedFont, PageFonts};

use directed_text::DirectedText;
pub(crate) use word_widths::WordWidths;

const MOST_REMEMBERED_TEXTS: usize = 4096;
const WINDOW_FALLBACK_FONT_FAMILY: &str = "IBM Plex Sans";
const WORD_THAT_WARMS: &str = "harbour";
const TEXT_SIZE_THAT_WARMS: Pixels = Pixels(18.0);
const SPACE: char = ' ';
const X_HEIGHT_WHEN_FONT_GIVES_NONE: TextSizes = TextSizes(0.5);

static TURN_TO_WARM: Mutex<()> = Mutex::new(());

thread_local! {
    static TEXT_SYSTEM_OF_WORKER: Arc<TextSystem> = worker_text_system();
}

#[derive(Clone, PartialEq, Eq, Hash)]
pub(crate) struct WordLook {
    fonts: Arc<[ListedFont]>,
    size_bits: u32,
    text_direction: TextDirection,
}

impl WordLook {
    pub(crate) fn of(style: TextStyle, page_fonts: &PageFonts) -> WordLook {
        WordLook {
            fonts: page_fonts.fonts_for(style),
            size_bits: style.size.0.to_bits(),
            text_direction: style.text_direction,
        }
    }
}

pub(crate) struct GpuiMeasurer {
    window_text_system: RefCell<WindowTextSystem>,
    remembered_text_count: Cell<usize>,
    page_fonts: Arc<PageFonts>,
    widths: Arc<WordWidths>,
    font_metrics: RefCell<HashMap<WordLook, FontMetrics>>,
}

impl GpuiMeasurer {
    pub(crate) fn new(page_fonts: Arc<PageFonts>, widths: Arc<WordWidths>) -> GpuiMeasurer {
        GpuiMeasurer {
            window_text_system: RefCell::new(WindowTextSystem::new(page_fonts.text_system.clone())),
            remembered_text_count: Cell::new(0),
            page_fonts,
            widths,
            font_metrics: RefCell::default(),
        }
    }

    fn shaped(&self, text: &str, style: TextStyle) -> Arc<LineLayout> {
        if self.remembered_text_count.get() >= MOST_REMEMBERED_TEXTS {
            self.window_text_system
                .replace(WindowTextSystem::new(self.page_fonts.text_system.clone()));
            self.remembered_text_count.set(0);
        }
        self.remembered_text_count
            .set(self.remembered_text_count.get() + 1);
        shaped_in(
            &self.window_text_system.borrow(),
            text,
            style,
            &self.page_fonts,
        )
    }
}

impl Measurer for GpuiMeasurer {
    fn width_of(&self, text: &str, style: TextStyle) -> Pixels {
        let look = WordLook::of(style, &self.page_fonts);
        self.widths.width_of(text, &look, || {
            Pixels(f32::from(self.shaped(text, style).width))
        })
    }

    fn font_metrics(&self, style: TextStyle) -> FontMetrics {
        let look = WordLook::of(style, &self.page_fonts);
        if let Some(metrics) = self.font_metrics.borrow().get(&look) {
            return *metrics;
        }
        let Some(first) = look.fonts.iter().find(|font| font.is_meant_for(SPACE)) else {
            return FontMetrics {
                ascent: style.size,
                descent: Pixels::ZERO,
                x_height: style.size * X_HEIGHT_WHEN_FONT_GIVES_NONE,
                cap_height: style.size,
            };
        };
        let text_system = &self.page_fonts.text_system;
        let font_id = text_system.resolve_font(&first.font);
        let size = px(style.size.0);
        let given = |height: gpui::Pixels| {
            Some(Pixels(f32::from(height))).filter(|height| *height > Pixels::ZERO)
        };
        let ascent = Pixels(f32::from(text_system.ascent(font_id, size)));
        let metrics = FontMetrics {
            ascent,
            descent: Pixels(f32::from(text_system.descent(font_id, size)).abs()),
            x_height: given(text_system.x_height(font_id, size))
                .unwrap_or(style.size * X_HEIGHT_WHEN_FONT_GIVES_NONE),
            cap_height: given(text_system.cap_height(font_id, size)).unwrap_or(ascent),
        };
        self.font_metrics.borrow_mut().insert(look, metrics);
        metrics
    }

    fn font_name_of(&self, text: &str, style: TextStyle, setting: FontSetting) -> Option<String> {
        self.page_fonts.font_name_of(text, style, setting)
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
    page_fonts: &PageFonts,
) -> Arc<LineLayout> {
    let text = DirectedText::of(text, style.text_direction).characters;
    let runs = page_fonts.runs_in(&text, style);
    text_system.layout_line(text, px(style.size.0), &runs, None)
}

pub(crate) fn worker_text_system() -> Arc<TextSystem> {
    let text_system = TextSystem::new(Arc::new(CosmicTextSystem::new(WINDOW_FALLBACK_FONT_FAMILY)));
    add_shipped_fonts(&text_system);
    Arc::new(text_system)
}

pub(crate) fn warm(text_system: Arc<TextSystem>, font_families: FontFamilies) {
    let page_fonts = Arc::new(PageFonts::new(text_system, font_families, None));
    let measurer = GpuiMeasurer::new(page_fonts, Arc::default());
    for style in page_styles(TEXT_SIZE_THAT_WARMS) {
        measurer.width_of(WORD_THAT_WARMS, style);
    }
}

pub(crate) fn text_system_warmed_in_turn(font_families: FontFamilies) -> Arc<TextSystem> {
    let text_system = TEXT_SYSTEM_OF_WORKER.with(Arc::clone);
    let _turn = TURN_TO_WARM.lock().unwrap_or_else(PoisonError::into_inner);
    warm(text_system.clone(), font_families);
    text_system
}

fn page_styles(size: Pixels) -> impl Iterator<Item = TextStyle> {
    [Typeface::READING, Typeface::CODE]
        .into_iter()
        .flat_map(move |typeface| {
            let [normal, bold] = [FontWeight::NORMAL, FontWeight::BOLD];
            [(false, normal), (true, normal), (false, bold), (true, bold)].map(
                |(is_italic, weight)| TextStyle {
                    is_italic,
                    weight,
                    typeface,
                    ..TextStyle::reading(size)
                },
            )
        })
}

#[cfg(test)]
mod tests;
