use std::ops::RangeInclusive;

use content::{
    Chapter, CharacterRanges, Font, FontFace, FontFamily, FontHref, FontList, FontListIndex,
    FontSetting, FontWeight, Inline, Inside, Typeface,
};

use super::{TestFiles, chapter_with_files};

const CAPITALS: RangeInclusive<u32> = 0x41..=0x5a;
const FACES: &str = "<style>
    @font-face { font-family: Gull; src: url(gull.otf) }
    @font-face { font-family: GULL; src: url(gull.otf); font-weight: bold;
                 font-style: italic; unicode-range: U+41-5A }
    @font-face { font-family: Lost; src: url(lost.otf) }</style>";

fn font_in(chapter: &Chapter) -> Font {
    let Inside::Lines(inlines) = &chapter.blocks[0].inside else {
        panic!("the chapter starts with no text");
    };
    let Inline::Text(span) = &inlines[0] else {
        panic!("the paragraph starts with no text");
    };
    span.font
}

fn font_and_lists(style: &str) -> (Font, Vec<FontList>) {
    let files = TestFiles::default();
    let body = format!("{FACES}<p style='{style}'>Gulls <i>cry</i></p>");
    let font = font_in(&chapter_with_files(&files, "", &body));
    (font, files.font_lists.into_inner())
}

#[test]
fn family_holds_every_face_that_book_brings_under_its_name() {
    let (font, font_lists) = font_and_lists("font-family: gull, serif");
    assert_eq!(font.typeface, Typeface::Listed(FontListIndex(0)));
    let files = vec![FontHref("gull.otf".to_string())];
    let faces = vec![
        FontFace {
            files: files.clone(),
            weight: FontWeight::NORMAL,
            is_italic: false,
            characters: None,
        },
        FontFace {
            files,
            weight: FontWeight::BOLD,
            is_italic: true,
            characters: Some(CharacterRanges(Vec::from([CAPITALS]))),
        },
    ];
    assert_eq!(
        font_lists,
        [FontList {
            families: vec![FontFamily::Brought {
                name: "gull".to_string(),
                faces,
            }],
            last: FontSetting::Reading,
        }]
    );
}

#[test]
fn family_whose_file_is_missing_is_only_named() {
    let (_, font_lists) = font_and_lists("font-family: Lost, \"Sea Mono\", monospace");
    assert_eq!(
        font_lists,
        [FontList {
            families: vec![
                FontFamily::Named("Lost".to_string()),
                FontFamily::Named("Sea Mono".to_string()),
            ],
            last: FontSetting::Code,
        }]
    );
}

#[test]
fn text_with_no_named_family_takes_font_from_settings() {
    for (style, typeface) in [
        ("", Typeface::READING),
        ("font-family: serif", Typeface::READING),
        ("font-family: monospace", Typeface::CODE),
    ] {
        let (font, font_lists) = font_and_lists(style);
        assert_eq!(font.typeface, typeface, "{style}");
        assert!(font_lists.is_empty(), "{style}");
    }
}

#[test]
fn weight_keeps_its_number() {
    let (font, _) = font_and_lists("font-weight: 300");
    assert_eq!(font.weight, FontWeight(300));
}

#[test]
fn text_takes_font_from_settings_when_book_has_too_many_font_lists() {
    let files = TestFiles::default();
    let any_list = FontList {
        families: Vec::new(),
        last: FontSetting::Reading,
    };
    let most_lists = usize::from(u16::MAX) + 1;
    files.font_lists.replace(vec![any_list; most_lists]);
    let body = format!("{FACES}<p style='font-family: gull, monospace'>Gulls</p>");
    let font = font_in(&chapter_with_files(&files, "", &body));
    assert_eq!(font.typeface, Typeface::CODE);
}

#[test]
fn usual_code_typeface_is_that_of_most_letters_in_code() {
    let usual =
        |body: &str| chapter_with_files(&TestFiles::default(), "", body).usual_code_typeface;
    assert_eq!(usual("<p>Gulls</p>"), None);
    assert_eq!(usual("<p>Gulls <code> </code></p>"), None);
    assert_eq!(usual("<p>Gulls <code>cry</code></p>"), Some(Typeface::CODE));
    let gull = "style='font-family: gull, monospace'";
    let listed = Some(Typeface::Listed(FontListIndex(0)));
    for body in [
        format!("<p><code>a</code></p><table><tr><td><pre {gull}>let</pre></td></tr></table>"),
        format!("<p {gull}>let <code {gull}>b</code></p><p><code>cry</code></p>"),
    ] {
        assert_eq!(usual(&body), listed, "{body}");
    }
    let mostly_in_font_from_settings = format!("<pre {gull}>let</pre><pre>let gull</pre>");
    assert_eq!(usual(&mostly_in_font_from_settings), Some(Typeface::CODE));
}
