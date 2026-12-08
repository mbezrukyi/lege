use std::time::Instant;

use gpui::{
    AppContext, Context, FocusHandle, Hsla, InteractiveElement, IntoElement, KeyDownEvent,
    ParentElement, Render, SharedString, Size, Styled, TextAlign, Window, canvas, div, point, px,
};
use layout::{Page, Pixels};
use session::{Event, Key, Session, View, WindowSize};

use crate::gpui_measurer::{GpuiMeasurer, text_run};
use crate::theme::Theme;

pub struct ReaderWindow {
    session: Session,
    focus_handle: FocusHandle,
    viewport_size: Option<Size<gpui::Pixels>>,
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
        }
    }

    pub fn view(&self) -> View<'_> {
        self.session.view()
    }

    fn handle(&mut self, event: Event, window: &mut Window, cx: &mut Context<Self>) {
        let response = self.session.handle(event, Instant::now());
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
        if response.should_quit {
            window.remove_window();
        }
        cx.notify();
    }

    fn on_key_down(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let modifiers = event.keystroke.modifiers;
        if modifiers.control || modifiers.alt || modifiers.platform {
            return;
        }
        let Some(typed) = &event.keystroke.key_char else {
            return;
        };
        let mut characters = typed.chars();
        if let (Some(character), None) = (characters.next(), characters.next()) {
            self.handle(Event::Key(Key::Character(character)), window, cx);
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

impl Render for ReaderWindow {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.follow_window_size(window, cx);
        let theme = Theme::dark();
        let page = self.session.view().page.cloned();
        let text_color = Hsla::from(theme.text);
        div()
            .size_full()
            .bg(theme.ground)
            .track_focus(&self.focus_handle)
            .on_key_down(cx.listener(Self::on_key_down))
            .child(
                canvas(
                    |_, _, _| {},
                    move |_, _, window, cx| {
                        if let Some(page) = &page {
                            paint_page(page, text_color, window, cx);
                        }
                    },
                )
                .size_full(),
            )
    }
}

fn paint_page(page: &Page, text_color: Hsla, window: &mut Window, cx: &mut gpui::App) {
    for line in &page.lines {
        for word in &line.words {
            let run = text_run(&word.text, word.style, text_color);
            let shaped = window.text_system().shape_line(
                SharedString::new(word.text.as_str()),
                px(word.style.size.0),
                &[run],
                None,
            );
            let origin = point(px(word.left.0), px(line.top.0));
            let painted =
                shaped.paint(origin, px(line.height.0), TextAlign::Left, None, window, cx);
            if let Err(error) = painted {
                eprintln!("lege: a word was not painted: {error}");
            }
        }
    }
}
