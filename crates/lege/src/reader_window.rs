use std::collections::HashMap;
use std::time::{Instant, SystemTime};

use content::PictureHref;
use gpui::{
    AppContext, Bounds, ContentMask, Context, Corners, Div, FocusHandle, Hsla, InteractiveElement,
    IntoElement, KeyDownEvent, ParentElement, Render, SharedString, Size, Styled, Task, TextAlign,
    Window, canvas, div, fill, point, px, size,
};
use layout::{Line, Mark, Page, Pixels, Tone, marks_of};
use session::{CommandBox, Event, Key, KeyHint, Match, Session, Time, View, WindowSize};

use crate::boxes::box_over_the_dimmed_page;
use crate::fonts::INTERFACE_FONT_FAMILY;
use crate::gpui_measurer::{GpuiMeasurer, text_run};
use crate::pictures::{LoadedPicture, decode};
use crate::theme::Colours;

pub struct ReaderWindow {
    session: Session,
    focus_handle: FocusHandle,
    viewport_size: Option<Size<gpui::Pixels>>,
    pictures: HashMap<PictureHref, LoadedPicture>,
    clock: Clock,
    wake: Option<Task<()>>,
}

struct Clock {
    started: Instant,
    wall_clock_at_start: SystemTime,
}

impl Clock {
    fn time(&self, cx: &gpui::App) -> Time {
        let monotonic = cx.background_executor().now();
        Time {
            monotonic,
            wall_clock: self.wall_clock_at_start
                + monotonic.saturating_duration_since(self.started),
        }
    }
}

impl ReaderWindow {
    pub fn new(session: Session, window: &mut Window, cx: &mut Context<Self>) -> ReaderWindow {
        let focus_handle = cx.focus_handle();
        focus_handle.focus(window, cx);
        window.set_window_title(session.view().title);
        let reader = cx.weak_entity();
        window.on_window_should_close(cx, move |window, cx| {
            reader
                .update(cx, |reader, cx| {
                    reader.handle(Event::CloseRequested, window, cx);
                })
                .ok();
            false
        });
        ReaderWindow {
            session,
            focus_handle,
            viewport_size: None,
            pictures: HashMap::new(),
            clock: Clock {
                started: cx.background_executor().now(),
                wall_clock_at_start: SystemTime::now(),
            },
            wake: None,
        }
    }

    pub fn view(&self) -> View<'_> {
        self.session.view()
    }

    fn handle(&mut self, event: Event, window: &mut Window, cx: &mut Context<Self>) {
        let changes_nothing_to_draw = matches!(event, Event::Wake);
        let response = self.session.handle(event, self.clock.time(cx));
        for job in response.jobs {
            let text_system = cx.text_system().clone();
            let work = cx.background_spawn(async move { job.run(&GpuiMeasurer::new(text_system)) });
            cx.spawn_in(window, async move |reader, cx| {
                let result = work.await;
                reader
                    .update_in(cx, |reader, window, cx| {
                        reader.handle(Event::WorkFinished(result), window, cx);
                    })
                    .ok();
            })
            .detach();
        }
        if let Some(wake_at) = response.wake_at {
            let wait = wake_at.saturating_duration_since(cx.background_executor().now());
            let timer = cx.background_executor().timer(wait);
            self.wake = Some(cx.spawn_in(window, async move |reader, cx| {
                timer.await;
                reader
                    .update_in(cx, |reader, window, cx| {
                        reader.handle(Event::Wake, window, cx);
                    })
                    .ok();
            }));
        }
        if response.should_quit {
            window.remove_window();
        }
        if !changes_nothing_to_draw {
            cx.notify();
        }
    }

    fn on_key_down(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let modifiers = event.keystroke.modifiers;
        if modifiers.alt || modifiers.platform {
            return;
        }
        let key = if modifiers.control {
            only_character_of(&event.keystroke.key).map(Key::Control)
        } else {
            match event.keystroke.key.as_str() {
                NAME_OF_THE_ENTER_KEY => Some(Key::Enter),
                NAME_OF_THE_TAB_KEY => Some(Key::Tab),
                NAME_OF_THE_BACKSPACE_KEY => Some(Key::Backspace),
                NAME_OF_THE_ESCAPE_KEY => Some(Key::Escape),
                _ => event
                    .keystroke
                    .key_char
                    .as_deref()
                    .and_then(only_character_of)
                    .map(Key::Character),
            }
        };
        if let Some(key) = key {
            self.handle(Event::Key(key), window, cx);
        }
    }

    fn follow_window_size(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let viewport_size = window.viewport_size();
        if self.viewport_size == Some(viewport_size) {
            return;
        }
        self.viewport_size = Some(viewport_size);
        let window_size = WindowSize {
            width: Pixels(f32::from(viewport_size.width)),
            height: Pixels(f32::from(viewport_size.height)),
        };
        self.handle(Event::Resized(window_size), window, cx);
    }
}

const NAME_OF_THE_ENTER_KEY: &str = "enter";
const NAME_OF_THE_TAB_KEY: &str = "tab";
const NAME_OF_THE_BACKSPACE_KEY: &str = "backspace";
const NAME_OF_THE_ESCAPE_KEY: &str = "escape";

fn only_character_of(typed: &str) -> Option<char> {
    let mut characters = typed.chars();
    match (characters.next(), characters.next()) {
        (Some(character), None) => Some(character),
        _ => None,
    }
}

impl ReaderWindow {
    fn keep_the_pictures_of_the_page(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let hrefs_on_the_page: Vec<PictureHref> = self
            .session
            .view()
            .page
            .map(|page| {
                page.pictures
                    .iter()
                    .map(|picture| picture.href.clone())
                    .collect()
            })
            .unwrap_or_default();
        let hrefs_off_the_page: Vec<PictureHref> = self
            .pictures
            .keys()
            .filter(|href| !hrefs_on_the_page.contains(href))
            .cloned()
            .collect();
        for href in hrefs_off_the_page {
            if let Some(LoadedPicture::Ready(picture)) = self.pictures.remove(&href)
                && let Err(error) = window.drop_image(picture)
            {
                eprintln!("lege: a picture was not dropped: {error}");
            }
        }
        for href in hrefs_on_the_page {
            if self.pictures.contains_key(&href) {
                continue;
            }
            let Some(pictures_of_book) = self.session.pictures() else {
                continue;
            };
            self.pictures.insert(href.clone(), LoadedPicture::Loading);
            let svg_renderer = cx.svg_renderer();
            let href_to_load = href.clone();
            let work = cx.background_spawn(async move {
                pictures_of_book
                    .bytes_of(&href_to_load)
                    .and_then(|bytes| decode(bytes, svg_renderer))
            });
            cx.spawn_in(window, async move |reader, cx| {
                let decoded = work.await;
                reader
                    .update_in(cx, |reader, _, cx| {
                        if let Some(picture) = reader.pictures.get_mut(&href) {
                            *picture = decoded.map_or(LoadedPicture::Failed, LoadedPicture::Ready);
                            cx.notify();
                        }
                    })
                    .ok();
            })
            .detach();
        }
    }
}

impl Render for ReaderWindow {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.follow_window_size(window, cx);
        self.keep_the_pictures_of_the_page(window, cx);
        let view = self.session.view();
        let colours = Colours::of(view.theme);
        let page = view.page.cloned();
        let matches_on_the_page = view.matches_on_the_page.to_vec();
        let current_match = view.current_match.cloned();
        let empty_window = view
            .hints_of_the_empty_window
            .map(|hints| empty_window(hints, &colours));
        let command_box = view
            .command_box
            .map(|command_box| command_box_at_the_bottom_centre(command_box, &colours));
        let window_width = window.viewport_size().width;
        let shown_box = view
            .shown_box
            .map(|shown_box| box_over_the_dimmed_page(shown_box, &colours, window_width));
        let pending_key_and_count = view
            .pending_key_and_count
            .map(|shown| pending_key_in_the_bottom_right_corner(shown, &colours));
        let pictures = self.pictures.clone();
        div()
            .size_full()
            .relative()
            .bg(colours.ground)
            .font_family(INTERFACE_FONT_FAMILY)
            .text_size(px(INTERFACE_TEXT_SIZE))
            .track_focus(&self.focus_handle)
            .on_key_down(cx.listener(Self::on_key_down))
            .child(
                canvas(
                    |_, _, _| {},
                    move |_, _, window, cx| {
                        if let Some(page) = &page {
                            let marks = MarksOnThePage::of(
                                page,
                                &matches_on_the_page,
                                current_match.as_ref(),
                                cx,
                            );
                            paint_page(page, &marks, &pictures, &colours, window, cx);
                        }
                    },
                )
                .size_full(),
            )
            .children(empty_window)
            .children(shown_box)
            .children(command_box)
            .children(pending_key_and_count)
    }
}

const INTERFACE_TEXT_SIZE: f32 = 14.0;
const HEIGHT_OF_A_ROW_IN_TEXT_SIZES: f32 = 2.0;
const WIDTH_OF_THE_KEY_OF_A_HINT: f32 = 28.0;
const COMMAND_BOX_ABOVE_THE_BOTTOM: f32 = 24.0;
const PADDING_AT_THE_SIDES_OF_THE_COMMAND_BOX: f32 = 12.0;
const LEAST_WIDTH_OF_THE_COMMAND_BOX: f32 = 280.0;
const GAP_BETWEEN_THE_TYPED_TEXT_AND_THE_REASON: f32 = 24.0;
const WIDTH_OF_THE_TEXT_CURSOR: f32 = 1.0;
const PENDING_KEY_FROM_THE_RIGHT_EDGE: f32 = 24.0;
const PADDING_AT_THE_SIDES_OF_THE_PENDING_KEY: f32 = 8.0;

pub(crate) fn height_of_a_row() -> gpui::Pixels {
    px(INTERFACE_TEXT_SIZE * HEIGHT_OF_A_ROW_IN_TEXT_SIZES)
}

fn empty_window(hints: &[KeyHint], colours: &Colours) -> Div {
    let rows = hints.iter().map(|hint| {
        div()
            .flex()
            .items_center()
            .h(height_of_a_row())
            .child(
                div()
                    .w(px(WIDTH_OF_THE_KEY_OF_A_HINT))
                    .text_color(colours.text)
                    .child(hint.key),
            )
            .child(
                div()
                    .text_color(colours.grey_text)
                    .child(hint.what_the_key_does),
            )
    });
    div()
        .absolute()
        .inset_0()
        .flex()
        .items_center()
        .justify_center()
        .child(div().flex().flex_col().children(rows))
}

fn command_box_at_the_bottom_centre(command_box: CommandBox<'_>, colours: &Colours) -> Div {
    let words = match command_box {
        CommandBox::Command {
            typed,
            rest_of_the_name,
        } => div()
            .flex()
            .items_center()
            .child(typed_text(typed, colours))
            .child(
                div()
                    .w(px(WIDTH_OF_THE_TEXT_CURSOR))
                    .h(px(INTERFACE_TEXT_SIZE))
                    .bg(colours.text),
            )
            .child(
                div()
                    .text_color(colours.grey_text)
                    .child(SharedString::new(rest_of_the_name)),
            ),
        CommandBox::Message { words } => div()
            .text_color(colours.text)
            .child(SharedString::new(words)),
        CommandBox::Search {
            typed,
            number_of_the_current_match,
            match_count,
        } => div()
            .flex()
            .flex_1()
            .items_center()
            .justify_between()
            .gap(px(GAP_BETWEEN_THE_TYPED_TEXT_AND_THE_REASON))
            .child(typed_text(typed, colours))
            .child(
                div()
                    .whitespace_nowrap()
                    .text_color(colours.grey_text)
                    .child(SharedString::from(format!(
                        "{number_of_the_current_match} of {match_count}"
                    ))),
            ),
        CommandBox::Error { typed, reason } => div()
            .flex()
            .flex_1()
            .items_center()
            .justify_between()
            .gap(px(GAP_BETWEEN_THE_TYPED_TEXT_AND_THE_REASON))
            .children(typed.map(|typed| typed_text(typed, colours)))
            .child(
                div()
                    .text_color(colours.error)
                    .child(SharedString::new(reason)),
            ),
    };
    div()
        .absolute()
        .left_0()
        .right_0()
        .bottom(px(COMMAND_BOX_ABOVE_THE_BOTTOM))
        .flex()
        .justify_center()
        .child(
            div()
                .flex()
                .items_center()
                .h(height_of_a_row())
                .min_w(px(LEAST_WIDTH_OF_THE_COMMAND_BOX))
                .px(px(PADDING_AT_THE_SIDES_OF_THE_COMMAND_BOX))
                .bg(colours.box_fill)
                .border_1()
                .border_color(colours.hairline)
                .child(words),
        )
}

fn typed_text(typed: &str, colours: &Colours) -> Div {
    div()
        .whitespace_nowrap()
        .text_color(colours.text)
        .child(SharedString::new(typed))
}

fn pending_key_in_the_bottom_right_corner(pending_key_and_count: &str, colours: &Colours) -> Div {
    div()
        .absolute()
        .right(px(PENDING_KEY_FROM_THE_RIGHT_EDGE))
        .bottom(px(COMMAND_BOX_ABOVE_THE_BOTTOM))
        .flex()
        .items_center()
        .justify_center()
        .h(height_of_a_row())
        .min_w(height_of_a_row())
        .px(px(PADDING_AT_THE_SIDES_OF_THE_PENDING_KEY))
        .bg(colours.box_fill)
        .border_1()
        .border_color(colours.hairline)
        .text_color(colours.text)
        .child(SharedString::new(pending_key_and_count))
}

#[derive(Default)]
struct MarksOnThePage {
    of_the_other_matches: Vec<Mark>,
    of_the_current_match: Vec<Mark>,
}

impl MarksOnThePage {
    fn of(
        page: &Page,
        matches_on_the_page: &[Match],
        current_match: Option<&Match>,
        cx: &gpui::App,
    ) -> MarksOnThePage {
        let mut marks = MarksOnThePage::default();
        if matches_on_the_page.is_empty() {
            return marks;
        }
        let measurer = GpuiMeasurer::new(cx.text_system().clone());
        for found in matches_on_the_page {
            let marks_of_the_match = marks_of(page, &found.characters, &measurer);
            if current_match == Some(found) {
                marks.of_the_current_match.extend(marks_of_the_match);
            } else {
                marks.of_the_other_matches.extend(marks_of_the_match);
            }
        }
        marks
    }
}

fn bounds_of(mark: &Mark) -> Bounds<gpui::Pixels> {
    Bounds::new(
        point(px(mark.left.0), px(mark.top.0)),
        size(px(mark.width.0), px(mark.height.0)),
    )
}

fn paint_page(
    page: &Page,
    marks: &MarksOnThePage,
    pictures: &HashMap<PictureHref, LoadedPicture>,
    colours: &Colours,
    window: &mut Window,
    cx: &mut gpui::App,
) {
    let colour_of_the_tone = |tone: Tone| colours.color_of(tone);
    let colour_of_the_ground = |_: Tone| Hsla::from(colours.ground);
    for mark in &marks.of_the_other_matches {
        window.paint_quad(fill(bounds_of(mark), colours.other_matches));
    }
    for line in &page.lines {
        paint_line(line, &colour_of_the_tone, window, cx);
    }
    for mark in &marks.of_the_current_match {
        let bounds = bounds_of(mark);
        window.paint_quad(fill(bounds, colours.accent));
        window.with_content_mask(Some(ContentMask { bounds }), |window| {
            for line in page.lines.iter().filter(|line| line.top == mark.top) {
                paint_line(line, &colour_of_the_ground, window, cx);
            }
        });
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
                window.paint_quad(fill(bounds, colours.dimming_of_a_picture()));
            }
            Some(LoadedPicture::Failed) => {
                if let Some(description) = &picture.description_if_it_cannot_be_shown {
                    paint_line(description, &colour_of_the_tone, window, cx);
                }
            }
            Some(LoadedPicture::Loading) | None => {}
        }
    }
}

const FIRST_FRAME: usize = 0;

fn paint_line(
    line: &Line,
    colour_of: &dyn Fn(Tone) -> Hsla,
    window: &mut Window,
    cx: &mut gpui::App,
) {
    for word in &line.words {
        let run = text_run(&word.text, word.style, colour_of(word.style.tone));
        let shaped = window.text_system().shape_line(
            SharedString::new(word.text.as_str()),
            px(word.style.size.0),
            &[run],
            None,
        );
        let origin = point(px(word.left.0), px(line.top.0));
        let painted = shaped.paint(origin, px(line.height.0), TextAlign::Left, None, window, cx);
        if let Err(error) = painted {
            eprintln!("lege: a word was not painted: {error}");
        }
    }
}
