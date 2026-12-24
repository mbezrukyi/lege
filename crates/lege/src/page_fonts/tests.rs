use std::borrow::Cow;
use std::fs;
use std::sync::Arc;

use book::Book;
use content::{ChapterIndex, FontFace, FontHref, Inline, Inside, Span};
use layout::{FontSetting, FontWeight, Measurer, Pixels, TextStyle, Typeface};
use session::config::Settings;

use super::{PageFonts, Wanted, distance_between};
use crate::font_file;
use crate::gpui_measurer::{GpuiMeasurer, worker_text_system};
use crate::tests::test_book;

const READING: &str = "Literata";
const CODE: &str = "JetBrains Mono";
const PICKED: &str = "Inter";
const NOTHING_PICKED: Picked = Picked {
    reading: None,
    code: None,
};
const BOOK_WITH_CODE: &str = "fonts-to-replace";
const FONT_OF_CODE_IN_BOOK: &str = "harbour-mono.ttf";
const CAPITALS_ALONE: &str = "Capitals Alone";
const FONT_WITH_CAPITALS_ALONE: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../tests/books/brought-fonts/EPUB/fonts/harbour-capitals.ttf"
);

#[derive(Clone, Copy)]
struct Picked {
    reading: Option<&'static str>,
    code: Option<&'static str>,
}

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

fn page_fonts_for(test_book_name: &str, picked: Picked) -> (PageFonts, Vec<Span>) {
    let book = Arc::new(Book::open(&test_book::zipped(test_book_name)).unwrap());
    let spans = spans_in(&book);
    let mut families = Settings::default().font_families();
    families.reading.picked = picked.reading.map(str::to_string);
    families.code.picked = picked.code.map(str::to_string);
    let text_system = worker_text_system();
    let file = fs::read(FONT_WITH_CAPITALS_ALONE).unwrap();
    let file = font_file::renamed(file, CAPITALS_ALONE).unwrap();
    text_system.add_fonts(vec![Cow::Owned(file)]).unwrap();
    (PageFonts::new(text_system, families, Some(book)), spans)
}

fn page_fonts_with(picked: Picked) -> (PageFonts, Vec<Span>) {
    page_fonts_for("brought-fonts", picked)
}

fn page_fonts() -> (PageFonts, Vec<Span>) {
    page_fonts_with(NOTHING_PICKED)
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
fn picked_reading_font_replaces_each_font_of_book_but_not_code_font() {
    let (page_fonts, spans) = page_fonts_with(Picked {
        reading: Some(PICKED),
        ..NOTHING_PICKED
    });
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
fn picked_code_font_replaces_font_of_code_alone() {
    let picked = Picked {
        code: Some(PICKED),
        ..NOTHING_PICKED
    };
    let (page_fonts, spans) = page_fonts_for(BOOK_WITH_CODE, picked);
    for typeface in [Typeface::CODE, typeface_after(&spans, "So does")] {
        assert_eq!(runs_in(&page_fonts, "a", typeface), [run(PICKED, "a")]);
    }
    for (start, font_of_book) in [
        ("The book names no", READING),
        ("The book brings", FONT_OF_CODE_IN_BOOK),
        ("The book names a font", CODE),
    ] {
        assert_eq!(
            runs_in(&page_fonts, "a", typeface_after(&spans, start)),
            [run(font_of_book, "a")],
            "{start}"
        );
    }
}

#[test]
fn letter_that_picked_font_lacks_comes_from_font_of_book() {
    let picked = Picked {
        reading: Some(CAPITALS_ALONE),
        code: Some(CAPITALS_ALONE),
    };
    for (book, start, font_of_book) in [
        ("brought-fonts", "A sans", "harbour-sans.ttf"),
        ("brought-fonts", "The book names no", READING),
        ("brought-fonts", "Nor is", CODE),
        (BOOK_WITH_CODE, "So does", FONT_OF_CODE_IN_BOOK),
    ] {
        let (page_fonts, spans) = page_fonts_for(book, picked);
        assert_eq!(
            runs_in(&page_fonts, "Tern", typeface_after(&spans, start)),
            [run(CAPITALS_ALONE, "T"), run(font_of_book, "ern")]
        );
    }
}

#[test]
fn picked_font_that_cannot_be_shown_is_passed_over() {
    let (page_fonts, _) = page_fonts_with(Picked {
        reading: Some("No Such Font Family"),
        code: Some("No Such Font Family"),
    });
    for (typeface, family) in [(Typeface::READING, READING), (Typeface::CODE, CODE)] {
        assert_eq!(
            runs_in(&page_fonts, "Tern", typeface),
            [run(family, "Tern")]
        );
    }
}

#[test]
fn name_of_font_is_that_which_book_gives_it() {
    let name_in = |book, picked, start, text, setting| {
        let (page_fonts, spans) = page_fonts_for(book, picked);
        page_fonts.font_name_of(text, style_in(typeface_after(&spans, start)), setting)
    };
    let name = |name: &str| Some(name.to_string());
    let reading =
        |picked, start, text| name_in("brought-fonts", picked, start, text, FontSetting::Reading);
    let both_picked = Picked {
        reading: Some(PICKED),
        code: Some(CAPITALS_ALONE),
    };
    assert_eq!(
        reading(NOTHING_PICKED, "A sans", "“Tern"),
        name("Harbour Sans")
    );
    assert_eq!(reading(NOTHING_PICKED, "A sans", "гавань"), name(READING));
    assert_eq!(
        reading(NOTHING_PICKED, "The book names no", "Tern"),
        name(READING)
    );
    assert_eq!(reading(both_picked, "A sans", "Tern"), name(PICKED));
    assert_eq!(reading(NOTHING_PICKED, "A sans", "1903"), None);
    assert_eq!(reading(NOTHING_PICKED, "A sans", "שלום"), None);
    assert_eq!(reading(NOTHING_PICKED, "Nor is", "Tern"), None);
    let code = |picked, start| name_in(BOOK_WITH_CODE, picked, start, "Tern", FontSetting::Code);
    assert_eq!(code(NOTHING_PICKED, "So does"), name("Harbour Mono"));
    assert_eq!(code(both_picked, "So does"), name(CAPITALS_ALONE));
    assert_eq!(code(NOTHING_PICKED, "The book brings"), None);
}
