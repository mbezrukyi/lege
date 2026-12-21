use gpui::{
    Bounds, ContentMask, Hsla, SharedString, TextAlign, TextRun, fill, font, point, px, size,
};
use layout::highlights::{self, Height, Highlight};
use layout::pages::Page;
use layout::{LineHeights, Tone};
use session::link_labels::LinkLabel;

use crate::page::{self, Baseline};
use crate::shaped_words::ShapedWords;
use crate::window::Look;

const LETTER_SIZE: LineHeights = LineHeights(0.34);
const HEIGHT: LineHeights = LineHeights(0.45);
const BASELINE_GAP: LineHeights = LineHeights(0.31);
const PADDING: LineHeights = LineHeights(0.14);
const LINK_GAP: LineHeights = LineHeights(0.03);
const CORNER_RADIUS: LineHeights = LineHeights(0.08);

pub(crate) fn paint_with_links(
    page: &Page,
    link_labels: &[LinkLabel],
    look: Look<'_>,
    shaped_words: &mut ShapedWords,
    window: &mut gpui::Window,
    cx: &mut gpui::App,
) {
    let Look { colours, fonts } = look;
    let measurer = page::measurer_with(fonts, cx);
    let tone_colour = |tone: Tone| colours.colour_of(tone);
    let link_highlights: Vec<Vec<Highlight>> = link_labels
        .iter()
        .map(|link_label| {
            highlights::highlights_of(page, &link_label.characters, Height::Letters, &measurer)
        })
        .collect();
    for highlight in link_highlights.iter().flatten() {
        let bounds = page::bounds_of(highlight);
        window.with_content_mask(Some(ContentMask { bounds }), |window| {
            for line in page
                .lines
                .iter()
                .filter(|line| page::holds(line, highlight))
            {
                page::paint_line(line, &tone_colour, fonts, shaped_words, window, cx);
            }
        });
    }
    for (link_label, highlights) in link_labels.iter().zip(&link_highlights) {
        if let Some(last_highlight) = highlights.last() {
            let baseline = page::text_baseline(page, last_highlight, &link_label.characters);
            paint(
                &link_label.letters,
                last_highlight,
                baseline,
                look,
                window,
                cx,
            );
        }
    }
}

fn paint(
    letters: &str,
    last_link_highlight: &Highlight,
    link_baseline: Option<Baseline>,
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
    let line_height = last_link_highlight.height;
    let height = line_height * HEIGHT;
    let padding = line_height * PADDING;
    let shaped = window.text_system().shape_line(
        SharedString::new(letters),
        px((line_height * LETTER_SIZE).0),
        &[run],
        None,
    );
    let left = last_link_highlight.left + last_link_highlight.width + line_height * LINK_GAP;
    let top = match link_baseline {
        Some(baseline) => baseline.top - line_height * BASELINE_GAP - height,
        None => last_link_highlight.top + (line_height - height) / 2.0,
    };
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
