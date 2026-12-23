use gpui::{ContentMask, Div, ParentElement, Pixels, SharedString, Styled, canvas, div, px};
use session::settings_box::{Choice, Line, View};

use super::plain_box;
use crate::page::{self, Highlights};
use crate::theme::Colours;
use crate::window::PageLook;

const PADDING: Pixels = px(12.0);
const SPECIMEN_HEIGHT: Pixels = px(216.0);
const SPECIMEN_PADDING: Pixels = px(22.0);
const CORNER_RADIUS: Pixels = px(6.0);
const LINE_HEIGHT: Pixels = px(32.0);
const NAME_WIDTH: Pixels = px(106.0);
const NAME_PADDING: Pixels = px(10.0);
const CHOICE_GAP: Pixels = px(2.0);
const CHOICE_CORNER_RADIUS: Pixels = px(4.0);

pub(super) fn drawn(settings_box: &View, page_look: &PageLook, highest: Pixels) -> Div {
    let colours = &page_look.colours;
    let lines = settings_box
        .lines
        .iter()
        .map(|line| drawn_line(line, colours));
    plain_box(px(settings_box.width.0), colours)
        .max_h(highest)
        .p(PADDING)
        .gap(PADDING)
        .child(drawn_specimen(settings_box, page_look))
        .children(lines)
}

fn drawn_specimen(settings_box: &View, page_look: &PageLook) -> Div {
    let specimen = settings_box.specimen.clone();
    let ground = page_look.colours.ground;
    let page_look = page_look.clone();
    let text = canvas(
        |_, _, _| {},
        move |bounds, (), window, cx| {
            let page = specimen.moved_by(
                whole_pixels(bounds.left() + SPECIMEN_PADDING),
                whole_pixels(bounds.top() + SPECIMEN_PADDING),
            );
            window.with_content_mask(Some(ContentMask { bounds }), |window| {
                page::paint(
                    &page,
                    &Highlights::default(),
                    &page_look.pictures,
                    page_look.look(),
                    &mut page_look.shaped_words.borrow_mut(),
                    window,
                    cx,
                );
            });
        },
    );
    div()
        .h(SPECIMEN_HEIGHT)
        .min_h_0()
        .rounded(CORNER_RADIUS)
        .bg(ground)
        .child(text.size_full())
}

fn whole_pixels(length: Pixels) -> layout::Pixels {
    layout::Pixels(f32::from(length).round())
}

fn drawn_line(line: &Line, colours: &Colours) -> Div {
    let choices = line
        .choices
        .iter()
        .map(|choice| drawn_choice(choice, colours));
    div()
        .flex()
        .flex_none()
        .items_center()
        .h(LINE_HEIGHT)
        .child(
            div()
                .flex_none()
                .w(NAME_WIDTH)
                .pl(NAME_PADDING)
                .text_color(colours.accent)
                .child(line.name),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .h_full()
                .flex()
                .gap(CHOICE_GAP)
                .p(CHOICE_GAP)
                .rounded(CORNER_RADIUS)
                .bg(colours.ground)
                .children(choices),
        )
}

fn drawn_choice(choice: &Choice, colours: &Colours) -> Div {
    let drawn = div()
        .flex_1()
        .min_w_0()
        .flex()
        .items_center()
        .justify_center()
        .rounded(CHOICE_CORNER_RADIUS)
        .child(SharedString::new(choice.name.as_str()));
    match choice.is_chosen {
        true => drawn.bg(colours.accent).text_color(colours.ground),
        false => drawn.text_color(colours.grey_text),
    }
}
