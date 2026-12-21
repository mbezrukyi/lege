use std::collections::HashMap;
use std::sync::Arc;

use content::PictureHref;
use gpui::{AppContext, Context, Image, ImageFormat, RenderImage, SvgRenderer};
use session::{View, view};

use crate::window::Window;

#[derive(Clone, Default)]
pub(crate) struct PagePictures {
    book_pictures: Option<view::Pictures>,
    loaded: HashMap<PictureHref, LoadedPicture>,
}

#[derive(Clone)]
pub(crate) enum LoadedPicture {
    Loading,
    Ready(Arc<RenderImage>),
    Failed,
}

const WEBP_NAME_RANGE: std::ops::Range<usize> = 8..12;
const BYTE_ORDER_MARK: &[u8] = b"\xef\xbb\xbf";
const MARKUP_START: u8 = b'<';

impl PagePictures {
    pub(crate) fn get(&self, href: &PictureHref) -> Option<&LoadedPicture> {
        self.loaded.get(href)
    }

    pub(crate) fn follow_page(
        &mut self,
        view: &View,
        window: &mut gpui::Window,
        cx: &mut Context<Window>,
    ) {
        let is_same_book = self.book_pictures == view.pictures;
        self.book_pictures = view.pictures.clone();
        let page_hrefs: Vec<PictureHref> = view
            .page
            .iter()
            .flat_map(|page| page.pictures())
            .map(|picture| picture.href.clone())
            .collect();
        let hrefs_to_drop: Vec<PictureHref> = self
            .loaded
            .keys()
            .filter(|href| !is_same_book || !page_hrefs.contains(href))
            .cloned()
            .collect();
        for href in hrefs_to_drop {
            if let Some(LoadedPicture::Ready(picture)) = self.loaded.remove(&href)
                && let Err(error) = window.drop_image(picture)
            {
                eprintln!("lege: a picture was not dropped: {error}");
            }
        }
        for href in page_hrefs {
            if self.loaded.contains_key(&href) {
                continue;
            }
            let Some(book_pictures) = view.pictures.clone() else {
                continue;
            };
            self.loaded.insert(href.clone(), LoadedPicture::Loading);
            let svg_renderer = cx.svg_renderer();
            let href_to_load = href.clone();
            let decoding = cx.background_spawn(async move {
                book_pictures
                    .bytes_of(&href_to_load)
                    .and_then(|bytes| decode(bytes, svg_renderer))
            });
            cx.spawn_in(window, async move |this, cx| {
                let decoded = decoding.await;
                this.update_in(cx, |this, _, cx| {
                    if let Some(picture) = this.pictures.loaded.get_mut(&href) {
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

fn decode(bytes: Vec<u8>, svg_renderer: SvgRenderer) -> Option<Arc<RenderImage>> {
    let format = format_of(&bytes)?;
    Image::from_bytes(format, bytes)
        .to_image_data(svg_renderer)
        .ok()
}

fn format_of(bytes: &[u8]) -> Option<ImageFormat> {
    if bytes.starts_with(b"\x89PNG") {
        Some(ImageFormat::Png)
    } else if bytes.starts_with(b"\xff\xd8") {
        Some(ImageFormat::Jpeg)
    } else if bytes.starts_with(b"GIF8") {
        Some(ImageFormat::Gif)
    } else if bytes.starts_with(b"RIFF") && bytes.get(WEBP_NAME_RANGE) == Some(b"WEBP") {
        Some(ImageFormat::Webp)
    } else if bytes.starts_with(b"BM") {
        Some(ImageFormat::Bmp)
    } else if starts_as_markup(bytes) {
        Some(ImageFormat::Svg)
    } else {
        None
    }
}

fn starts_as_markup(bytes: &[u8]) -> bool {
    bytes
        .strip_prefix(BYTE_ORDER_MARK)
        .unwrap_or(bytes)
        .iter()
        .find(|byte| !byte.is_ascii_whitespace())
        == Some(&MARKUP_START)
}
