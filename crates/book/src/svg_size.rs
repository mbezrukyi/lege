use content::PictureSize;
use quick_xml::Reader;
use quick_xml::events::{BytesStart, Event};

const NAME_OF_THE_ROOT: &str = "svg";
const BYTE_ORDER_MARK: char = '\u{feff}';
const UNIT_OF_PIXELS: &str = "px";
const UNIT_OF_POINTS: &str = "pt";
const SIGN_OF_A_PERCENT: char = '%';
const PIXELS_OF_A_POINT: f32 = 4.0 / 3.0;
const NUMBERS_OF_A_VIEW_BOX: usize = 4;
const WIDTH_IN_A_VIEW_BOX: usize = 2;
const HEIGHT_IN_A_VIEW_BOX: usize = 3;

enum Length {
    Pixels(f32),
    ShareOfTheViewBox,
}

struct ViewBoxSize {
    width: f32,
    height: f32,
}

pub(crate) fn size_of_svg(bytes: &[u8]) -> Option<PictureSize> {
    let markup = std::str::from_utf8(bytes).ok()?;
    let mut reader = Reader::from_str(markup.trim_start_matches(BYTE_ORDER_MARK));
    let root = loop {
        match reader.read_event().ok()? {
            Event::Start(root) | Event::Empty(root) => break root,
            Event::Eof => return None,
            _ => {}
        }
    };
    if root.local_name().as_ref() != NAME_OF_THE_ROOT {
        return None;
    }
    let view_box = attribute_of(&root, "viewBox").and_then(|numbers| view_box_size(&numbers));
    let width = pixels_of(
        attribute_of(&root, "width"),
        view_box.as_ref().map(|size| size.width),
    )?;
    let height = pixels_of(
        attribute_of(&root, "height"),
        view_box.as_ref().map(|size| size.height),
    )?;
    Some(PictureSize { width, height })
}

fn attribute_of(root: &BytesStart<'_>, name: &str) -> Option<String> {
    root.attributes()
        .with_checks(false)
        .flatten()
        .find(|attribute| attribute.key.as_ref() == name)
        .map(|attribute| attribute.value.to_string())
}

fn pixels_of(written: Option<String>, pixels_in_the_view_box: Option<f32>) -> Option<u32> {
    let length = match written {
        Some(written) => length_of(&written)?,
        None => Length::ShareOfTheViewBox,
    };
    let pixels = match length {
        Length::Pixels(pixels) => pixels,
        Length::ShareOfTheViewBox => pixels_in_the_view_box?,
    }
    .round();
    (pixels >= 1.0 && pixels <= u32::MAX as f32).then_some(pixels as u32)
}

fn length_of(written: &str) -> Option<Length> {
    let written = written.trim();
    if written.ends_with(SIGN_OF_A_PERCENT) {
        return Some(Length::ShareOfTheViewBox);
    }
    let (number, pixels_of_one) = if let Some(number) = written.strip_suffix(UNIT_OF_POINTS) {
        (number, PIXELS_OF_A_POINT)
    } else {
        (written.strip_suffix(UNIT_OF_PIXELS).unwrap_or(written), 1.0)
    };
    let number: f32 = number.trim_end().parse().ok()?;
    Some(Length::Pixels(number * pixels_of_one))
}

fn view_box_size(numbers: &str) -> Option<ViewBoxSize> {
    let numbers: Vec<f32> = numbers
        .split(|separator: char| separator.is_whitespace() || separator == ',')
        .filter(|number| !number.is_empty())
        .map(|number| number.parse().ok())
        .collect::<Option<_>>()?;
    (numbers.len() == NUMBERS_OF_A_VIEW_BOX).then(|| ViewBoxSize {
        width: numbers[WIDTH_IN_A_VIEW_BOX],
        height: numbers[HEIGHT_IN_A_VIEW_BOX],
    })
}

#[cfg(test)]
mod tests;
