use std::collections::HashMap;
use std::io::Cursor;
use std::sync::Arc;

use content::PictureHref;
use gpui::{AppContext, Context, Image, ImageFormat, RenderImage, Rgba, SvgRenderer};
use image::{ColorType, DynamicImage, Frame, ImageDecoder, ImageReader, ImageResult};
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

const UNREAD_GREY_SHARE: f32 = 0.5;
const OPAQUE: f32 = 1.0;
const RED: usize = 0;
const BLUE: usize = 2;
const CHANNELS_PER_PIXEL: usize = 4;

struct GreyWhereUnread<D>(D);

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
            .filter_map(|picture| picture.href().cloned())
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

pub(crate) fn unread_grey() -> Rgba {
    Rgba {
        r: UNREAD_GREY_SHARE,
        g: UNREAD_GREY_SHARE,
        b: UNREAD_GREY_SHARE,
        a: OPAQUE,
    }
}

fn decode(bytes: Vec<u8>, svg_renderer: SvgRenderer) -> Option<Arc<RenderImage>> {
    let format = ImageReader::new(Cursor::new(&bytes))
        .with_guessed_format()
        .ok()?
        .format();
    let Some(format) = format else {
        return Image::from_bytes(ImageFormat::Svg, bytes)
            .to_image_data(svg_renderer)
            .ok();
    };
    let mut decoder = ImageReader::with_format(Cursor::new(&bytes), format)
        .into_decoder()
        .ok()?;
    let orientation = decoder.orientation().ok()?;
    let mut picture = DynamicImage::from_decoder(GreyWhereUnread(decoder)).ok()?;
    picture.apply_orientation(orientation);
    let mut pixels = picture.into_rgba8();
    for pixel in pixels.as_chunks_mut::<CHANNELS_PER_PIXEL>().0 {
        pixel.swap(RED, BLUE);
    }
    Some(Arc::new(RenderImage::new(vec![Frame::new(pixels)])))
}

impl<D: ImageDecoder> ImageDecoder for GreyWhereUnread<D> {
    fn dimensions(&self) -> (u32, u32) {
        self.0.dimensions()
    }

    fn color_type(&self) -> ColorType {
        self.0.color_type()
    }

    fn read_image(self, pixels: &mut [u8]) -> ImageResult<()> {
        let grey = grey_pixel(self.0.color_type());
        for pixel in pixels.chunks_exact_mut(grey.len()) {
            pixel.copy_from_slice(&grey);
        }
        if let Err(mistake) = self.0.read_image(pixels) {
            eprintln!(
                "lege: a picture holds a mistake, and what is not read shows grey: {mistake}"
            );
        }
        Ok(())
    }

    fn read_image_boxed(self: Box<Self>, pixels: &mut [u8]) -> ImageResult<()> {
        (*self).read_image(pixels)
    }
}

fn grey_pixel(color_type: ColorType) -> Vec<u8> {
    let channel_count = color_type.channel_count();
    let bytes_per_channel = usize::from(color_type.bytes_per_pixel() / channel_count);
    (0..channel_count)
        .flat_map(|channel| {
            let is_alpha = color_type.has_alpha() && channel + 1 == channel_count;
            let share = if is_alpha { OPAQUE } else { UNREAD_GREY_SHARE };
            match bytes_per_channel {
                1 => vec![(share * f32::from(u8::MAX)).round() as u8],
                2 => ((share * f32::from(u16::MAX)).round() as u16)
                    .to_ne_bytes()
                    .to_vec(),
                _ => share.to_ne_bytes().to_vec(),
            }
        })
        .collect()
}
