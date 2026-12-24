use gpui::{
    Bounds, ContentMask, Hsla, ShapedLine, SharedString, TextAlign, TextRun, fill, font, point, px,
    rems, size,
};
use layout::highlights::{self, Height};
use layout::links::{self, LabelSide, LastPart, LinkEnd};
use layout::pages::Page;
use layout::{LineHeights, Pixels, Tone};
use session::link_labels::LinkLabel;

use crate::page::{self, Baseline};
use crate::pictures::PagePictures;
use crate::shaped_words::ShapedWords;
use crate::window::Look;

const LETTER_SIZE: LineHeights = LineHeights(0.34);
const HEIGHT: LineHeights = LineHeights(0.45);
const BASELINE_GAP: LineHeights = LineHeights(0.31);
const PADDING: LineHeights = LineHeights(0.14);
const LINK_GAP: LineHeights = LineHeights(0.03);
const ABOVE_PICTURE: LineHeights = LineHeights(0.27);
const CORNER_RADIUS: LineHeights = LineHeights(0.08);

const SHARE_AT_EACH_TRY: f32 = 0.95;
const LEAST_REM_SIZE: gpui::Pixels = px(1.0);

struct Place {
    side: LabelSide,
    top: Pixels,
    scaled_line_height: Pixels,
}

struct ShapedLabel {
    letters: ShapedLine,
    bounds: Bounds<gpui::Pixels>,
    line_height: Pixels,
}

pub(crate) fn paint_with_links(
    page: &Page,
    link_labels: &[LinkLabel],
    pictures: &PagePictures,
    look: Look<'_>,
    shaped_words: &mut ShapedWords,
    window: &mut gpui::Window,
    cx: &mut gpui::App,
) {
    let Look { colours, fonts } = look;
    let measurer = page::measurer_with(fonts);
    let tone_colour = |tone: Tone| colours.colour_of(tone);
    for line in page.drawn_lines() {
        let link_highlights = link_labels.iter().flat_map(|link_label| {
            highlights::highlights_in(line, &link_label.characters, Height::Letters, &measurer)
        });
        for highlight in link_highlights {
            let bounds = page::bounds_of(&highlight);
            window.with_content_mask(Some(ContentMask { bounds }), |window| {
                page::paint_line(line, &tone_colour, fonts, shaped_words, window, cx);
            });
        }
    }
    let link_pictures = page::pictures_on(page).filter(|(_, picture)| {
        link_labels
            .iter()
            .any(|link_label| picture.is_among(&link_label.characters))
    });
    for (line, picture) in link_pictures {
        let ground = page::ground_behind(page, picture, colours).blend(colours.page_dimming());
        page::hide_picture(line, picture, ground, window);
        page::paint_picture(line, picture, ground, pictures, colours, window);
    }
    let mut rem_size = window.rem_size();
    let shaped_labels = loop {
        let shaped_labels: Vec<ShapedLabel> = link_labels
            .iter()
            .filter_map(|link_label| {
                let place = place_of(page, link_label, rem_size, &measurer)?;
                Some(shaped(&link_label.letters, place, look, window))
            })
            .collect();
        if rem_size <= LEAST_REM_SIZE || stand_apart(&shaped_labels) {
            break shaped_labels;
        }
        rem_size = (rem_size * SHARE_AT_EACH_TRY).max(LEAST_REM_SIZE);
    };
    for label in &shaped_labels {
        paint(label, look, window, cx);
    }
}

fn stand_apart(shaped_labels: &[ShapedLabel]) -> bool {
    shaped_labels
        .windows(2)
        .all(|pair| !pair[0].bounds.intersects(&pair[1].bounds))
}

fn place_of(
    page: &Page,
    link_label: &LinkLabel,
    rem_size: gpui::Pixels,
    measurer: &dyn layout::Measurer,
) -> Option<Place> {
    let LinkEnd {
        last_part,
        label_side: side,
    } = links::end_of(page, &link_label.characters, measurer)?;
    let scaled = |length: Pixels| Pixels(rems(length.0).to_pixels(rem_size).into());
    let place = match last_part {
        LastPart::Letters(highlight) => {
            let line_height = highlight.height;
            let scaled_line_height = scaled(line_height);
            let height = scaled_line_height * HEIGHT;
            let baseline = page::text_baseline(page, &highlight, &link_label.characters);
            Place {
                side,
                top: match baseline {
                    Some(Baseline { top, .. }) => top - line_height * BASELINE_GAP - height,
                    None => highlight.top + (line_height - height) / 2.0,
                },
                scaled_line_height,
            }
        }
        LastPart::Picture {
            picture,
            line_height,
        } => {
            let scaled_line_height = scaled(line_height);
            Place {
                side,
                top: picture.top - scaled_line_height * ABOVE_PICTURE,
                scaled_line_height,
            }
        }
    };
    Some(place)
}

fn shaped(letters: &str, place: Place, look: Look<'_>, window: &gpui::Window) -> ShapedLabel {
    let Look { colours, fonts } = look;
    let run = TextRun {
        len: letters.len(),
        font: font(fonts.interface.clone()),
        color: Hsla::from(colours.ground),
        background_color: None,
        underline: None,
        strikethrough: None,
    };
    let Place {
        side,
        top,
        scaled_line_height: line_height,
    } = place;
    let gap = line_height * LINK_GAP;
    let letters = window.text_system().shape_line(
        SharedString::new(letters),
        px((line_height * LETTER_SIZE).0),
        &[run],
        None,
    );
    let width = letters.width() + px((line_height * PADDING * 2.0).0);
    let left = match side {
        LabelSide::Left(edge) => px((edge - gap).0) - width,
        LabelSide::Right(edge) => px((edge + gap).0),
    };
    let left = left.min(window.viewport_size().width - width).max(px(0.0));
    let top = px(top.0).max(px(0.0));
    ShapedLabel {
        letters,
        bounds: Bounds::new(point(left, top), size(width, px((line_height * HEIGHT).0))),
        line_height,
    }
}

fn paint(label: &ShapedLabel, look: Look<'_>, window: &mut gpui::Window, cx: &mut gpui::App) {
    let ShapedLabel {
        letters,
        bounds,
        line_height,
    } = label;
    let corner_radius = px((*line_height * CORNER_RADIUS).0);
    window.paint_quad(fill(*bounds, look.colours.accent).corner_radii(corner_radius));
    let padding = px((*line_height * PADDING).0);
    let origin = point(bounds.left() + padding, bounds.top());
    let height = bounds.size.height;
    let painted = letters.paint(origin, height, TextAlign::Left, None, window, cx);
    if let Err(error) = painted {
        eprintln!("lege: a link label was not painted: {error}");
    }
}
