use gpui::{
    Bounds, ContentMask, Hsla, SharedString, TextAlign, TextRun, fill, font, point, px, size,
};
use layout::highlights::{self, Height, Highlight};
use layout::links::{self, LinkEnd};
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

struct Place {
    left: Pixels,
    top: Pixels,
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
    let measurer = page::measurer_with(fonts, cx);
    let tone_colour = |tone: Tone| colours.colour_of(tone);
    let link_highlights = link_labels.iter().flat_map(|link_label| {
        highlights::highlights_of(page, &link_label.characters, Height::Letters, &measurer)
    });
    for highlight in link_highlights {
        let bounds = page::bounds_of(&highlight);
        window.with_content_mask(Some(ContentMask { bounds }), |window| {
            for line in page
                .lines
                .iter()
                .filter(|line| page::holds(line, &highlight))
            {
                page::paint_line(line, &tone_colour, fonts, shaped_words, window, cx);
            }
        });
    }
    let link_pictures = page.pictures().filter(|picture| {
        link_labels.iter().any(|link_label| {
            link_label
                .characters
                .contains(&picture.character_in_chapter)
        })
    });
    for picture in link_pictures {
        page::paint_picture(picture, pictures, colours, window);
    }
    for link_label in link_labels {
        if let Some(place) = place_after(page, link_label, &measurer) {
            paint(&link_label.letters, place, look, window, cx);
        }
    }
}

fn place_after(
    page: &Page,
    link_label: &LinkLabel,
    measurer: &dyn layout::Measurer,
) -> Option<Place> {
    let place = match links::end_of(page, &link_label.characters, measurer)? {
        LinkEnd::Letters(highlight) => {
            let line_height = highlight.height;
            let height = line_height * HEIGHT;
            let baseline = page::text_baseline(page, &highlight, &link_label.characters);
            Place {
                left: right_of(&highlight) + line_height * LINK_GAP,
                top: match baseline {
                    Some(Baseline { top, .. }) => top - line_height * BASELINE_GAP - height,
                    None => highlight.top + (line_height - height) / 2.0,
                },
                line_height,
            }
        }
        LinkEnd::Picture {
            picture,
            line_height,
        } => Place {
            left: right_of(&picture) + line_height * LINK_GAP,
            top: picture.top - line_height * ABOVE_PICTURE,
            line_height,
        },
    };
    Some(place)
}

fn right_of(highlight: &Highlight) -> Pixels {
    highlight.left + highlight.width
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
        left,
        top,
        line_height,
    } = place;
    let height = line_height * HEIGHT;
    let padding = line_height * PADDING;
    let shaped = window.text_system().shape_line(
        SharedString::new(letters),
        px((line_height * LETTER_SIZE).0),
        &[run],
        None,
    );
    let bounds = Bounds::new(
        point(px(left.0), px(top.0)),
        size(shaped.width() + px((padding * 2.0).0), px(height.0)),
    );
    window
        .paint_quad(fill(bounds, colours.accent).corner_radii(px((line_height * CORNER_RADIUS).0)));
    let origin = point(px((left + padding).0), px(top.0));
    let painted = shaped.paint(origin, px(height.0), TextAlign::Left, None, window, cx);
    if let Err(error) = painted {
        eprintln!("lege: a link label was not painted: {error}");
    }
}
