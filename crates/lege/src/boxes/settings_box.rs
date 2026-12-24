use std::ops::Range;

use content::{PictureFile, PictureSize};
use gpui::{
    Bounds, Canvas, ContentMask, Div, Hsla, ParentElement, Pixels, SharedString, Size, Styled,
    canvas, div, px, size,
};
use laid_out_book::SharedPage;
use layout::pages::Page;
use session::WindowSize;
use session::keys_box;
use session::narrowed_rows::Narrowing;
use session::settings_box::{Choice, LineToMark, Mark, Row, SpecimenView, Tab, View};

use super::{
    VERTICAL_PADDING, icon_colours, keys_box as drawn_keys_box, narrowing_text, plain_box,
};
use crate::icons::{self, Icon};
use crate::page::{self, Highlights};
use crate::theme::Colours;
use crate::window::{self, PageLook};

const HEIGHT: Pixels = px(408.0);
const PADDING: Pixels = px(12.0);
const CORNER_RADIUS: Pixels = px(6.0);
const TAB_HEIGHT: Pixels = px(40.0);
const TAB_GAP: Pixels = px(4.0);
const TAB_PICTURE_GAP: Pixels = px(10.0);
const TAB_FONT: &str = "Literata";
const TAB_NAME_SIZE: Pixels = px(16.0);
const TAB_LETTERS: &str = "Aa";
const TAB_LETTERS_SIZE: Pixels = px(19.0);
const TAB_PAGE_SIZE: Size<Pixels> = size(px(15.0), px(19.0));
const TAB_PAGE_CORNER_RADIUS: Pixels = px(2.5);
const TAB_PAGE_PADDING: Pixels = px(2.0);
const TAB_PAGE_LINE_WIDTHS: [Pixels; 3] = [px(9.0), px(9.0), px(6.0)];
const TAB_PAGE_LINE_HEIGHT: Pixels = px(1.0);
const TAB_PAGE_LINE_GAP: Pixels = px(3.0);
const TAB_LINE_WIDTHS: [Pixels; 3] = [px(19.0), px(19.0), px(12.0)];
const TAB_LINE_HEIGHT: Pixels = px(1.0);
const TAB_LINE_GAP: Pixels = px(5.0);
const LEAST_TAB_WIDTH_WITH_PICTURE: Pixels = px(110.0);
const TAB_WINDOW_SIZE: Size<Pixels> = size(px(21.0), px(16.0));
const TAB_WINDOW_CORNER_RADIUS: Pixels = px(3.0);
const TAB_BOX_SIZE: Size<Pixels> = size(px(11.0), px(7.0));
const TAB_BOX_CORNER_RADIUS: Pixels = px(1.0);
const OPEN_TAB_OPACITY: f32 = 0.5;
const GAP_ABOVE_SPECIMEN: Pixels = px(10.0);
const LEAST_SPECIMEN_HEIGHT: Pixels = px(24.0);
const SPECIMEN_PADDING: Pixels = px(22.0);
const GAP_AROUND_DRAWING: Size<Pixels> = size(px(44.0), px(14.0));
const OWN_SIZE_SHARE: f32 = 1.0;
const EDGE_WIDTH: Pixels = px(1.0);
const MARK_OPACITY: f32 = 0.14;
const LABEL_HEIGHT: Pixels = px(20.0);
const LABEL_TEXT_SIZE: Pixels = px(13.0);
const LABEL_PADDING: Pixels = px(7.0);
const LABEL_GAP: Pixels = px(4.0);
const LABEL_CORNER_RADIUS: Pixels = px(3.0);
const LABEL_RIGHT: Pixels = px(8.0);
const LABEL_BOTTOM: Pixels = px(8.0);
const GAP_ABOVE_ROWS: Pixels = px(12.0);
const ROW_HEIGHT: Pixels = px(32.0);
const ROW_GAP: Pixels = px(4.0);
const NAME_WIDTH: Pixels = px(106.0);
const NAME_PADDING: Pixels = px(10.0);
const NARROWING_GAP: Pixels = px(6.0);
const FONT_NAME_PADDING: Pixels = px(4.0);
const BOOK_CHOICE_WIDTH: Pixels = px(92.0);
const BOOK_CHOICE_GAP: Pixels = px(6.0);
const CHOICE_GAP: Pixels = px(2.0);
const CHOICE_CORNER_RADIUS: Pixels = px(4.0);

struct Heights {
    settings_box: Pixels,
    specimen: Option<Pixels>,
    shown_rows: Range<usize>,
}

impl Heights {
    fn within(highest: Pixels, rows: &[Row]) -> Heights {
        let settings_box = HEIGHT.min(highest);
        let below_tabs = settings_box - PADDING * 2.0 - TAB_HEIGHT;
        let rows_that_fit = (below_tabs - GAP_ABOVE_ROWS + ROW_GAP) / (ROW_HEIGHT + ROW_GAP);
        let shown_row_count = (rows_that_fit as usize).max(1).min(rows.len());
        let selected = rows.iter().position(|row| row.is_selected).unwrap_or(0);
        let first_shown_row = (selected + 1).saturating_sub(shown_row_count);
        let rows_height = (ROW_HEIGHT + ROW_GAP) * shown_row_count - ROW_GAP;
        let specimen = below_tabs - GAP_ABOVE_SPECIMEN - GAP_ABOVE_ROWS - rows_height;
        Heights {
            settings_box,
            specimen: (specimen >= LEAST_SPECIMEN_HEIGHT).then_some(specimen),
            shown_rows: first_shown_row..first_shown_row + shown_row_count,
        }
    }
}

pub(super) fn drawn(settings_box: &View, page_look: &PageLook, highest: Pixels) -> Div {
    let colours = &page_look.colours;
    let width = px(settings_box.width.0);
    let heights = Heights::within(highest, &settings_box.rows);
    let specimen = heights.specimen.map(|height| {
        let specimen_size = size((width - PADDING * 2.0).max(Pixels::ZERO), height);
        drawn_specimen(&settings_box.specimen, specimen_size, page_look).mt(GAP_ABOVE_SPECIMEN)
    });
    let rows = settings_box.rows[heights.shown_rows]
        .iter()
        .map(|row| drawn_row(row, colours));
    plain_box(width, colours)
        .h(heights.settings_box)
        .overflow_hidden()
        .p(PADDING)
        .child(drawn_tabs(
            settings_box.open_tab,
            width - PADDING * 2.0,
            colours,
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

fn drawn_tabs(open_tab: Tab, width: Pixels, colours: &Colours) -> Div {
    let tab_width = (width + TAB_GAP) / Tab::ALL.len() as f32 - TAB_GAP;
    let tabs = Tab::ALL.map(|tab| {
        let picture =
            (tab_width >= LEAST_TAB_WIDTH_WITH_PICTURE).then(|| tab_picture(tab, colours));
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
        .min_w_0()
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
                .border_1()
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
                .border_1()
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
) -> Div {
    let inside = match specimen {
        SpecimenView::Text {
            page,
            lines_to_mark,
            label,
        } => {
            let page = page.clone();
            let text = painted_page(
                move |left, top| {
                    page.moved_by(
                        left + whole(SPECIMEN_PADDING),
                        top + whole(SPECIMEN_PADDING),
                    )
                },
                page_look,
            );
            div()
                .size_full()
                .relative()
                .child(text)
                .children(drawn_line_mark(
                    lines_to_mark,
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
        } => drawn_small_window(page, *window_size, mark, label, specimen_size, page_look),
        SpecimenView::Picture(file) => drawn_picture(file, specimen_size, page_look),
        SpecimenView::Interface { rows, label } => {
            drawn_interface(rows, label, specimen_size, &page_look.colours)
        }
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
    specimen_size: Size<Pixels>,
    colours: &Colours,
) -> Div {
    let rows_that_fit = (specimen_size.height - VERTICAL_PADDING * 2.0) / window::ROW_HEIGHT;
    let shown_rows = &rows[..rows.len().min(rows_that_fit as usize)];
    let rows_end = VERTICAL_PADDING + window::ROW_HEIGHT * shown_rows.len();
    let label_top = specimen_size.height - LABEL_BOTTOM - LABEL_HEIGHT;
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
    specimen_height: Pixels,
    colours: &Colours,
) -> Option<Div> {
    let edge = |height: layout::Pixels| px(whole(px(height.0) + SPECIMEN_PADDING).0);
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
        .left_0()
        .right_0()
        .top(top)
        .h(edge(line.heights.end).min(specimen_height) - top)
        .bg(accent.opacity(MARK_OPACITY))
        .border_color(accent)
        .border_t_1()
        .border_b_1()
        .flex()
        .items_center()
        .justify_end()
        .pr(LABEL_RIGHT)
        .child(drawn_label(&line.label, colours));
    Some(band)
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

fn share_that_fits(drawing_size: Size<Pixels>, specimen_size: Size<Pixels>) -> f32 {
    let share_of =
        |room: Pixels, gap: Pixels, length: Pixels| (room - gap * 2.0).max(px(1.0)) / length;
    let across = share_of(
        specimen_size.width,
        GAP_AROUND_DRAWING.width,
        drawing_size.width,
    );
    let down = share_of(
        specimen_size.height,
        GAP_AROUND_DRAWING.height,
        drawing_size.height,
    );
    across.min(down)
}

fn drawn_picture(file: &PictureFile, specimen_size: Size<Pixels>, page_look: &PageLook) -> Div {
    let PictureSize { width, height } = file.size;
    let own_size = size(px(width.max(1) as f32), px(height.max(1) as f32));
    let share = share_that_fits(own_size, specimen_size).min(OWN_SIZE_SHARE);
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
    specimen_size: Size<Pixels>,
    page_look: &PageLook,
) -> Div {
    let colours = &page_look.colours;
    let share = share_that_fits(
        size(px(window_size.width.0), px(window_size.height.0)),
        specimen_size,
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

fn drawn_row(row: &Row, colours: &Colours) -> Div {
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
    let choices = row.choices.iter().map(|choice| {
        let name = match row.holds_fonts {
            true => name_in_its_font(choice),
            false => drawn_name(choice),
        };
        drawn_choice(choice, name, row, colours)
    });
    let book_choice = row.book_choice.as_ref().map(|choice| {
        choices_together(vec![drawn_choice(choice, drawn_name(choice), row, colours)])
            .flex_none()
            .w(BOOK_CHOICE_WIDTH)
            .mr(BOOK_CHOICE_GAP)
    });
    let name = match &row.narrowing {
        Some(narrowing) => drawn_narrowing(narrowing, colours),
        None => div()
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
        .child(name.flex_none().w(NAME_WIDTH).pl(NAME_PADDING))
        .children(book_choice)
        .child(choices_together(choices.collect()).flex_1().min_w_0())
}

fn drawn_narrowing(narrowing: &Narrowing, colours: &Colours) -> Div {
    let text = div()
        .flex_1()
        .min_w_0()
        .overflow_hidden()
        .flex()
        .justify_end()
        .child(narrowing_text(narrowing, colours).flex_none().mr_auto());
    div()
        .flex()
        .items_center()
        .gap(NARROWING_GAP)
        .pr(NARROWING_GAP)
        .child(icons::drawn(
            Icon::Search,
            icon_colours(colours.grey_text, colours),
        ))
        .child(text)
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
        .min_w_0()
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
