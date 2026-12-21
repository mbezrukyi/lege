use std::ops::Range;
use std::sync::Arc;

use content::CharacterCount;
use gpui::{
    Bounds, ContentMask, Corners, DecorationRun, Hsla, SharedString, TextAlign, fill, point, px,
    size,
};
use laid_out_book::search::Match;
use layout::highlights::{self, Highlight};
use layout::links;
use layout::pages::{Line, Page, Word};
use layout::{Pixels, TextSizes, Tone};

use crate::fonts::Fonts;
use crate::gpui_measurer::{GpuiMeasurer, LETTER_THAT_MEASURES_FONT, text_run};
use crate::pictures::{LoadedPicture, PagePictures};
use crate::shaped_words::ShapedWords;
use crate::window::Look;

const FIRST_FRAME: usize = 0;
const HORIZONTAL_RULE_THICKNESS: gpui::Pixels = px(1.0);
const UNDERLINE_DEPTH: TextSizes = TextSizes(0.14);
const UNDERLINE_THICKNESS: TextSizes = TextSizes(0.055);
const LEAST_UNDERLINE_THICKNESS: f32 = 1.0;
const TAIL_SHIFTS_UP: [TextSizes; 4] = [
    TextSizes(0.0),
    TextSizes(0.045),
    TextSizes(0.09),
    TextSizes(0.135),
];
const TAIL_SHIFTS_ASIDE: [TextSizes; 3] = [TextSizes(-0.08), TextSizes(0.0), TextSizes(0.08)];

#[derive(Default)]
pub(crate) struct Highlights {
    other_matches: Vec<Highlight>,
    current_match: Vec<Highlight>,
    selection: Vec<Highlight>,
    cursor: Vec<Highlight>,
}

#[derive(Clone, Copy)]
pub(crate) struct Baseline {
    pub(crate) top: Pixels,
    letter_size: Pixels,
}

impl Highlights {
    pub(crate) fn of(
        page: &Page,
        matches_on_page: &[Match],
        current_match: Option<&Match>,
        selection: Option<&Range<CharacterCount>>,
        cursor: Option<&Range<CharacterCount>>,
        fonts: &Fonts,
        cx: &gpui::App,
    ) -> Highlights {
        let mut highlights = Highlights::default();
        if matches_on_page.is_empty() && selection.is_none() && cursor.is_none() {
            return highlights;
        }
        let measurer = measurer_with(fonts, cx);
        if let Some(selection) = selection {
            highlights.selection = highlights::highlights_of(page, selection, &measurer);
        }
        if let Some(cursor) = cursor {
            highlights.cursor = highlights::highlights_of(page, cursor, &measurer);
        }
        for found in matches_on_page {
            let match_highlights = highlights::highlights_of(page, &found.characters, &measurer);
            if current_match == Some(found) {
                highlights.current_match.extend(match_highlights);
            } else {
                highlights.other_matches.extend(match_highlights);
            }
        }
        highlights
    }
}

pub(crate) fn measurer_with(fonts: &Fonts, cx: &gpui::App) -> GpuiMeasurer {
    GpuiMeasurer::new(cx.text_system().clone(), fonts.page.clone(), Arc::default())
}

pub(crate) fn holds(line: &Line, highlight: &Highlight) -> bool {
    let highlight_middle = highlight.top + highlight.height / 2.0;
    line.top <= highlight_middle && highlight_middle < line.top + line.height
}

fn overlaps(word: &Word, characters: &Range<CharacterCount>) -> bool {
    word.characters_in_chapter
        .as_ref()
        .is_some_and(|word_characters| {
            word_characters.start < characters.end && characters.start < word_characters.end
        })
}

pub(crate) fn bounds_of(highlight: &Highlight) -> Bounds<gpui::Pixels> {
    Bounds::new(
        point(px(highlight.left.0), px(highlight.top.0)),
        size(px(highlight.width.0), px(highlight.height.0)),
    )
}

pub(crate) fn paint(
    page: &Page,
    highlights: &Highlights,
    pictures: &PagePictures,
    look: Look<'_>,
    shaped_words: &mut ShapedWords,
    window: &mut gpui::Window,
    cx: &mut gpui::App,
) {
    let Look { colours, fonts } = look;
    let tone_colour = |tone: Tone| colours.colour_of(tone);
    let ground_colour = |_: Tone| Hsla::from(colours.ground);
    for highlight in &highlights.other_matches {
        window.paint_quad(fill(bounds_of(highlight), colours.other_matches));
    }
    paint_link_underlines(page, look, shaped_words, window, cx);
    for line in &page.lines {
        paint_line(line, &tone_colour, fonts, shaped_words, window, cx);
    }
    let cursor_colour = if highlights.selection.is_empty() {
        colours.accent
    } else {
        colours.text
    };
    let highlights_over_text = [
        (&highlights.current_match, colours.accent),
        (&highlights.selection, colours.accent),
        (&highlights.cursor, cursor_colour),
    ];
    for (same_colour_highlights, colour) in highlights_over_text {
        for highlight in same_colour_highlights {
            let bounds = bounds_of(highlight);
            window.paint_quad(fill(bounds, colour));
            window.with_content_mask(Some(ContentMask { bounds }), |window| {
                for line in page.lines.iter().filter(|line| holds(line, highlight)) {
                    paint_line(line, &ground_colour, fonts, shaped_words, window, cx);
                }
            });
        }
    }
    for horizontal_rule in &page.horizontal_rules {
        let top = horizontal_rule.vertical_centre.0.floor();
        let bounds = Bounds::new(
            point(px(horizontal_rule.left.0.round()), px(top)),
            size(
                px(horizontal_rule.width.0.round()),
                HORIZONTAL_RULE_THICKNESS,
            ),
        );
        window.paint_quad(fill(bounds, colours.grey_text));
    }
    for picture in &page.pictures {
        match pictures.get(&picture.href) {
            Some(LoadedPicture::Ready(decoded)) => {
                let bounds = Bounds::new(
                    point(px(picture.left.0), px(picture.top.0)),
                    size(px(picture.width.0), px(picture.height.0)),
                );
                let painted = window.paint_image(
                    bounds,
                    bounds,
                    Corners::default(),
                    decoded.clone(),
                    FIRST_FRAME,
                    false,
                );
                if let Err(error) = painted {
                    eprintln!("lege: a picture was not painted: {error}");
                }
                window.paint_quad(fill(bounds, colours.picture_dimming()));
            }
            Some(LoadedPicture::Failed) => {
                if let Some(description) = &picture.description_if_it_cannot_be_shown {
                    paint_line(description, &tone_colour, fonts, shaped_words, window, cx);
                }
            }
            Some(LoadedPicture::Loading) | None => {}
        }
    }
}

pub(crate) fn text_baseline(
    page: &Page,
    highlight: &Highlight,
    characters: &Range<CharacterCount>,
    fonts: &Fonts,
    window: &gpui::Window,
) -> Option<Baseline> {
    let line = page.lines.iter().find(|line| holds(line, highlight))?;
    let style = line
        .words
        .iter()
        .find(|word| overlaps(word, characters))?
        .style;
    let shaped = window.text_system().shape_line(
        SharedString::new(LETTER_THAT_MEASURES_FONT),
        px(style.size.0),
        &[text_run(
            LETTER_THAT_MEASURES_FONT,
            style,
            Hsla::default(),
            &fonts.page,
        )],
        None,
    );
    let ascent = Pixels(f32::from(shaped.ascent));
    let descent = Pixels(f32::from(shaped.descent));
    Some(Baseline {
        top: line.text_top + (line.text_height - ascent - descent) / 2.0 + ascent,
        letter_size: style.size,
    })
}

fn paint_link_underlines(
    page: &Page,
    look: Look<'_>,
    shaped_words: &mut ShapedWords,
    window: &mut gpui::Window,
    cx: &mut gpui::App,
) {
    if page.links.is_empty() {
        return;
    }
    let Look { colours, fonts } = look;
    let measurer = measurer_with(fonts, cx);
    let ground_colour = |_: Tone| Hsla::from(colours.ground);
    for link in &page.links {
        for underline in links::underlines_of(page, link, &measurer) {
            let Some(baseline) = text_baseline(page, &underline, &link.characters, fonts, window)
            else {
                continue;
            };
            let top = (baseline.top + baseline.letter_size * UNDERLINE_DEPTH)
                .0
                .round();
            let thickness = (baseline.letter_size * UNDERLINE_THICKNESS)
                .0
                .round()
                .max(LEAST_UNDERLINE_THICKNESS);
            let bounds = Bounds::new(
                point(px(underline.left.0), px(top)),
                size(px(underline.width.0), px(thickness)),
            );
            window.paint_quad(fill(bounds, colours.grey_text));
            window.with_content_mask(Some(ContentMask { bounds }), |window| {
                for line in page.lines.iter().filter(|line| holds(line, &underline)) {
                    let link_words: Vec<Word> = line
                        .words
                        .iter()
                        .filter(|word| overlaps(word, &link.characters))
                        .cloned()
                        .collect();
                    for shift_up in TAIL_SHIFTS_UP {
                        for shift_aside in TAIL_SHIFTS_ASIDE {
                            let mut shifted_words = link_words.clone();
                            for word in &mut shifted_words {
                                word.left += baseline.letter_size * shift_aside;
                            }
                            let shift = baseline.letter_size * shift_up;
                            let shifted_line = Line {
                                top: line.top - shift,
                                text_top: line.text_top - shift,
                                words: shifted_words,
                                ..line.clone()
                            };
                            paint_line(
                                &shifted_line,
                                &ground_colour,
                                fonts,
                                shaped_words,
                                window,
                                cx,
                            );
                        }
                    }
                }
            });
        }
    }
}

pub(crate) fn paint_line(
    line: &Line,
    colour_of: &dyn Fn(Tone) -> Hsla,
    fonts: &Fonts,
    shaped_words: &mut ShapedWords,
    window: &mut gpui::Window,
    cx: &mut gpui::App,
) {
    for word in &line.words {
        let shaped = shaped_words.shaped(&word.text, word.style, fonts, || {
            let run = text_run(&word.text, word.style, Hsla::default(), &fonts.page);
            window.text_system().layout_line(
                SharedString::new(word.text.as_str()),
                px(word.style.size.0),
                &[run],
                None,
            )
        });
        let word_colour = DecorationRun {
            len: word.text.len() as u32,
            color: colour_of(word.style.tone),
            background_color: None,
            underline: None,
            strikethrough: None,
        };
        let origin = point(px(word.left.0), px(line.text_top.0));
        let painted = shaped.paint(
            origin,
            px(line.text_height.0),
            TextAlign::Left,
            None,
            &[word_colour],
            window,
            cx,
        );
        if let Err(error) = painted {
            eprintln!("lege: a word was not painted: {error}");
        }
    }
}
