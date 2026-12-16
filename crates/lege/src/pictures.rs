use std::sync::Arc;

use gpui::{Image, ImageFormat, RenderImage, SvgRenderer};

#[derive(Clone)]
pub(crate) enum LoadedPicture {
    Loading,
    Ready(Arc<RenderImage>),
    Failed,
}

const WEBP_NAME_RANGE: std::ops::Range<usize> = 8..12;
const BYTE_ORDER_MARK: &[u8] = b"\xef\xbb\xbf";
const START_OF_MARKUP: u8 = b'<';

pub(crate) fn decode(bytes: Vec<u8>, svg_renderer: SvgRenderer) -> Option<Arc<RenderImage>> {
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
        == Some(&START_OF_MARKUP)
}
