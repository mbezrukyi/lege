use std::cell::RefCell;
use std::collections::HashMap;
use std::ops::Range;
use std::rc::Rc;
use std::time::{Instant, SystemTime};

use content::{CharacterCount, PictureHref};
use gpui::{
    AppContext, Bounds, ClipboardItem, ContentMask, Context, Corners, DecorationRun, Div,
    FocusHandle, Hsla, InteractiveElement, IntoElement, KeyDownEvent, MouseButton, MouseDownEvent,
    MouseMoveEvent, MouseUpEvent, ParentElement, Render, ScrollDelta, ScrollEvent, SharedString,
    Size, Styled, Task, TextAlign, TextRun, Window, canvas, div, fill, font, point, px, rems, size,
};
use layout::{Line, Mark, Page, Pixels, Tone, Word, marks_of};
use session::{
    CommandBox, Event, Key, KeyHeldWithTheWheel, KeyHint, LinkLabel, Match, NotchCount, Pictures,
    PointInTheWindow, PressCount, Session, Time, View, WheelDirection, WindowSize,
};

use crate::SignalsOfLaidOutBooks;
use crate::boxes::box_over_the_dimmed_page;
use crate::fonts::Fonts;
use crate::gpui_measurer::{GpuiMeasurer, text_run};
use crate::pictures::{LoadedPicture, decode};
use crate::shaped_words::ShapedWords;
use crate::theme::Colours;

pub struct ReaderWindow {
    session: Session,
    focus_handle: FocusHandle,
    viewport_size: Option<Size<gpui::Pixels>>,
    pictures: HashMap<PictureHref, LoadedPicture>,
    book_of_the_pictures: Option<Pictures>,
    shown_title: String,
    clock: Clock,
    wake: Option<Task<()>>,
    notches_of_the_wheel_not_yet_whole: f32,
    shaped_words: Rc<RefCell<ShapedWords>>,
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
    pub fn new(
        session: Session,
        SignalsOfLaidOutBooks(signals): SignalsOfLaidOutBooks,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> ReaderWindow {
        cx.spawn_in(window, async move |reader, cx| {
            while signals.recv().await.is_ok() {
                let is_window_open = reader
                    .update_in(cx, |reader, window, cx| {
                        reader.handle(Event::LaidOutBookHasSomethingNew, window, cx);
                    })
                    .is_ok();
                if !is_window_open {
                    break;
                }
            }
        })
        .detach();
        let focus_handle = cx.focus_handle();
        focus_handle.focus(window, cx);
        let shown_title = session.view().title.to_string();
        window.set_window_title(&shown_title);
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
            book_of_the_pictures: None,
            shown_title,
            clock: Clock {
                started: cx.background_executor().now(),
                wall_clock_at_start: SystemTime::now(),
            },
            wake: None,
            notches_of_the_wheel_not_yet_whole: 0.0,
            shaped_words: Rc::default(),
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
            let fonts = Fonts::of(self.session.view().settings);
            let work = cx.background_spawn(async move {
                job.run(&GpuiMeasurer::new(text_system, fonts.of_the_page))
            });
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
        if let Some(web_address) = response.web_address_to_open {
            cx.open_url(&web_address.0);
        }
        if let Some(text) = response.text_to_copy {
            cx.write_to_clipboard(ClipboardItem::new_string(text));
        }
        let title = self.session.view().title;
        if title != self.shown_title {
            self.shown_title = title.to_string();
            window.set_window_title(&self.shown_title);
        }
        if response.should_toggle_fullscreen {
            window.toggle_fullscreen();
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

    fn on_mouse_down(
        &mut self,
        event: &MouseDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let pressed = Event::MousePressed {
            point: point_in_the_window(event.position),
            press_count: PressCount(event.click_count),
        };
        self.handle(pressed, window, cx);
    }

    fn on_mouse_move(
        &mut self,
        event: &MouseMoveEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if event.pressed_button != Some(MouseButton::Left) {
            return;
        }
        let moved = Event::MouseMovedWhilePressed(point_in_the_window(event.position));
        self.handle(moved, window, cx);
    }

    fn on_mouse_up(&mut self, event: &MouseUpEvent, window: &mut Window, cx: &mut Context<Self>) {
        let released = Event::MouseReleased(point_in_the_window(event.position));
        self.handle(released, window, cx);
    }

    fn on_scroll(&mut self, event: &ScrollEvent, window: &mut Window, cx: &mut Context<Self>) {
        let notches_turned_away_from_the_user = match event.delta {
            ScrollDelta::Lines(lines) => lines.y / LINES_OF_A_NOTCH,
            ScrollDelta::Pixels(pixels) => f32::from(pixels.y) / PIXELS_OF_A_NOTCH,
        };
        let is_the_direction_kept =
            notches_turned_away_from_the_user * self.notches_of_the_wheel_not_yet_whole >= 0.0;
        if !is_the_direction_kept {
            self.notches_of_the_wheel_not_yet_whole = 0.0;
        }
        self.notches_of_the_wheel_not_yet_whole += notches_turned_away_from_the_user;
        let whole_notches = self.notches_of_the_wheel_not_yet_whole.trunc();
        if whole_notches == 0.0 {
            return;
        }
        self.notches_of_the_wheel_not_yet_whole -= whole_notches;
        let turned = Event::WheelTurned {
            direction: if whole_notches > 0.0 {
                WheelDirection::AwayFromTheUser
            } else {
                WheelDirection::TowardsTheUser
            },
            notches: NotchCount(whole_notches.abs() as usize),
            held_key: if event.modifiers.control {
                KeyHeldWithTheWheel::Control
            } else {
                KeyHeldWithTheWheel::None
            },
        };
        self.handle(turned, window, cx);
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

fn point_in_the_window(position: gpui::Point<gpui::Pixels>) -> PointInTheWindow {
    PointInTheWindow {
        left: Pixels(f32::from(position.x)),
        top: Pixels(f32::from(position.y)),
    }
}

const LINES_OF_A_NOTCH: f32 = 3.0;
const PIXELS_OF_A_NOTCH: f32 = 60.0;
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
        let book_of_the_page = self.session.pictures();
        let is_the_book_of_the_pictures = match (&self.book_of_the_pictures, &book_of_the_page) {
            (Some(of_the_pictures), Some(of_the_page)) => {
                of_the_pictures.are_of_the_same_book_as(of_the_page)
            }
            (None, None) => true,
            (Some(_), None) | (None, Some(_)) => false,
        };
        self.book_of_the_pictures = book_of_the_page;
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
            .filter(|href| !is_the_book_of_the_pictures || !hrefs_on_the_page.contains(href))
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
        let colours = Colours::of(view.theme, view.settings);
        let fonts = Fonts::of(view.settings);
        window.set_rem_size(px(view.settings.interface_text_size.0));
        let page = view.page.cloned();
        let matches_on_the_page = view.matches_on_the_page.to_vec();
        let current_match = view.current_match.cloned();
        let link_labels = view.link_labels.map(<[LinkLabel]>::to_vec);
        let cursor = view.cursor.clone();
        let selection = view.selection.clone();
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
        let shaped_words = self.shaped_words.clone();
        div()
            .size_full()
            .relative()
            .bg(colours.ground)
            .font_family(fonts.interface.clone())
            .text_size(rems(INTERFACE_TEXT_SIZE_IN_REMS))
            .track_focus(&self.focus_handle)
            .on_key_down(cx.listener(Self::on_key_down))
            .on_mouse_down(MouseButton::Left, cx.listener(Self::on_mouse_down))
            .on_mouse_move(cx.listener(Self::on_mouse_move))
            .on_mouse_up(MouseButton::Left, cx.listener(Self::on_mouse_up))
            .on_scroll(cx.listener(Self::on_scroll))
            .child(
                canvas(
                    |_, _, _| {},
                    move |bounds_of_the_window, _, window, cx| {
                        if let Some(page) = &page {
                            let marks = MarksOnThePage::of(
                                page,
                                &matches_on_the_page,
                                current_match.as_ref(),
                                selection.as_ref(),
                                cursor.as_ref(),
                                &fonts,
                                cx,
                            );
                            let look = Look {
                                colours: &colours,
                                fonts: &fonts,
                            };
                            let shaped_words = &mut *shaped_words.borrow_mut();
                            paint_page(page, &marks, &pictures, look, shaped_words, window, cx);
                            if let Some(link_labels) = &link_labels {
                                window.paint_quad(fill(
                                    bounds_of_the_window,
                                    colours.dimming_of_the_page_under_a_box(),
                                ));
                                paint_links_with_their_labels(
                                    page,
                                    link_labels,
                                    look,
                                    shaped_words,
                                    window,
                                    cx,
                                );
                            }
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

const INTERFACE_TEXT_SIZE_IN_REMS: f32 = 1.0;
const HEIGHT_OF_A_ROW: f32 = 28.0;
const WIDTH_OF_THE_KEY_OF_A_HINT: f32 = 28.0;
const COMMAND_BOX_ABOVE_THE_BOTTOM: f32 = 24.0;
const PADDING_AT_THE_SIDES_OF_THE_COMMAND_BOX: f32 = 12.0;
const LEAST_WIDTH_OF_THE_COMMAND_BOX: f32 = 280.0;
const GAP_BETWEEN_THE_TYPED_TEXT_AND_THE_REASON: f32 = 24.0;
const WIDTH_OF_THE_TEXT_CURSOR: f32 = 1.0;
const PENDING_KEY_FROM_THE_RIGHT_EDGE: f32 = 24.0;
const PADDING_AT_THE_SIDES_OF_THE_PENDING_KEY: f32 = 8.0;

pub(crate) fn height_of_a_row() -> gpui::Pixels {
    px(HEIGHT_OF_A_ROW)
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
            .child(text_cursor(colours))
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

pub(crate) fn text_cursor(colours: &Colours) -> Div {
    div()
        .w(px(WIDTH_OF_THE_TEXT_CURSOR))
        .h(rems(INTERFACE_TEXT_SIZE_IN_REMS))
        .bg(colours.text)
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

#[derive(Clone, Copy)]
struct Look<'a> {
    colours: &'a Colours,
    fonts: &'a Fonts,
}

#[derive(Default)]
struct MarksOnThePage {
    of_the_other_matches: Vec<Mark>,
    of_the_current_match: Vec<Mark>,
    of_the_selection: Vec<Mark>,
    of_the_cursor: Vec<Mark>,
}

impl MarksOnThePage {
    fn of(
        page: &Page,
        matches_on_the_page: &[Match],
        current_match: Option<&Match>,
        selection: Option<&Range<CharacterCount>>,
        cursor: Option<&Range<CharacterCount>>,
        fonts: &Fonts,
        cx: &gpui::App,
    ) -> MarksOnThePage {
        let mut marks = MarksOnThePage::default();
        if matches_on_the_page.is_empty() && selection.is_none() && cursor.is_none() {
            return marks;
        }
        let measurer = GpuiMeasurer::new(cx.text_system().clone(), fonts.of_the_page.clone());
        if let Some(selection) = selection {
            marks.of_the_selection = marks_of(page, selection, &measurer);
        }
        if let Some(cursor) = cursor {
            marks.of_the_cursor = marks_of(page, cursor, &measurer);
        }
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

fn holds(line: &Line, mark: &Mark) -> bool {
    let middle_of_the_mark = mark.top + mark.height / 2.0;
    line.top <= middle_of_the_mark && middle_of_the_mark < line.top + line.height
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
    look: Look<'_>,
    shaped_words: &mut ShapedWords,
    window: &mut Window,
    cx: &mut gpui::App,
) {
    let Look { colours, fonts } = look;
    let colour_of_the_tone = |tone: Tone| colours.color_of(tone);
    let colour_of_the_ground = |_: Tone| Hsla::from(colours.ground);
    for mark in &marks.of_the_other_matches {
        window.paint_quad(fill(bounds_of(mark), colours.other_matches));
    }
    paint_underlines_of_the_links(page, look, shaped_words, window, cx);
    for line in &page.lines {
        paint_line(line, &colour_of_the_tone, fonts, shaped_words, window, cx);
    }
    let colour_of_the_cursor = if marks.of_the_selection.is_empty() {
        colours.accent
    } else {
        colours.text
    };
    let marks_over_the_text = [
        (&marks.of_the_current_match, colours.accent),
        (&marks.of_the_selection, colours.accent),
        (&marks.of_the_cursor, colour_of_the_cursor),
    ];
    for (marks_of_one_colour, colour) in marks_over_the_text {
        for mark in marks_of_one_colour {
            let bounds = bounds_of(mark);
            window.paint_quad(fill(bounds, colour));
            window.with_content_mask(Some(ContentMask { bounds }), |window| {
                for line in page.lines.iter().filter(|line| holds(line, mark)) {
                    paint_line(line, &colour_of_the_ground, fonts, shaped_words, window, cx);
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
                px(THICKNESS_OF_A_HORIZONTAL_RULE),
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
                window.paint_quad(fill(bounds, colours.dimming_of_a_picture()));
            }
            Some(LoadedPicture::Failed) => {
                if let Some(description) = &picture.description_if_it_cannot_be_shown {
                    paint_line(
                        description,
                        &colour_of_the_tone,
                        fonts,
                        shaped_words,
                        window,
                        cx,
                    );
                }
            }
            Some(LoadedPicture::Loading) | None => {}
        }
    }
}

const FIRST_FRAME: usize = 0;
const THICKNESS_OF_A_HORIZONTAL_RULE: f32 = 1.0;
const TEXT_SIZE_OF_A_LINK_LABEL_IN_LINE_HEIGHTS: f32 = 0.34;
const HEIGHT_OF_A_LINK_LABEL_IN_LINE_HEIGHTS: f32 = 0.45;
const LINK_LABEL_ABOVE_THE_BASELINE_IN_LINE_HEIGHTS: f32 = 0.31;
const PADDING_AT_THE_SIDES_OF_A_LINK_LABEL_IN_LINE_HEIGHTS: f32 = 0.14;
const GAP_BETWEEN_A_LINK_AND_ITS_LABEL_IN_LINE_HEIGHTS: f32 = 0.03;
const CORNER_RADIUS_OF_A_LINK_LABEL_IN_LINE_HEIGHTS: f32 = 0.08;

const LETTER_THAT_MEASURES_A_LINE: &str = "x";
const UNDERLINE_BELOW_THE_BASELINE_IN_TEXT_SIZES: f32 = 0.14;
const THICKNESS_OF_AN_UNDERLINE_IN_TEXT_SIZES: f32 = 0.055;
const LEAST_THICKNESS_OF_AN_UNDERLINE: f32 = 1.0;
const SHIFTS_UP_THAT_BRING_A_TAIL_ONTO_ITS_UNDERLINE: [f32; 4] = [0.0, 0.045, 0.09, 0.135];
const SHIFTS_ASIDE_THAT_LEAVE_ROOM_BESIDE_A_LETTER: [f32; 3] = [-0.08, 0.0, 0.08];

#[derive(Clone, Copy)]
struct Baseline {
    from_the_top_of_the_window: f32,
    text_size: f32,
}

fn baseline_of_the_text(
    page: &Page,
    mark: &Mark,
    characters: &Range<CharacterCount>,
    fonts: &Fonts,
    window: &Window,
) -> Option<Baseline> {
    let line = page.lines.iter().find(|line| holds(line, mark))?;
    let style = line
        .words
        .iter()
        .find(|word| {
            word.characters_of_the_chapter
                .as_ref()
                .is_some_and(|of_word| {
                    of_word.start < characters.end && characters.start < of_word.end
                })
        })?
        .style;
    let shaped = window.text_system().shape_line(
        SharedString::new(LETTER_THAT_MEASURES_A_LINE),
        px(style.size.0),
        &[text_run(
            LETTER_THAT_MEASURES_A_LINE,
            style,
            Hsla::default(),
            &fonts.of_the_page,
        )],
        None,
    );
    let ascent = f32::from(shaped.ascent);
    let descent = f32::from(shaped.descent);
    Some(Baseline {
        from_the_top_of_the_window: line.top.0 + (line.height.0 - ascent - descent) / 2.0 + ascent,
        text_size: style.size.0,
    })
}

fn paint_underlines_of_the_links(
    page: &Page,
    look: Look<'_>,
    shaped_words: &mut ShapedWords,
    window: &mut Window,
    cx: &mut gpui::App,
) {
    if page.links.is_empty() {
        return;
    }
    let Look { colours, fonts } = look;
    let measurer = GpuiMeasurer::new(cx.text_system().clone(), fonts.of_the_page.clone());
    let colour_of_the_ground = |_: Tone| Hsla::from(colours.ground);
    for link in &page.links {
        for mark in marks_of(page, &link.characters, &measurer) {
            let Some(baseline) = baseline_of_the_text(page, &mark, &link.characters, fonts, window)
            else {
                continue;
            };
            let top = (baseline.from_the_top_of_the_window
                + baseline.text_size * UNDERLINE_BELOW_THE_BASELINE_IN_TEXT_SIZES)
                .round();
            let thickness = (baseline.text_size * THICKNESS_OF_AN_UNDERLINE_IN_TEXT_SIZES)
                .round()
                .max(LEAST_THICKNESS_OF_AN_UNDERLINE);
            let bounds = Bounds::new(
                point(px(mark.left.0), px(top)),
                size(px(mark.width.0), px(thickness)),
            );
            window.paint_quad(fill(bounds, colours.grey_text));
            window.with_content_mask(Some(ContentMask { bounds }), |window| {
                for line in page.lines.iter().filter(|line| holds(line, &mark)) {
                    let words_of_the_link: Vec<Word> = line
                        .words
                        .iter()
                        .filter(|word| {
                            word.characters_of_the_chapter
                                .as_ref()
                                .is_some_and(|of_word| {
                                    of_word.start < link.characters.end
                                        && link.characters.start < of_word.end
                                })
                        })
                        .cloned()
                        .collect();
                    for shift_up in SHIFTS_UP_THAT_BRING_A_TAIL_ONTO_ITS_UNDERLINE {
                        for shift_aside in SHIFTS_ASIDE_THAT_LEAVE_ROOM_BESIDE_A_LETTER {
                            let mut shifted_words = words_of_the_link.clone();
                            for word in &mut shifted_words {
                                word.left += Pixels(baseline.text_size * shift_aside);
                            }
                            let shifted_line = Line {
                                top: line.top - Pixels(baseline.text_size * shift_up),
                                words: shifted_words,
                                ..line.clone()
                            };
                            paint_line(
                                &shifted_line,
                                &colour_of_the_ground,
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

fn paint_links_with_their_labels(
    page: &Page,
    link_labels: &[LinkLabel],
    look: Look<'_>,
    shaped_words: &mut ShapedWords,
    window: &mut Window,
    cx: &mut gpui::App,
) {
    let Look { colours, fonts } = look;
    let measurer = GpuiMeasurer::new(cx.text_system().clone(), fonts.of_the_page.clone());
    let colour_of_the_tone = |tone: Tone| colours.color_of(tone);
    let marks_of_each_link: Vec<Vec<Mark>> = link_labels
        .iter()
        .map(|link_label| marks_of(page, &link_label.characters, &measurer))
        .collect();
    for mark in marks_of_each_link.iter().flatten() {
        let bounds = bounds_of(mark);
        window.with_content_mask(Some(ContentMask { bounds }), |window| {
            for line in page.lines.iter().filter(|line| holds(line, mark)) {
                paint_line(line, &colour_of_the_tone, fonts, shaped_words, window, cx);
            }
        });
    }
    for (link_label, marks_of_the_link) in link_labels.iter().zip(&marks_of_each_link) {
        if let Some(last_mark) = marks_of_the_link.last() {
            let baseline =
                baseline_of_the_text(page, last_mark, &link_label.characters, fonts, window);
            paint_link_label(&link_label.letters, last_mark, baseline, look, window, cx);
        }
    }
}

fn paint_link_label(
    letters: &str,
    last_mark_of_the_link: &Mark,
    baseline_of_the_link: Option<Baseline>,
    look: Look<'_>,
    window: &mut Window,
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
    let line_height = last_mark_of_the_link.height.0;
    let height = line_height * HEIGHT_OF_A_LINK_LABEL_IN_LINE_HEIGHTS;
    let padding_at_a_side = line_height * PADDING_AT_THE_SIDES_OF_A_LINK_LABEL_IN_LINE_HEIGHTS;
    let shaped = window.text_system().shape_line(
        SharedString::new(letters),
        px(line_height * TEXT_SIZE_OF_A_LINK_LABEL_IN_LINE_HEIGHTS),
        &[run],
        None,
    );
    let left = last_mark_of_the_link.left.0
        + last_mark_of_the_link.width.0
        + line_height * GAP_BETWEEN_A_LINK_AND_ITS_LABEL_IN_LINE_HEIGHTS;
    let top = match baseline_of_the_link {
        Some(baseline) => {
            baseline.from_the_top_of_the_window
                - line_height * LINK_LABEL_ABOVE_THE_BASELINE_IN_LINE_HEIGHTS
                - height
        }
        None => last_mark_of_the_link.top.0 + (line_height - height) / 2.0,
    };
    let bounds = Bounds::new(
        point(px(left), px(top)),
        size(shaped.width() + px(2.0 * padding_at_a_side), px(height)),
    );
    window.paint_quad(fill(bounds, colours.accent).corner_radii(px(
        line_height * CORNER_RADIUS_OF_A_LINK_LABEL_IN_LINE_HEIGHTS
    )));
    let origin = point(px(left + padding_at_a_side), px(top));
    let painted = shaped.paint(origin, px(height), TextAlign::Left, None, window, cx);
    if let Err(error) = painted {
        eprintln!("lege: a link label was not painted: {error}");
    }
}

fn paint_line(
    line: &Line,
    colour_of: &dyn Fn(Tone) -> Hsla,
    fonts: &Fonts,
    shaped_words: &mut ShapedWords,
    window: &mut Window,
    cx: &mut gpui::App,
) {
    for word in &line.words {
        let shaped = shaped_words.shaped(&word.text, word.style, fonts, || {
            let run = text_run(&word.text, word.style, Hsla::default(), &fonts.of_the_page);
            window.text_system().layout_line(
                SharedString::new(word.text.as_str()),
                px(word.style.size.0),
                &[run],
                None,
            )
        });
        let colour_of_the_word = DecorationRun {
            len: word.text.len() as u32,
            color: colour_of(word.style.tone),
            background_color: None,
            underline: None,
            strikethrough: None,
        };
        let origin = point(px(word.left.0), px(line.top.0));
        let painted = shaped.paint(
            origin,
            px(line.height.0),
            TextAlign::Left,
            None,
            &[colour_of_the_word],
            window,
            cx,
        );
        if let Err(error) = painted {
            eprintln!("lege: a word was not painted: {error}");
        }
    }
}
