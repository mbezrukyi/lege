use std::ops::Range;
use std::sync::Arc;

use content::{CharacterCount, PictureHref};
use gpui::{
    BorderStyle, Bounds, ContentMask, Corners, DecorationRun, Hsla, TextAlign, fill, outline,
    point, px, size,
};
use laid_out_book::search::Match;
use layout::highlights::{self, Height, Highlight};
use layout::links;
use layout::pages::{Drawing, Fill, Ground, Line, Page, Picture, Word};
use layout::painting::{Area, PictureCopies};
use layout::wide_tables::Cut;
use layout::{Pixels, TextSizes, Tone};

use crate::borders;
use crate::fonts::Fonts;
use crate::gpui_measurer::{GpuiMeasurer, shaped_in};
use crate::pictures::{LoadedPicture, PagePictures, Sheet, unread_grey};
use crate::shaped_words::ShapedWords;
use crate::theme::Colours;
use crate::window::Look;

const FIRST_FRAME: usize = 0;
const HIGHLIGHT_OVER_PICTURE_OPACITY: f32 = 0.5;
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
    ) -> Highlights {
        let mut highlights = Highlights::default();
        if matches_on_page.is_empty() && selection.is_none() && cursor.is_none() {
            return highlights;
        }
        let measurer = measurer_with(fonts);
        if let Some(selection) = selection {
            highlights.selection =
                highlights::highlights_of(page, selection, Height::Line, &measurer);
        }
        if let Some(cursor) = cursor {
            highlights.cursor = highlights::highlights_of(page, cursor, Height::Letters, &measurer);
        }
        for found in matches_on_page {
            let match_highlights =
                highlights::highlights_of(page, &found.characters, Height::Letters, &measurer);
            if current_match == Some(found) {
                highlights.current_match.extend(match_highlights);
            } else {
                highlights.other_matches.extend(match_highlights);
            }
        }
        highlights
    }
}

pub(crate) fn measurer_with(fonts: &Fonts) -> GpuiMeasurer {
    GpuiMeasurer::new(fonts.page.clone(), Arc::default())
}

fn holds(line: &Line, highlight: &Highlight) -> bool {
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
    paint_grounds_and_borders(page, pictures, colours, window);
    for highlight in &highlights.other_matches {
        window.paint_quad(fill(bounds_of(highlight), colours.other_matches));
    }
    paint_link_underlines(page, look, shaped_words, window, cx);
    for line in page.drawn_lines() {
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
    for (line, picture) in pictures_on(page) {
        let ground = ground_behind(page, picture, colours);
        let bounds = paint_picture(line, picture, ground, pictures, colours, window);
        for (same_colour_highlights, colour) in highlights_over_text {
            for highlight in same_colour_highlights {
                let covered = bounds.intersect(&bounds_of(highlight));
                if !covered.is_empty() {
                    let see_through = Hsla::from(colour).opacity(HIGHLIGHT_OVER_PICTURE_OPACITY);
                    window.paint_quad(fill(covered, see_through));
                }
            }
        }
    }
}

pub(crate) fn pictures_on(page: &Page) -> impl Iterator<Item = (&Line, &Picture)> {
    page.drawn_lines()
        .flat_map(|line| line.pictures.iter().map(move |picture| (line, picture)))
}

pub(crate) fn ground_behind(page: &Page, picture: &Picture, colours: &Colours) -> Hsla {
    ground_at(
        page,
        picture.left + picture.width / 2.0,
        picture.top + picture.height / 2.0,
        colours,
    )
}

fn ground_at(page: &Page, left: Pixels, top: Pixels, colours: &Colours) -> Hsla {
    ground_colour(page.has_ground_at(left, top), colours)
}

fn ground_colour(is_grey: bool, colours: &Colours) -> Hsla {
    Hsla::from(match is_grey {
        true => colours.grey_ground,
        false => colours.ground,
    })
}

fn paint_grounds_and_borders(
    page: &Page,
    pictures: &PagePictures,
    colours: &Colours,
    window: &mut gpui::Window,
) {
    let mut grounds_below: Vec<&Ground> = Vec::new();
    for (ground, cut) in page.drawn_grounds() {
        window.with_content_mask(Some(mask_of(cut, window)), |window| match &ground.fill {
            Fill::Grey => {
                let bounds = Bounds::new(
                    point(px(ground.left.0), px(ground.top.0)),
                    size(px(ground.width.0), px(ground.height.0)),
                );
                window.paint_quad(fill(bounds, colours.grey_ground));
            }
            Fill::Pictures(_) => {
                for copies in ground.picture_copies() {
                    paint_copies(&copies, &grounds_below, pictures, colours, window);
                }
            }
        });
        grounds_below.push(ground);
    }
    for (border, cut) in page.drawn_borders() {
        window.with_content_mask(Some(mask_of(cut, window)), |window| {
            borders::paint(border, colours, window);
        });
    }
}

fn paint_copies(
    copies: &PictureCopies,
    grounds_below: &[&Ground],
    pictures: &PagePictures,
    colours: &Colours,
    window: &mut gpui::Window,
) {
    let Some(sheet) = pictures.sheet_of(copies) else {
        return;
    };
    let across = copies.across.joined_by(sheet.across.copies);
    let down = copies.down.joined_by(sheet.down.copies);
    let Area { sides, heights } = &copies.shown;
    let mask = ContentMask {
        bounds: snapped_bounds(sides, heights, window),
    };
    window.with_content_mask(Some(mask), |window| {
        for top in down.starts_within(heights) {
            for left in across.starts_within(sides) {
                let middle_left = middle_of(left, left + across.length, sides);
                let middle_top = middle_of(top, top + down.length, heights);
                let is_on_grey = grounds_below
                    .iter()
                    .any(|ground| ground.is_grey_at(middle_left, middle_top));
                let bounds = snapped_bounds(
                    &(left..left + across.length),
                    &(top..top + down.length),
                    window,
                );
                paint_dimmed(
                    sheet,
                    bounds,
                    colours.picture_dimming(ground_colour(is_on_grey, colours)),
                    window,
                );
            }
        }
    });
}

fn snapped_bounds(
    sides: &Range<Pixels>,
    heights: &Range<Pixels>,
    window: &gpui::Window,
) -> Bounds<gpui::Pixels> {
    let corner = |left: Pixels, top: Pixels| {
        point(window.pixel_snap(px(left.0)), window.pixel_snap(px(top.0)))
    };
    Bounds::from_corners(
        corner(sides.start, heights.start),
        corner(sides.end, heights.end),
    )
}

fn middle_of(start: Pixels, end: Pixels, shown: &Range<Pixels>) -> Pixels {
    (start.max(shown.start) + end.min(shown.end)) / 2.0
}

fn paint_dimmed(
    sheet: &Sheet,
    bounds: Bounds<gpui::Pixels>,
    dimming: Hsla,
    window: &mut gpui::Window,
) {
    let edge = size(
        bounds.size.width * sheet.across.edge_share(),
        bounds.size.height * sheet.down.edge_share(),
    );
    let bounds_with_edges = Bounds::new(
        point(bounds.origin.x - edge.width, bounds.origin.y - edge.height),
        size(
            bounds.size.width + edge.width * 2.0,
            bounds.size.height + edge.height * 2.0,
        ),
    );
    let painted = window.paint_image(
        bounds,
        bounds_with_edges,
        Corners::default(),
        sheet.image.clone(),
        FIRST_FRAME,
        false,
    );
    if let Err(error) = painted {
        eprintln!("lege: a picture was not painted: {error}");
    }
    window.paint_quad(fill(bounds, dimming));
}

fn mask_of(cut: Cut, window: &gpui::Window) -> ContentMask<gpui::Pixels> {
    let window_size = window.viewport_size();
    let left = window.pixel_snap(px(cut.left.0).max(px(0.0)));
    let right = window.pixel_snap(px(cut.right.0).min(window_size.width));
    ContentMask {
        bounds: Bounds::new(
            point(left, px(0.0)),
            size((right - left).max(px(0.0)), window_size.height),
        ),
    }
}

pub(crate) fn hide_picture(
    line: &Line,
    picture: &Picture,
    ground: Hsla,
    window: &mut gpui::Window,
) {
    if picture.href().is_some() {
        window.with_content_mask(Some(mask_of(line.cut(), window)), |window| {
            window.paint_quad(fill(picture_bounds_of(picture), ground));
        });
    }
}

pub(crate) fn paint_picture(
    line: &Line,
    picture: &Picture,
    ground: Hsla,
    pictures: &PagePictures,
    colours: &Colours,
    window: &mut gpui::Window,
) -> Bounds<gpui::Pixels> {
    let bounds = picture_bounds_of(picture);
    window.with_content_mask(Some(mask_of(line.cut(), window)), |window| {
        paint_drawing(picture, bounds, ground, pictures, colours, window);
    });
    bounds
}

fn paint_drawing(
    picture: &Picture,
    bounds: Bounds<gpui::Pixels>,
    ground: Hsla,
    pictures: &PagePictures,
    colours: &Colours,
    window: &mut gpui::Window,
) {
    match &picture.drawing {
        Drawing::File(href) => paint_file(href, bounds, ground, pictures, colours, window),
        Drawing::Frame => window.paint_quad(outline(
            frame_bounds_of(picture),
            colours.grey_text,
            BorderStyle::Solid,
        )),
    }
}

pub(crate) fn paint_file(
    href: &PictureHref,
    bounds: Bounds<gpui::Pixels>,
    ground: Hsla,
    pictures: &PagePictures,
    colours: &Colours,
    window: &mut gpui::Window,
) {
    let dimming = colours.picture_dimming(ground);
    match pictures.get(href) {
        Some(LoadedPicture::Ready(sheet)) => paint_dimmed(sheet, bounds, dimming, window),
        Some(LoadedPicture::Failed) => {
            window.paint_quad(fill(bounds, unread_grey()));
            window.paint_quad(fill(bounds, dimming));
        }
        Some(LoadedPicture::Loading) | None => {}
    }
}

fn picture_bounds_of(picture: &Picture) -> Bounds<gpui::Pixels> {
    Bounds::new(
        point(px(picture.left.0), px(picture.top.0)),
        size(px(picture.width.0), px(picture.height.0)),
    )
}

fn frame_bounds_of(picture: &Picture) -> Bounds<gpui::Pixels> {
    let left = picture.left.0.round();
    let top = picture.top.0.round();
    let right = (picture.left + picture.width).0.round();
    let bottom = (picture.top + picture.height).0.round();
    Bounds::new(
        point(px(left), px(top)),
        size(px(right - left), px(bottom - top)),
    )
}

pub(crate) fn text_baseline(
    page: &Page,
    highlight: &Highlight,
    characters: &Range<CharacterCount>,
) -> Option<Baseline> {
    page.drawn_lines()
        .filter(|line| holds(line, highlight))
        .find_map(|line| {
            let word = line.words.iter().find(|word| overlaps(word, characters))?;
            Some(Baseline {
                top: line.baseline,
                letter_size: word.style.size,
            })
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
    let measurer = measurer_with(fonts);
    for link in &page.links {
        for underline in links::underlines_of(page, link, &measurer) {
            let Some(baseline) = text_baseline(page, &underline, &link.characters) else {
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
            let ground = ground_at(
                page,
                underline.left + underline.width / 2.0,
                Pixels(top),
                colours,
            );
            let ground_colour = |_: Tone| ground;
            window.paint_quad(fill(bounds, colours.grey_text));
            window.with_content_mask(Some(ContentMask { bounds }), |window| {
                for line in page.drawn_lines().filter(|line| holds(line, &underline)) {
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
                                baseline: line.baseline - shift,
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
    let cut = line.cut();
    let shown_words = line.words.iter().filter(|word| {
        cut.shown_part_of((word.left, word.left + word.width))
            .is_some()
    });
    window.with_content_mask(Some(mask_of(cut, window)), |window| {
        for word in shown_words {
            let shaped = shaped_words.shaped(&word.text, word.style, fonts, || {
                shaped_in(window.text_system(), &word.text, word.style, &fonts.page)
            });
            let word_colour = DecorationRun {
                len: shaped.len as u32,
                color: colour_of(word.style.tone),
                background_color: None,
                underline: None,
                strikethrough: None,
            };
            let origin = point(px(word.left.0), px(line.baseline.0) - shaped.ascent);
            let painted = shaped.paint(
                origin,
                shaped.ascent + shaped.descent,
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
    });
}
