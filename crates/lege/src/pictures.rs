use std::collections::HashMap;
use std::io::Cursor;
use std::sync::Arc;

use content::PictureHref;
use gpui::{AppContext, Context, Image, ImageFormat, RenderImage, Rgba, SvgRenderer};
use image::{ColorType, DynamicImage, Frame, ImageDecoder, ImageReader, ImageResult, RgbaImage};
use layout::pages::Page;
use layout::painting::PictureCopies;
use session::settings_box::SpecimenView;
use session::view::ShownBook;
use session::{View, boxes};

use crate::window::Window;

#[derive(Clone, Default)]
pub(crate) struct PagePictures {
    book: Option<ShownBook>,
    loaded: HashMap<PictureInUse, LoadedPicture>,
}

#[derive(Clone, PartialEq, Eq, Hash)]
struct PictureInUse {
    href: PictureHref,
    is_repeated_across: bool,
    is_repeated_down: bool,
}

#[derive(Clone)]
pub(crate) enum LoadedPicture {
    Loading,
    Ready(Sheet),
    Failed,
}

#[derive(Clone)]
pub(crate) struct Sheet {
    pub(crate) image: Arc<RenderImage>,
    pub(crate) across: SheetSide,
    pub(crate) down: SheetSide,
}

#[derive(Clone, Copy)]
pub(crate) struct SheetSide {
    picture_length: usize,
    is_repeated: bool,
    pub(crate) copies: usize,
}

const FIRST_FRAME: usize = 0;
const LEAST_SHEET_LENGTH: usize = 256;
const UNREAD_GREY_SHARE: f32 = 0.5;
const OPAQUE: f32 = 1.0;
const RED: usize = 0;
const BLUE: usize = 2;
const CHANNELS_PER_PIXEL: usize = 4;

struct GreyWhereUnread<D>(D);

impl PagePictures {
    pub(crate) fn get(&self, href: &PictureHref) -> Option<&LoadedPicture> {
        self.loaded.get(&PictureInUse::once(href))
    }

    pub(crate) fn sheet_of(&self, copies: &PictureCopies) -> Option<&Sheet> {
        match self.loaded.get(&PictureInUse::painted(copies))? {
            LoadedPicture::Ready(sheet) => Some(sheet),
            LoadedPicture::Loading | LoadedPicture::Failed => None,
        }
    }

    pub(crate) fn follow_page(
        &mut self,
        view: &View,
        window: &mut gpui::Window,
        cx: &mut Context<Window>,
    ) {
        let is_same_book = self.book == view.book;
        self.book = view.book.clone();
        let in_specimen = match &view.shown_box {
            Some(boxes::View::Settings(settings_box)) => {
                pictures_in_specimen(&settings_box.specimen)
            }
            _ => Vec::new(),
        };
        let shown: Vec<PictureInUse> = view
            .page
            .iter()
            .flat_map(|page| pictures_in_use(page))
            .chain(in_specimen)
            .collect();
        let to_drop: Vec<PictureInUse> = self
            .loaded
            .keys()
            .filter(|picture| !is_same_book || !shown.contains(picture))
            .cloned()
            .collect();
        for picture in to_drop {
            if let Some(LoadedPicture::Ready(sheet)) = self.loaded.remove(&picture)
                && let Err(error) = window.drop_image(sheet.image)
            {
                eprintln!("lege: a picture was not dropped: {error}");
            }
        }
        for picture in shown {
            if self.loaded.contains_key(&picture) {
                continue;
            }
            let Some(ShownBook(book)) = view.book.clone() else {
                continue;
            };
            self.loaded.insert(picture.clone(), LoadedPicture::Loading);
            let svg_renderer = cx.svg_renderer();
            let to_load = picture.clone();
            let decoding = cx.background_spawn(async move {
                book.picture(&to_load.href)
                    .and_then(|bytes| decode(bytes, svg_renderer))
                    .and_then(|image| to_load.sheet_with(image))
            });
            cx.spawn_in(window, async move |this, cx| {
                let decoded = decoding.await;
                this.update_in(cx, |this, _, cx| {
                    if let Some(loaded) = this.pictures.loaded.get_mut(&picture) {
                        *loaded = decoded.map_or(LoadedPicture::Failed, LoadedPicture::Ready);
                        cx.notify();
                    }
                })
                .ok();
            })
            .detach();
        }
    }
}

impl PictureInUse {
    fn once(href: &PictureHref) -> PictureInUse {
        PictureInUse {
            href: href.clone(),
            is_repeated_across: false,
            is_repeated_down: false,
        }
    }

    fn painted(copies: &PictureCopies) -> PictureInUse {
        PictureInUse {
            href: copies.href.clone(),
            is_repeated_across: copies.across.are_side_by_side(),
            is_repeated_down: copies.down.are_side_by_side(),
        }
    }

    fn sheet_with(&self, image: Arc<RenderImage>) -> Option<Sheet> {
        let size = image.size(FIRST_FRAME);
        let across = SheetSide::of(size.width.0 as usize, self.is_repeated_across);
        let down = SheetSide::of(size.height.0 as usize, self.is_repeated_down);
        let pixels = image.as_bytes(FIRST_FRAME)?;
        let row_length = across.picture_length * CHANNELS_PER_PIXEL;
        let [first_column, last_column] = across.edge_pixels();
        let mut sheet = Vec::with_capacity(
            across.length_with_edges() * down.length_with_edges() * CHANNELS_PER_PIXEL,
        );
        let [first_row, last_row] = down.edge_pixels();
        let picture_rows = (0..down.copies).flat_map(|_| 0..down.picture_length);
        for row in std::iter::once(first_row)
            .chain(picture_rows)
            .chain([last_row])
        {
            let row = pixels.get(row * row_length..(row + 1) * row_length)?;
            let pixel = |column: usize| {
                &row[column * CHANNELS_PER_PIXEL..(column + 1) * CHANNELS_PER_PIXEL]
            };
            sheet.extend_from_slice(pixel(first_column));
            for _ in 0..across.copies {
                sheet.extend_from_slice(row);
            }
            sheet.extend_from_slice(pixel(last_column));
        }
        let sheet = RgbaImage::from_raw(
            across.length_with_edges() as u32,
            down.length_with_edges() as u32,
            sheet,
        )?;
        Some(Sheet {
            image: Arc::new(RenderImage::new(vec![Frame::new(sheet)])),
            across,
            down,
        })
    }
}

impl SheetSide {
    fn of(picture_length: usize, is_repeated: bool) -> SheetSide {
        SheetSide {
            picture_length,
            is_repeated,
            copies: match is_repeated {
                true => LEAST_SHEET_LENGTH.div_ceil(picture_length.max(1)),
                false => 1,
            },
        }
    }

    pub(crate) fn edge_share(&self) -> f32 {
        1.0 / (self.picture_length * self.copies).max(1) as f32
    }

    fn length_with_edges(&self) -> usize {
        self.picture_length * self.copies + 2
    }

    fn edge_pixels(&self) -> [usize; 2] {
        let last = self.picture_length.saturating_sub(1);
        match self.is_repeated {
            true => [last, 0],
            false => [0, last],
        }
    }
}

fn pictures_in_use(page: &Page) -> Vec<PictureInUse> {
    let in_lines = page
        .pictures()
        .filter_map(|picture| picture.href())
        .map(PictureInUse::once);
    let painted = page
        .drawn_grounds()
        .flat_map(|(ground, _)| ground.picture_copies())
        .map(|copies| PictureInUse::painted(&copies));
    in_lines.chain(painted).collect()
}

fn pictures_in_specimen(specimen: &SpecimenView) -> Vec<PictureInUse> {
    match specimen {
        SpecimenView::Text { page, .. } | SpecimenView::SmallWindow { page, .. } => {
            pictures_in_use(page)
        }
        SpecimenView::Picture(file) => vec![PictureInUse::once(&file.href)],
        SpecimenView::Interface { .. } => Vec::new(),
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
