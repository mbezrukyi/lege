use std::sync::Arc;

use book::Book;
use content::{ChapterIndex, FontFace, FontHref, Inline, Inside, Span};
use gpui::SharedString;
use layout::{FontWeight, Measurer, Pixels, TextStyle, Typeface};

use super::{PageFonts, Wanted, distance_between};
use crate::fonts::FontFamilies;
use crate::gpui_measurer::{GpuiMeasurer, worker_text_system};
use crate::tests::test_book;

const READING: &str = "Literata";
const CODE: &str = "JetBrains Mono";

fn page_fonts() -> (PageFonts, Vec<Span>) {
    let book = Arc::new(Book::open(&test_book::zipped("brought-fonts")).unwrap());
    let chapter = book.chapter(ChapterIndex(0)).unwrap();
    let spans = chapter
        .blocks
        .into_iter()
        .filter_map(|block| match block.inside {
            Inside::Lines(inlines) => inlines.into_iter().next(),
            _ => None,
        })
        .filter_map(|inline| match inline {
            Inline::Text(span) => Some(span),
            _ => None,
        })
        .collect();
    let families = FontFamilies {
        reading: SharedString::new(READING),
        code: SharedString::new(CODE),
    };
    let page_fonts = PageFonts::new(worker_text_system(), families, Some(book));
    (page_fonts, spans)
}

fn style_in(typeface: Typeface) -> TextStyle {
    TextStyle {
        typeface,
        ..TextStyle::reading(Pixels(18.0))
    }
}

fn runs_in(page_fonts: &PageFonts, text: &str, typeface: Typeface) -> Vec<(String, String)> {
    let mut start = 0;
    page_fonts
        .runs_in(text, style_in(typeface))
        .into_iter()
        .map(|run| {
            let letters = text[start..start + run.len].to_string();
            start += run.len;
            let family = run.font.family.rsplit('/').next().unwrap().to_string();
            (family, letters)
        })
        .collect()
}

fn run(family: &str, letters: &str) -> (String, String) {
    (family.to_string(), letters.to_string())
}

fn typeface_after(spans: &[Span], start: &str) -> Typeface {
    let span = spans.iter().find(|span| span.text.starts_with(start));
    span.unwrap().font.typeface
}

#[test]
fn text_is_in_font_that_book_brings_and_rest_in_reading_font() {
    let (page_fonts, spans) = page_fonts();
    let sans = typeface_after(&spans, "A sans");
    assert_eq!(
        runs_in(&page_fonts, "to гавань!", sans),
        [
            run("harbour-sans.ttf", "to "),
            run(READING, "гавань"),
            run("harbour-sans.ttf", "!"),
        ]
    );
    let mono = typeface_after(&spans, "An obfuscated");
    assert_eq!(
        runs_in(&page_fonts, "back", mono),
        [run("harbour-mono-obfuscated.ttf", "back")]
    );
}

#[test]
fn font_with_no_letter_m_shows_letters_it_has() {
    let (page_fonts, spans) = page_fonts();
    let capitals = typeface_after(&spans, "Harbour");
    assert_eq!(
        runs_in(&page_fonts, "Tern", capitals),
        [
            run("harbour-capitals.ttf", "T"),
            run("harbour-sans.ttf", "ern"),
        ]
    );
}

#[test]
fn font_for_digits_alone_shows_digits_and_sets_no_line_height() {
    let (page_fonts, spans) = page_fonts();
    let digits = typeface_after(&spans, "Only");
    assert_eq!(
        runs_in(&page_fonts, "in 1903", digits),
        [run(READING, "in "), run("harbour-mono.ttf", "1903")]
    );
    let measurer = GpuiMeasurer::new(Arc::new(page_fonts), Arc::default());
    assert_eq!(
        measurer.font_metrics(style_in(digits)),
        measurer.font_metrics(style_in(Typeface::READING))
    );
}

#[test]
fn letter_and_its_marks_take_first_font_that_has_them_all() {
    let (page_fonts, spans) = page_fonts();
    let sans = typeface_after(&spans, "A sans");
    assert_eq!(
        runs_in(&page_fonts, "ne\u{301}e\u{200d}n", sans),
        [
            run("harbour-sans.ttf", "n"),
            run(READING, "e\u{301}"),
            run("harbour-sans.ttf", "e\u{200d}n"),
        ]
    );
}

#[test]
fn damaged_or_missing_font_falls_back_to_font_from_settings() {
    let (page_fonts, spans) = page_fonts();
    for (start, family) in [
        ("The book", READING),
        ("The font of this line is damaged", READING),
        ("The font of this line is nowhere", READING),
        ("Nor is", CODE),
    ] {
        let typeface = typeface_after(&spans, start);
        assert_eq!(
            runs_in(&page_fonts, "a", typeface),
            [run(family, "a")],
            "{start}"
        );
    }
}

fn nearest_weight(wanted: u16, weights: &[u16]) -> u16 {
    let wanted = Wanted {
        typeface: Typeface::READING,
        weight: FontWeight(wanted),
        is_italic: false,
    };
    let face = |weight: &u16| FontFace {
        files: vec![FontHref(String::new())],
        weight: FontWeight(*weight),
        is_italic: false,
        characters: None,
    };
    *weights
        .iter()
        .min_by_key(|weight| distance_between(wanted, &face(weight)))
        .unwrap()
}

#[test]
fn face_is_picked_by_weight_as_css_says() {
    assert_eq!(nearest_weight(400, &[300, 500, 700]), 500);
    assert_eq!(nearest_weight(400, &[100, 300, 600]), 300);
    assert_eq!(nearest_weight(400, &[600, 900]), 600);
    assert_eq!(nearest_weight(500, &[400, 600]), 400);
    assert_eq!(nearest_weight(300, &[100, 200, 400]), 200);
    assert_eq!(nearest_weight(300, &[700, 400]), 400);
    assert_eq!(nearest_weight(700, &[600, 900]), 900);
    assert_eq!(nearest_weight(700, &[400, 500]), 500);
}
