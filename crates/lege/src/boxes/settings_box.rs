use std::ops::Range;

use content::{PictureFile, PictureSize};
use gpui::{
    Bounds, Canvas, ContentMask, Div, Hsla, ParentElement, Pixels, Rems, SharedString, Size,
    Styled, canvas, div, px, rems, size,
};
use laid_out_book::SharedPage;
use layout::pages::Page;
use session::WindowSize;
use session::keys_box;
use session::narrowed_rows::Narrowing;
use session::settings_box::{Choice, LineToMark, Mark, Row, SpecimenView, Tab, View};

use super::{
    VERTICAL_PADDING, icon_colours, keys_box as drawn_keys_box, narrowing_text, plain_box,
    room_in_window,
};
use crate::icons::{self, Icon};
use crate::page::{self, Highlights};
use crate::theme::Colours;
use crate::window::{self, PageLook, snapped};

const HEIGHT: Rems = rems(408.0);
const PADDING: Rems = rems(12.0);
const CORNER_RADIUS: Rems = rems(6.0);
const TAB_HEIGHT: Rems = rems(40.0);
const TAB_GAP: Rems = rems(4.0);
const TAB_PICTURE_GAP: Rems = rems(10.0);
const TAB_FONT: &str = "Literata";
const TAB_NAME_SIZE: Rems = rems(16.0);
const TAB_LETTERS: &str = "Aa";
const TAB_LETTERS_SIZE: Rems = rems(19.0);
const TAB_PAGE_SIZE: Size<Rems> = size(rems(15.0), rems(19.0));
const TAB_PAGE_CORNER_RADIUS: Rems = rems(2.5);
const TAB_PAGE_PADDING: Rems = rems(2.0);
const TAB_PAGE_LINE_WIDTHS: [Rems; 3] = [rems(9.0), rems(9.0), rems(6.0)];
const TAB_PAGE_LINE_HEIGHT: Rems = rems(1.0);
const TAB_PAGE_LINE_GAP: Rems = rems(3.0);
const TAB_LINE_WIDTHS: [Rems; 3] = [rems(19.0), rems(19.0), rems(12.0)];
const TAB_LINE_HEIGHT: Rems = rems(1.0);
const TAB_LINE_GAP: Rems = rems(5.0);
const LEAST_TAB_WIDTH_WITH_PICTURE: Rems = rems(110.0);
const TAB_PICTURE_EDGE: Rems = rems(1.0);
const TAB_WINDOW_SIZE: Size<Rems> = size(rems(21.0), rems(16.0));
const TAB_WINDOW_CORNER_RADIUS: Rems = rems(3.0);
const TAB_BOX_SIZE: Size<Rems> = size(rems(11.0), rems(7.0));
const TAB_BOX_CORNER_RADIUS: Rems = rems(1.0);
const OPEN_TAB_OPACITY: f32 = 0.5;
const GAP_ABOVE_SPECIMEN: Rems = rems(10.0);
const LEAST_SPECIMEN_HEIGHT: Rems = rems(48.0);
const SPECIMEN_PADDING: Rems = rems(22.0);
const GAP_AROUND_DRAWING: Size<Rems> = size(rems(44.0), rems(14.0));
const OWN_SIZE_SHARE: f32 = 1.0;
const EDGE_WIDTH: Pixels = px(1.0);
const MARK_OPACITY: f32 = 0.14;
const LABEL_HEIGHT: Rems = rems(20.0);
const LABEL_TEXT_SIZE: Rems = rems(13.0);
const LABEL_PADDING: Rems = rems(7.0);
const LABEL_GAP: Rems = rems(4.0);
const LABEL_CORNER_RADIUS: Rems = rems(3.0);
const LABEL_RIGHT: Rems = rems(8.0);
const LABEL_BOTTOM: Rems = rems(8.0);
const GAP_ABOVE_ROWS: Rems = rems(12.0);
const ROW_HEIGHT: Rems = rems(32.0);
const ROW_GAP: Rems = rems(4.0);
const NAME_WIDTH: Rems = rems(106.0);
const NAME_PADDING: Rems = rems(10.0);
const NARROWING_GAP: Rems = rems(6.0);
const FONT_NAME_PADDING: Rems = rems(4.0);
const BOOK_CHOICE_WIDTH: Rems = rems(92.0);
const BOOK_CHOICE_GAP: Rems = rems(6.0);
const CHOICE_GAP: Rems = rems(2.0);
const CHOICE_CORNER_RADIUS: Rems = rems(4.0);

struct Heights {
    settings_box: Pixels,
    specimen: Option<Pixels>,
    shown_rows: Range<usize>,
}

impl Heights {
    fn around(rows: &[Row], window: &gpui::Window) -> Heights {
        let paddings_and_tabs = snapped(PADDING, window) * 2.0 + snapped(TAB_HEIGHT, window);
        let gap_above_rows = snapped(GAP_ABOVE_ROWS, window);
        let row_height = snapped(ROW_HEIGHT, window);
        let row_gap = snapped(ROW_GAP, window);
        let row_and_gap = row_height + row_gap;
        let height_with_one_row = paddings_and_tabs + gap_above_rows + row_height;
        let settings_box = snapped(HEIGHT, window)
            .min(room_in_window(window.viewport_size().height))
            .max(height_with_one_row);
        let below_tabs = settings_box - paddings_and_tabs;
        let rows_that_fit = (below_tabs - gap_above_rows + row_gap) / row_and_gap;
        let shown_row_count = (rows_that_fit as usize).max(1).min(rows.len());
        let selected = rows.iter().position(|row| row.is_selected).unwrap_or(0);
        let first_shown_row = (selected + 1).saturating_sub(shown_row_count);
        let rows_height = row_and_gap * shown_row_count - row_gap;
        let specimen =
            below_tabs - snapped(GAP_ABOVE_SPECIMEN, window) - gap_above_rows - rows_height;
        Heights {
            settings_box,
            specimen: (specimen >= snapped(LEAST_SPECIMEN_HEIGHT, window)).then_some(specimen),
            shown_rows: first_shown_row..first_shown_row + shown_row_count,
        }
    }
}

pub(super) fn drawn(
    settings_box: &View,
    box_width: Pixels,
    cut_off_side: Pixels,
    page_look: &PageLook,
    window: &gpui::Window,
) -> Div {
    let colours = &page_look.colours;
    let heights = Heights::around(&settings_box.rows, window);
    let inner_width = box_width - snapped(PADDING, window) * 2.0;
    let specimen = heights.specimen.map(|height| {
        let specimen_size = size(inner_width, height);
        drawn_specimen(&settings_box.specimen, specimen_size, page_look, window)
            .mt(GAP_ABOVE_SPECIMEN)
    });
    let narrowing_inset =
        (cut_off_side - snapped(PADDING, window)).max(snapped(NAME_PADDING, window));
    let rows = settings_box.rows[heights.shown_rows]
        .iter()
        .map(|row| drawn_row(row, narrowing_inset, colours));
    plain_box(box_width, colours, window)
        .h(heights.settings_box)
        .overflow_hidden()
        .p(PADDING)
        .child(drawn_tabs(
            settings_box.open_tab,
            inner_width,
            colours,
            window,
        ))
        .children(specimen)
        .child(
            div()
                .mt(GAP_ABOVE_ROWS)
                .flex()
                .flex_none()
                .flex_col()
                .gap(ROW_GAP)
                .children(rows),
        )
}

fn drawn_tabs(open_tab: Tab, width: Pixels, colours: &Colours, window: &gpui::Window) -> Div {
    let gap = snapped(TAB_GAP, window);
    let tab_width = (width + gap) / Tab::ALL.len() as f32 - gap;
    let has_pictures = tab_width >= snapped(LEAST_TAB_WIDTH_WITH_PICTURE, window);
    let tabs = Tab::ALL.map(|tab| {
        let picture = has_pictures.then(|| tab_picture(tab, colours));
        drawn_tab(tab, picture, tab == open_tab, colours)
    });
    div()
        .flex()
        .flex_none()
        .h(TAB_HEIGHT)
        .gap(TAB_GAP)
        .children(tabs)
}

fn drawn_tab(tab: Tab, picture: Option<Div>, is_open: bool, colours: &Colours) -> Div {
    let drawn = div()
        .flex_1()
        .flex()
        .items_center()
        .justify_center()
        .gap(TAB_PICTURE_GAP)
        .rounded(CORNER_RADIUS)
        .font_family(TAB_FONT)
        .text_size(TAB_NAME_SIZE)
        .text_color(colours.grey_text)
        .children(picture);
    let name = div().child(tab.name());
    match is_open {
        true => drawn
            .bg(Hsla::from(colours.grey_fill).opacity(OPEN_TAB_OPACITY))
            .child(name.text_color(colours.text)),
        false => drawn.child(name),
    }
}

fn tab_picture(tab: Tab, colours: &Colours) -> Div {
    match tab {
        Tab::Letters => div().text_size(TAB_LETTERS_SIZE).child(TAB_LETTERS),
        Tab::Lines => {
            let lines = TAB_LINE_WIDTHS
                .map(|width| div().w(width).h(TAB_LINE_HEIGHT).bg(colours.grey_text));
            div()
                .flex_none()
                .flex()
                .flex_col()
                .gap(TAB_LINE_GAP)
                .children(lines)
        }
        Tab::Page => {
            let lines = TAB_PAGE_LINE_WIDTHS
                .map(|width| div().w(width).h(TAB_PAGE_LINE_HEIGHT).bg(colours.grey_text));
            div()
                .flex_none()
                .w(TAB_PAGE_SIZE.width)
                .h(TAB_PAGE_SIZE.height)
                .flex()
                .flex_col()
                .justify_center()
                .gap(TAB_PAGE_LINE_GAP)
                .px(TAB_PAGE_PADDING)
                .border(TAB_PICTURE_EDGE)
                .border_color(colours.grey_text)
                .rounded(TAB_PAGE_CORNER_RADIUS)
                .children(lines)
        }
        Tab::Interface => {
            let opened_box = div()
                .w(TAB_BOX_SIZE.width)
                .h(TAB_BOX_SIZE.height)
                .rounded(TAB_BOX_CORNER_RADIUS)
                .bg(colours.grey_text);
            div()
                .flex_none()
                .w(TAB_WINDOW_SIZE.width)
                .h(TAB_WINDOW_SIZE.height)
                .flex()
                .items_center()
                .justify_center()
                .border(TAB_PICTURE_EDGE)
                .border_color(colours.grey_text)
                .rounded(TAB_WINDOW_CORNER_RADIUS)
                .child(opened_box)
        }
    }
}

fn drawn_specimen(
    specimen: &SpecimenView,
    specimen_size: Size<Pixels>,
    page_look: &PageLook,
    window: &gpui::Window,
) -> Div {
    let padding = whole(snapped(SPECIMEN_PADDING, window));
    let room_beside = |gap: Rems, length: Pixels| length - snapped(gap, window) * 2.0;
    let room = size(
        room_beside(GAP_AROUND_DRAWING.width, specimen_size.width),
        room_beside(GAP_AROUND_DRAWING.height, specimen_size.height),
    );
    let inside = match specimen {
        SpecimenView::Text {
            page,
            lines_to_mark,
            label,
        } => {
            let page = page.clone();
            let text = painted_page(
                move |left, top| page.moved_by(left + padding, top + padding),
                page_look,
            );
            div()
                .size_full()
                .relative()
                .child(text)
                .children(drawn_line_mark(
                    lines_to_mark,
                    padding,
                    specimen_size.height,
                    &page_look.colours,
                ))
                .children(
                    label
                        .as_ref()
                        .map(|label| drawn_corner_label(label, &page_look.colours)),
                )
        }
        SpecimenView::SmallWindow {
            page,
            window_size,
            mark,
            label,
        } => drawn_small_window(page, *window_size, mark, label, room, page_look),
        SpecimenView::Picture(file) => drawn_picture(file, room, page_look),
        SpecimenView::Interface { rows, label } => drawn_interface(
            rows,
            label,
            specimen_size.height,
            &page_look.colours,
            window,
        ),
    };
    div()
        .flex_none()
        .h(specimen_size.height)
        .flex()
        .items_center()
        .justify_center()
        .rounded(CORNER_RADIUS)
        .bg(page_look.colours.ground)
        .child(inside)
}

fn drawn_interface(
    rows: &[keys_box::Row],
    label: &str,
    specimen_height: Pixels,
    colours: &Colours,
    window: &gpui::Window,
) -> Div {
    let padding = snapped(VERTICAL_PADDING, window);
    let row_height = snapped(window::ROW_HEIGHT, window);
    let rows_that_fit = (specimen_height - padding * 2.0) / row_height;
    let shown_rows = &rows[..rows.len().min(rows_that_fit as usize)];
    let rows_end = padding + row_height * shown_rows.len();
    let label_top = specimen_height - snapped(LABEL_BOTTOM + LABEL_HEIGHT, window);
    let label = (rows_end <= label_top).then(|| drawn_corner_label(label, colours));
    div()
        .size_full()
        .relative()
        .py(VERTICAL_PADDING)
        .children(
            shown_rows
                .iter()
                .map(|row| drawn_keys_box::drawn_row(row, colours)),
        )
        .children(label)
}

fn drawn_line_mark(
    lines: &[LineToMark],
    padding: layout::Pixels,
    specimen_height: Pixels,
    colours: &Colours,
) -> Option<Div> {
    let edge = |height: layout::Pixels| px((height + padding).0.round());
    let line = lines
        .iter()
        .filter(|line| edge(line.heights.start) < specimen_height)
        .min_by_key(|line| {
            let (top, bottom) = (edge(line.heights.start), edge(line.heights.end));
            let is_cut_off = bottom > specimen_height;
            let distance = ((top + bottom - specimen_height) / 2.0).abs();
            (is_cut_off, !line.has_usual_spacing, distance)
        })?;
    let accent = Hsla::from(colours.accent);
    let top = edge(line.heights.start);
    let band = div()
        .absolute()
        .size_full()
        .bg(accent.opacity(MARK_OPACITY))
        .border_color(accent)
        .border_t_1()
        .border_b_1();
    let band_under_label = div()
        .absolute()
        .left_0()
        .right_0()
        .top(top)
        .h(edge(line.heights.end).min(specimen_height) - top)
        .flex()
        .items_center()
        .justify_end()
        .pr(LABEL_RIGHT)
        .child(band.left_0().top_0())
        .child(drawn_label(&line.label, colours));
    Some(band_under_label)
}

fn painted_page(
    page_at: impl Fn(layout::Pixels, layout::Pixels) -> Page + 'static,
    page_look: &PageLook,
) -> Canvas<()> {
    let page_look = page_look.clone();
    canvas(
        |_, _, _| {},
        move |bounds, (), window, cx| {
            let page = page_at(whole(bounds.left()), whole(bounds.top()));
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
    )
    .size_full()
}

fn whole(length: Pixels) -> layout::Pixels {
    layout::Pixels(f32::from(length).round())
}

fn share_that_fits(drawing_size: Size<Pixels>, room: Size<Pixels>) -> f32 {
    let across = room.width / drawing_size.width;
    let down = room.height / drawing_size.height;
    across.min(down)
}

fn drawn_picture(file: &PictureFile, room: Size<Pixels>, page_look: &PageLook) -> Div {
    let PictureSize { width, height } = file.size;
    let own_size = size(px(width.max(1) as f32), px(height.max(1) as f32));
    let share = share_that_fits(own_size, room).min(OWN_SIZE_SHARE);
    let href = file.href.clone();
    let page_look = page_look.clone();
    let painted = canvas(
        |_, _, _| {},
        move |bounds, (), window, _| {
            let PageLook {
                colours, pictures, ..
            } = &page_look;
            let bounds = Bounds::new(bounds.origin.map(|edge| edge.round()), bounds.size);
            page::paint_file(
                &href,
                bounds,
                colours.ground.into(),
                pictures,
                colours,
                window,
            );
        },
    );
    div()
        .flex_none()
        .w((own_size.width * share).round().max(px(1.0)))
        .h((own_size.height * share).round().max(px(1.0)))
        .child(painted.size_full())
}

fn drawn_small_window(
    page: &SharedPage,
    window_size: WindowSize,
    mark: &Mark,
    label: &str,
    room: Size<Pixels>,
    page_look: &PageLook,
) -> Div {
    let colours = &page_look.colours;
    let share = share_that_fits(
        size(px(window_size.width.0), px(window_size.height.0)),
        room,
    );
    let shrunk = |length: layout::Pixels| px((length.0 * share).round());
    let page = page.clone();
    let edge = div()
        .absolute()
        .inset(-EDGE_WIDTH)
        .border_1()
        .border_color(colours.grey_fill);
    div()
        .flex_none()
        .relative()
        .w(shrunk(window_size.width))
        .h(shrunk(window_size.height))
        .child(edge)
        .child(painted_page(
            move |left, top| page.small_drawing(share).moved_by(left, top),
            page_look,
        ))
        .children(drawn_mark(mark, label, shrunk, colours))
}

fn drawn_mark(
    mark: &Mark,
    label: &str,
    shrunk: impl Fn(layout::Pixels) -> Pixels,
    colours: &Colours,
) -> Vec<Div> {
    let accent = Hsla::from(colours.accent);
    let band = || {
        div()
            .absolute()
            .bg(accent.opacity(MARK_OPACITY))
            .border_color(accent)
    };
    let label_beside_band = div()
        .absolute()
        .left_full()
        .top_0()
        .bottom_0()
        .pl(LABEL_GAP)
        .flex()
        .items_center()
        .child(drawn_label(label, colours));
    match mark {
        Mark::Column(sides) => vec![
            band()
                .top_0()
                .bottom_0()
                .left(shrunk(sides.start) - EDGE_WIDTH)
                .w(shrunk(sides.end) - shrunk(sides.start) + EDGE_WIDTH * 2.0)
                .border_l_1()
                .border_r_1()
                .child(label_beside_band),
        ],
        Mark::MarginsAround(heights) => vec![
            band()
                .left_0()
                .right_0()
                .bottom_0()
                .top(shrunk(heights.end))
                .border_t_1(),
            band()
                .left_0()
                .right_0()
                .top_0()
                .h(shrunk(heights.start))
                .border_b_1()
                .child(label_beside_band),
        ],
    }
}

fn drawn_label(label: &str, colours: &Colours) -> Div {
    div()
        .flex_none()
        .h(LABEL_HEIGHT)
        .flex()
        .items_center()
        .px(LABEL_PADDING)
        .rounded(LABEL_CORNER_RADIUS)
        .bg(colours.accent)
        .text_color(colours.ground)
        .text_size(LABEL_TEXT_SIZE)
        .child(SharedString::new(label))
}

fn drawn_corner_label(label: &str, colours: &Colours) -> Div {
    drawn_label(label, colours)
        .absolute()
        .right(LABEL_RIGHT)
        .bottom(LABEL_BOTTOM)
}

fn drawn_row(row: &Row, narrowing_inset: Pixels, colours: &Colours) -> Div {
    let choices_together = |choices: Vec<Div>| {
        div()
            .h_full()
            .flex()
            .gap(CHOICE_GAP)
            .p(CHOICE_GAP)
            .rounded(CORNER_RADIUS)
            .bg(colours.ground)
            .children(choices)
    };
    let choices = row.choices.iter().map(|choice| match row.holds_fonts {
        true => drawn_choice(choice, name_in_its_font(choice), row, colours).min_w_0(),
        false => drawn_choice(choice, drawn_name(choice), row, colours),
    });
    let choices = choices_together(choices.collect()).flex_1();
    let choices = match row.holds_fonts {
        true => choices.min_w_0(),
        false => choices,
    };
    let book_choice = row.book_choice.as_ref().map(|choice| {
        choices_together(vec![drawn_choice(choice, drawn_name(choice), row, colours)])
            .w(BOOK_CHOICE_WIDTH)
            .mr(BOOK_CHOICE_GAP)
    });
    let name = match &row.narrowing {
        Some(narrowing) => drawn_narrowing(narrowing, colours).pl(narrowing_inset),
        None => div()
            .pl(NAME_PADDING)
            .text_color(match row.is_selected {
                true => colours.accent,
                false => colours.text,
            })
            .child(row.name),
    };
    div()
        .flex()
        .flex_none()
        .items_center()
        .h(ROW_HEIGHT)
        .child(name.w(NAME_WIDTH))
        .children(book_choice)
        .child(choices)
}

fn drawn_narrowing(narrowing: &Narrowing, colours: &Colours) -> Div {
    div()
        .flex()
        .items_center()
        .gap(NARROWING_GAP)
        .pr(NARROWING_GAP)
        .child(icons::drawn(
            Icon::Search,
            icon_colours(colours.grey_text, colours),
        ))
        .child(narrowing_text(narrowing, colours))
}

fn drawn_name(choice: &Choice) -> Div {
    div().child(SharedString::new(choice.name.as_str()))
}

fn name_in_its_font(choice: &Choice) -> Div {
    drawn_name(choice)
        .min_w_0()
        .px(FONT_NAME_PADDING)
        .truncate()
        .font_family(SharedString::new(choice.name.as_str()))
}

fn drawn_choice(choice: &Choice, name: Div, row: &Row, colours: &Colours) -> Div {
    let drawn = div()
        .flex_1()
        .flex()
        .items_center()
        .justify_center()
        .rounded(CHOICE_CORNER_RADIUS)
        .child(name);
    match (choice.is_chosen, row.is_selected) {
        (true, true) => drawn.bg(colours.accent).text_color(colours.ground),
        (true, false) => drawn.bg(colours.grey_fill).text_color(colours.text),
        (false, _) => drawn.text_color(colours.grey_text),
    }
}
