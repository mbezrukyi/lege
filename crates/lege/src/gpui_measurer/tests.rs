use std::sync::Arc;

use gpui::{GlyphId, TextSystem};
use laid_out_book::{ChosenFont, FontFamilies};
use layout::{Measurer, Pixels, TextDirection, TextStyle};
use session::config::Settings;

use super::directed_text::DirectedText;
use super::{GpuiMeasurer, page_styles, worker_text_system};
use crate::fonts::add_shipped_fonts;
use crate::page_fonts::PageFonts;

const TEXT_SIZE: Pixels = Pixels(18.0);
const MISSING_FONT_FAMILY: &str = "No Such Font Family";
const WORDS_IN_MANY_SCRIPTS: [&str; 8] = [
    "harbour",
    "office",
    "AVATAR",
    "гавань",
    "λιμάνι",
    "נמל",
    "港口",
    "⚓🙂",
];

fn window_text_system() -> Arc<TextSystem> {
    let text_system = TextSystem::new(gpui_platform::current_platform(true).text_system());
    add_shipped_fonts(&text_system);
    Arc::new(text_system)
}

fn shipped_font_measurer() -> GpuiMeasurer {
    let font_families = Settings::default().font_families();
    measurer_with(window_text_system(), font_families)
}

fn measurer_with(text_system: Arc<TextSystem>, font_families: FontFamilies) -> GpuiMeasurer {
    let page_fonts = PageFonts::new(text_system, font_families, None);
    GpuiMeasurer::new(Arc::new(page_fonts), Arc::default())
}

fn style_running(text_direction: TextDirection) -> TextStyle {
    TextStyle {
        text_direction,
        ..TextStyle::reading(TEXT_SIZE)
    }
}

fn glyphs_from_left(text: &str, text_direction: TextDirection) -> Vec<GlyphId> {
    let shaped = shipped_font_measurer().shaped(text, style_running(text_direction));
    let text_start = DirectedText::of(text, text_direction).start;
    let text_bytes = text_start..text_start + text.len();
    let mut glyphs: Vec<(f32, GlyphId)> = shaped
        .runs
        .iter()
        .flat_map(|run| run.glyphs.iter())
        .filter(|glyph| text_bytes.contains(&glyph.index))
        .map(|glyph| (f32::from(glyph.position.x), glyph.id))
        .collect();
    glyphs.sort_by(|(left, _), (other_left, _)| left.total_cmp(other_left));
    glyphs.into_iter().map(|(_, glyph)| glyph).collect()
}

fn assert_text_systems_give_same_widths(reading: &'static str, code: &'static str) {
    let font_families = FontFamilies {
        reading: ChosenFont {
            picked: None,
            where_book_sets_none: reading.to_string(),
        },
        code: ChosenFont {
            picked: None,
            where_book_sets_none: code.to_string(),
        },
    };
    let window_measurer = measurer_with(window_text_system(), font_families.clone());
    let worker_measurer = measurer_with(worker_text_system(), font_families);
    for style in page_styles(TEXT_SIZE) {
        for word in WORDS_IN_MANY_SCRIPTS {
            let width = window_measurer.width_of(word, style);
            assert!(width > Pixels(0.0));
            assert_eq!(
                worker_measurer.width_of(word, style),
                width,
                "{word} {style:?}"
            );
        }
    }
}

#[test]
fn worker_and_window_text_systems_give_same_widths() {
    assert_text_systems_give_same_widths("Literata", "JetBrains Mono");
}

#[test]
fn missing_font_falls_back_in_worker_as_in_window() {
    assert_text_systems_give_same_widths(MISSING_FONT_FAMILY, MISSING_FONT_FAMILY);
}

#[test]
fn text_runs_from_its_style_direction() {
    for (from_right_to_left, from_left_to_right) in
        [("rope", "epor"), ("1633", "3361"), ("a-b", "b-a")]
    {
        assert_eq!(
            glyphs_from_left(from_right_to_left, TextDirection::RightToLeft),
            glyphs_from_left(from_left_to_right, TextDirection::LeftToRight),
            "{from_right_to_left}"
        );
    }
}

#[test]
fn bracket_from_right_to_left_is_mirrored() {
    for (bracket, mirrored) in [("(", ")"), (")", "("), ("[", "]"), ("\u{ab}", "\u{bb}")] {
        assert_eq!(
            glyphs_from_left(bracket, TextDirection::RightToLeft),
            glyphs_from_left(mirrored, TextDirection::LeftToRight),
            "{bracket}"
        );
    }
}

#[test]
fn forced_direction_adds_no_width() {
    let measurer = shipped_font_measurer();
    for text in ["(", "o", "7", "-"] {
        let width = measurer.width_of(text, style_running(TextDirection::LeftToRight));
        assert!(width > Pixels::ZERO);
        assert_eq!(
            measurer.width_of(text, style_running(TextDirection::RightToLeft)),
            width,
            "{text}"
        );
    }
}

#[test]
fn letters_count_from_side_where_text_starts() {
    let measurer = shipped_font_measurer();
    for (text, text_direction) in [
        ("rope", TextDirection::LeftToRight),
        ("rope", TextDirection::RightToLeft),
        ("נמל", TextDirection::LeftToRight),
        ("נמל", TextDirection::RightToLeft),
    ] {
        let style = style_running(text_direction);
        let edges: Vec<(Pixels, Pixels)> = (0..text.chars().count())
            .map(|index| {
                let edges = measurer.character_edges(text, style, index..index + 1);
                (edges.start, edges.end)
            })
            .collect();
        assert_eq!(edges.first().map(|(start, _)| *start), Some(Pixels::ZERO));
        assert_eq!(
            edges.last().map(|(_, end)| *end),
            Some(measurer.width_of(text, style))
        );
        assert!(edges.iter().all(|(start, end)| start < end), "{edges:?}");
        assert!(
            edges.windows(2).all(|pair| pair[0].1 <= pair[1].0),
            "{edges:?}"
        );
    }
}
