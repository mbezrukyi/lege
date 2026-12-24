use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Instant, SystemTime};

use gpui::{
    ClipboardItem, Context, FocusHandle, InteractiveElement, IntoElement, KeyDownEvent,
    MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, ParentElement, Pixels, Point, Rems,
    Render, ScrollEvent, SharedString, Size, Styled, Task, canvas, div, fill, px, rems,
};
use session::mouse::PressCount;
use session::{Event, Session, Time, View, WindowPoint, WindowSize, view};

use crate::fonts::Fonts;
use crate::page_fonts::PageFonts;
use crate::pictures::PagePictures;
use crate::shaped_words::ShapedWords;
use crate::theme::Colours;
use crate::wheel::Wheel;
use crate::{boxes, command_box, empty_window, keys, link_label, page, pending_key};

pub(crate) const INTERFACE_TEXT_SIZE: Rems = rems(14.0);
pub(crate) const ROW_HEIGHT: Rems = rems(28.0);

pub struct Window {
    session: Session,
    focus_handle: FocusHandle,
    viewport_size: Option<Size<Pixels>>,
    pub(crate) pictures: PagePictures,
    shown_title: String,
    clock: Clock,
    wake: Option<Task<()>>,
    wheel: Wheel,
    shaped_words: Rc<RefCell<ShapedWords>>,
    page_fonts: Option<Arc<PageFonts>>,
}

#[derive(Clone, Copy)]
pub(crate) struct Look<'a> {
    pub(crate) colours: &'a Colours,
    pub(crate) fonts: &'a Fonts,
}

#[derive(Clone)]
pub(crate) struct PageLook {
    pub(crate) colours: Colours,
    pub(crate) fonts: Fonts,
    pub(crate) pictures: PagePictures,
    pub(crate) shaped_words: Rc<RefCell<ShapedWords>>,
}

struct Clock {
    started: Instant,
    wall_clock_at_start: SystemTime,
}

impl PageLook {
    pub(crate) fn look(&self) -> Look<'_> {
        Look {
            colours: &self.colours,
            fonts: &self.fonts,
        }
    }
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

impl Window {
    pub fn new(session: Session, window: &mut gpui::Window, cx: &mut Context<Self>) -> Window {
        let focus_handle = cx.focus_handle();
        focus_handle.focus(window, cx);
        let shown_title = session.view().title;
        window.set_window_title(&shown_title);
        let this = cx.weak_entity();
        window.on_window_should_close(cx, move |window, cx| {
            this.update(cx, |this, cx| {
                this.handle(Event::CloseRequested, window, cx);
            })
            .ok();
            false
        });
        Window {
            session,
            focus_handle,
            viewport_size: None,
            pictures: PagePictures::default(),
            shown_title,
            clock: Clock {
                started: cx.background_executor().now(),
                wall_clock_at_start: SystemTime::now(),
            },
            wake: None,
            wheel: Wheel::default(),
            shaped_words: Rc::default(),
            page_fonts: None,
        }
    }

    pub fn view(&self) -> View {
        self.session.view()
    }

    fn handle(&mut self, event: Event, window: &mut gpui::Window, cx: &mut Context<Self>) {
        let response = self.session.handle(event, self.clock.time(cx));
        if let Some(wake_at) = response.wake_at {
            let wait = wake_at.saturating_duration_since(cx.background_executor().now());
            let timer = cx.background_executor().timer(wait);
            self.wake = Some(cx.spawn_in(window, async move |this, cx| {
                timer.await;
                this.update_in(cx, |this, window, cx| {
                    this.handle(Event::Wake, window, cx);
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
        if response.view_change == view::Change::Changed {
            let title = self.session.view().title;
            if title != self.shown_title {
                self.shown_title = title;
                window.set_window_title(&self.shown_title);
            }
            cx.notify();
        }
        if response.should_toggle_fullscreen {
            window.toggle_fullscreen();
        }
        if response.should_quit {
            window.remove_window();
        }
    }

    fn on_key_down(
        &mut self,
        event: &KeyDownEvent,
        window: &mut gpui::Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(key) = keys::key_of(&event.keystroke) {
            self.handle(Event::Key(key), window, cx);
        }
    }

    fn on_mouse_down(
        &mut self,
        event: &MouseDownEvent,
        window: &mut gpui::Window,
        cx: &mut Context<Self>,
    ) {
        let pressed = Event::MousePressed {
            point: window_point(event.position),
            press_count: PressCount(event.click_count),
        };
        self.handle(pressed, window, cx);
    }

    fn on_mouse_move(
        &mut self,
        event: &MouseMoveEvent,
        window: &mut gpui::Window,
        cx: &mut Context<Self>,
    ) {
        if event.pressed_button != Some(MouseButton::Left) {
            return;
        }
        let moved = Event::MouseMovedWhilePressed(window_point(event.position));
        self.handle(moved, window, cx);
    }

    fn on_mouse_up(
        &mut self,
        event: &MouseUpEvent,
        window: &mut gpui::Window,
        cx: &mut Context<Self>,
    ) {
        let released = Event::MouseReleased(window_point(event.position));
        self.handle(released, window, cx);
    }

    fn on_scroll(
        &mut self,
        event: &ScrollEvent,
        window: &mut gpui::Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(turned) = self.wheel.turn(event) {
            self.handle(turned, window, cx);
        }
    }

    fn page_fonts_for(&mut self, view: &View, cx: &gpui::App) -> Arc<PageFonts> {
        let families = view.settings.font_families();
        let book = view.book.as_ref().map(|shown| &shown.0);
        let page_fonts = self
            .page_fonts
            .take()
            .filter(|page_fonts| page_fonts.are_for(&families, book))
            .unwrap_or_else(|| {
                let text_system = cx.text_system().clone();
                Arc::new(PageFonts::new(text_system, families, book.cloned()))
            });
        self.page_fonts.insert(page_fonts).clone()
    }

    fn follow_window_size(&mut self, window: &mut gpui::Window, cx: &mut Context<Self>) {
        let viewport_size = window.viewport_size();
        if self.viewport_size == Some(viewport_size) {
            return;
        }
        self.viewport_size = Some(viewport_size);
        let window_size = WindowSize {
            width: layout::Pixels(f32::from(viewport_size.width)),
            height: layout::Pixels(f32::from(viewport_size.height)),
        };
        self.handle(Event::Resized(window_size), window, cx);
    }
}

pub(crate) fn snapped(length: Rems, window: &gpui::Window) -> Pixels {
    window.pixel_snap(length.to_pixels(window.rem_size()))
}

fn window_point(position: Point<Pixels>) -> WindowPoint {
    WindowPoint {
        left: layout::Pixels(f32::from(position.x)),
        top: layout::Pixels(f32::from(position.y)),
    }
}

impl Render for Window {
    fn render(&mut self, window: &mut gpui::Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.follow_window_size(window, cx);
        let view = self.session.view();
        self.pictures.follow_page(&view, window, cx);
        let colours = Colours::of(&view.settings);
        let fonts = Fonts {
            page: self.page_fonts_for(&view, cx),
            interface: SharedString::new(view.settings.interface_font.0.as_str()),
        };
        let page_look = PageLook {
            colours,
            fonts: fonts.clone(),
            pictures: self.pictures.clone(),
            shaped_words: self.shaped_words.clone(),
        };
        window.set_rem_size(px(view.settings.interface_scale.factor()));
        let empty_window = view
            .empty_window_hints
            .map(|hints| empty_window::drawn(hints, &colours));
        let command_box = view
            .command_box
            .map(|command_box| command_box::drawn(command_box, &colours, window));
        let shown_box = view.shown_box.map(|shown_box| {
            boxes::drawn(
                &shown_box,
                view.settings.interface_scale,
                &page_look,
                window,
            )
        });
        let pending_key = view.pending_key_and_count.map(|pending_key_and_count| {
            pending_key::drawn(&pending_key_and_count, &colours, window)
        });
        div()
            .size_full()
            .relative()
            .bg(colours.ground)
            .font_family(fonts.interface.clone())
            .text_size(INTERFACE_TEXT_SIZE)
            .track_focus(&self.focus_handle)
            .on_key_down(cx.listener(Self::on_key_down))
            .on_mouse_down(MouseButton::Left, cx.listener(Self::on_mouse_down))
            .on_mouse_move(cx.listener(Self::on_mouse_move))
            .on_mouse_up(MouseButton::Left, cx.listener(Self::on_mouse_up))
            .on_scroll(cx.listener(Self::on_scroll))
            .child(
                canvas(
                    |_, _, _| {},
                    move |window_bounds, _, window, cx| {
                        if let Some(page) = &view.page {
                            let highlights = page::Highlights::of(
                                page,
                                &view.matches_on_page,
                                view.current_match.as_ref(),
                                view.selection.as_ref(),
                                view.cursor.as_ref(),
                                &page_look.fonts,
                            );
                            let look = page_look.look();
                            let shaped_words = &mut *page_look.shaped_words.borrow_mut();
                            page::paint(
                                page,
                                &highlights,
                                &page_look.pictures,
                                look,
                                shaped_words,
                                window,
                                cx,
                            );
                            if let Some(link_labels) = &view.link_labels {
                                window.paint_quad(fill(window_bounds, colours.page_dimming()));
                                link_label::paint_with_links(
                                    page,
                                    link_labels,
                                    &page_look.pictures,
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
            .children(pending_key)
    }
}
