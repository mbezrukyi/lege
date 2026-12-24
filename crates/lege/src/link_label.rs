use gpui::{
    Bounds, ContentMask, Hsla, SharedString, TextAlign, TextRun, fill, font, point, px, size,
};
use layout::highlights::{self, Height};
use layout::links::{self, LabelSide, LastPart, LinkEnd};
use layout::pages::Page;
use layout::{Pixels, TextSizes, Tone};
use session::link_labels::LinkLabel;

use crate::page;
use crate::pictures::PagePictures;
use crate::shaped_words::ShapedWords;
use crate::window::Look;

const LETTER_SIZE: TextSizes = TextSizes(0.493);
const HEIGHT: TextSizes = TextSizes(0.6525);
const BASELINE_GAP: TextSizes = TextSizes(0.4495);
const PADDING: TextSizes = TextSizes(0.203);
const LINK_GAP: TextSizes = TextSizes(0.0435);
const ABOVE_PICTURE: TextSizes = TextSizes(0.3915);
const CORNER_RADIUS: TextSizes = TextSizes(0.116);

struct Place {
    side: LabelSide,
    top: Pixels,
    text_size: Pixels,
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
    for link_label in link_labels {
        if let Some(place) = place_of(page, link_label, &measurer) {
            paint(&link_label.letters, place, look, window, cx);
        }
    }
}

fn place_of(page: &Page, link_label: &LinkLabel, measurer: &dyn layout::Measurer) -> Option<Place> {
    let LinkEnd {
        last_part,
        label_side: side,
        baseline,
        text_size,
    } = links::end_of(page, &link_label.characters, measurer)?;
    let top = match last_part {
        LastPart::Letters(_) => baseline - text_size * BASELINE_GAP - text_size * HEIGHT,
        LastPart::Picture(picture) => picture.top - text_size * ABOVE_PICTURE,
    };
    Some(Place {
        side,
        top,
        text_size,
    })
}

fn paint(
    letters: &str,
    place: Place,
    look: Look<'_>,
    window: &mut gpui::Window,
    cx: &mut gpui::App,
) {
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
        text_size,
    } = place;
    let height = px((text_size * HEIGHT).0);
    let padding = px((text_size * PADDING).0);
    let gap = text_size * LINK_GAP;
    let shaped = window.text_system().shape_line(
        SharedString::new(letters),
        px((text_size * LETTER_SIZE).0),
        &[run],
        None,
    );
    let width = shaped.width() + padding * 2.0;
    let left = match side {
        LabelSide::Left(edge) => px((edge - gap).0) - width,
        LabelSide::Right(edge) => px((edge + gap).0),
    };
    let left = left.min(window.viewport_size().width - width).max(px(0.0));
    let top = px(top.0).max(px(0.0));
    let bounds = Bounds::new(point(left, top), size(width, height));
    let corner_radius = px((text_size * CORNER_RADIUS).0);
    window.paint_quad(fill(bounds, colours.accent).corner_radii(corner_radius));
    let origin = point(left + padding, top);
    let painted = shaped.paint(origin, height, TextAlign::Left, None, window, cx);
    if let Err(error) = painted {
        eprintln!("lege: a link label was not painted: {error}");
    }
}
