use std::borrow::Cow;
use std::fs;
use std::sync::Arc;

use book::Book;
use content::{ChapterIndex, FontFace, FontHref, Inline, Inside, Span};
use laid_out_book::FontFamilies;
use layout::{FontWeight, Measurer, Pixels, TextStyle, Typeface};
use session::config::Settings;

use super::{PageFonts, Wanted, distance_between};
use crate::font_file;
use crate::gpui_measurer::{GpuiMeasurer, worker_text_system};
use crate::tests::test_book;

const READING: &str = "Literata";
const CODE: &str = "JetBrains Mono";
const PICKED: &str = "Inter";
const CAPITALS_ALONE: &str = "Capitals Alone";
const FONT_WITH_CAPITALS_ALONE: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../tests/books/brought-fonts/EPUB/fonts/harbour-capitals.ttf"
);

fn spans_in(book: &Book) -> Vec<Span> {
    let chapter = book.chapter(ChapterIndex(0)).unwrap();
    chapter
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
        .collect()
}

fn page_fonts_with(picked: Option<&str>) -> (PageFonts, Vec<Span>) {
    let book = Arc::new(Book::open(&test_book::zipped("brought-fonts")).unwrap());
    let spans = spans_in(&book);
    let families = FontFamilies {
        picked_reading: picked.map(str::to_string),
        ..Settings::default().font_families()
    };
    let text_system = worker_text_system();
    let file = fs::read(FONT_WITH_CAPITALS_ALONE).unwrap();
    let file = font_file::renamed(file, CAPITALS_ALONE).unwrap();
    text_system.add_fonts(vec![Cow::Owned(file)]).unwrap();
    (PageFonts::new(text_system, families, Some(book)), spans)
}

fn page_fonts() -> (PageFonts, Vec<Span>) {
    page_fonts_with(None)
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

#[test]
fn picked_font_replaces_each_font_of_book_but_not_code_font() {
    let (page_fonts, spans) = page_fonts_with(Some(PICKED));
    for start in ["The book names no", "A sans", "Harbour", "Only", "The font"] {
        assert_eq!(
            runs_in(&page_fonts, "Tern 1903", typeface_after(&spans, start)),
            [run(PICKED, "Tern 1903")],
            "{start}"
        );
    }
    for typeface in [Typeface::CODE, typeface_after(&spans, "Nor is")] {
        assert_eq!(runs_in(&page_fonts, "a", typeface), [run(CODE, "a")]);
    }
}

#[test]
fn letter_that_picked_font_lacks_comes_from_font_of_book() {
    let (page_fonts, spans) = page_fonts_with(Some(CAPITALS_ALONE));
    for (start, font_of_book) in [
        ("A sans", "harbour-sans.ttf"),
        ("The book names no", READING),
    ] {
        assert_eq!(
            runs_in(&page_fonts, "Tern", typeface_after(&spans, start)),
            [run(CAPITALS_ALONE, "T"), run(font_of_book, "ern")]
        );
    }
}

#[test]
fn picked_font_that_cannot_be_shown_is_passed_over() {
    let (page_fonts, _) = page_fonts_with(Some("No Such Font Family"));
    assert_eq!(
        runs_in(&page_fonts, "Tern", Typeface::READING),
        [run(READING, "Tern")]
    );
}

#[test]
fn name_of_reading_font_is_that_which_book_gives_it() {
    let name_in = |picked, start, text| {
        let (page_fonts, spans) = page_fonts_with(picked);
        page_fonts.reading_font_of(text, style_in(typeface_after(&spans, start)))
    };
    let name = |name: &str| Some(name.to_string());
    assert_eq!(name_in(None, "A sans", "“Tern"), name("Harbour Sans"));
    assert_eq!(name_in(None, "A sans", "гавань"), name(READING));
    assert_eq!(name_in(None, "The book names no", "Tern"), name(READING));
    assert_eq!(name_in(Some(PICKED), "A sans", "Tern"), name(PICKED));
    assert_eq!(name_in(None, "A sans", "1903"), None);
    assert_eq!(name_in(None, "A sans", "שלום"), None);
    assert_eq!(name_in(None, "Nor is", "Tern"), None);
}
