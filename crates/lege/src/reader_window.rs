use std::collections::HashMap;
use std::time::Instant;

use content::PictureHref;
use gpui::{
    AppContext, Bounds, Context, Corners, FocusHandle, InteractiveElement, IntoElement,
    KeyDownEvent, ParentElement, Render, SharedString, Size, Styled, TextAlign, Window, canvas,
    div, fill, point, px, size,
};
use layout::{Line, Page, Pixels};
use session::{Event, Key, Session, View, WindowSize};

use crate::gpui_measurer::{GpuiMeasurer, text_run};
use crate::pictures::{LoadedPicture, decode};
use crate::theme::Theme;

pub struct ReaderWindow {
    session: Session,
    focus_handle: FocusHandle,
    viewport_size: Option<Size<gpui::Pixels>>,
    pictures: HashMap<PictureHref, LoadedPicture>,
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
            self.pictures.insert(href.clone(), LoadedPicture::Loading);
            let pictures_of_book = self.session.pictures();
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
        let theme = Theme::dark();
        let page = self.session.view().page.cloned();
        let pictures = self.pictures.clone();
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
                            paint_page(page, &pictures, &theme, window, cx);
                        }
                    },
                )
                .size_full(),
            )
    }
}

fn paint_page(
    page: &Page,
    pictures: &HashMap<PictureHref, LoadedPicture>,
    theme: &Theme,
    window: &mut Window,
    cx: &mut gpui::App,
) {
    for line in &page.lines {
        paint_line(line, theme, window, cx);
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
                window.paint_quad(fill(bounds, theme.dimming_of_a_picture()));
            }
            Some(LoadedPicture::Failed) => {
                if let Some(description) = &picture.description_if_it_cannot_be_shown {
                    paint_line(description, theme, window, cx);
                }
            }
            Some(LoadedPicture::Loading) | None => {}
        }
    }
}

const FIRST_FRAME: usize = 0;

fn paint_line(line: &Line, theme: &Theme, window: &mut Window, cx: &mut gpui::App) {
    for word in &line.words {
        let run = text_run(&word.text, word.style, theme.color_of(word.style.tone));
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
