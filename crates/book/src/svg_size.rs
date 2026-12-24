use content::{PictureSize, Pixels};
use quick_xml::Reader;
use quick_xml::events::{BytesStart, Event};

const ROOT_NAME: &str = "svg";
const BYTE_ORDER_MARK: char = '\u{feff}';
const PIXEL_UNIT: &str = "px";
const POINT_UNIT: &str = "pt";
const PERCENT_SIGN: char = '%';
const POINT: Pixels = Pixels(4.0 / 3.0);

struct ViewBoxSize {
    width: Pixels,
    height: Pixels,
}

pub(crate) fn size_of(bytes: &[u8]) -> Option<PictureSize> {
    let markup = std::str::from_utf8(bytes).ok()?;
    let mut reader = Reader::from_str(markup.trim_start_matches(BYTE_ORDER_MARK));
    let root = loop {
        match reader.read_event().ok()? {
            Event::Start(root) | Event::Empty(root) => break root,
            Event::Eof => return None,
            _ => {}
        }
    };
    if root.local_name().as_ref() != ROOT_NAME {
        return None;
    }
    let view_box = attribute_of(&root, "viewBox").and_then(|numbers| view_box_size(&numbers));
    let width = side_of(
        attribute_of(&root, "width"),
        view_box.as_ref().map(|size| size.width),
    )?;
    let height = side_of(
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

fn side_of(written: Option<String>, view_box_side: Option<Pixels>) -> Option<u32> {
    let Pixels(side) = match written.as_deref().map(str::trim) {
        Some(written) if !written.ends_with(PERCENT_SIGN) => length_of(written)?,
        _ => view_box_side?,
    };
    let side = side.round();
    (side >= 1.0 && side <= u32::MAX as f32).then_some(side as u32)
}

fn length_of(written: &str) -> Option<Pixels> {
    let (number, unit) = if let Some(number) = written.strip_suffix(POINT_UNIT) {
        (number, POINT)
    } else {
        (
            written.strip_suffix(PIXEL_UNIT).unwrap_or(written),
            Pixels(1.0),
        )
    };
    let number: f32 = number.trim_end().parse().ok()?;
    Some(unit * number)
}

fn view_box_size(numbers: &str) -> Option<ViewBoxSize> {
    let numbers: Vec<f32> = numbers
        .split(|separator: char| separator.is_whitespace() || separator == ',')
        .filter(|number| !number.is_empty())
        .map(|number| number.parse().ok())
        .collect::<Option<_>>()?;
    let [_, _, width, height] = numbers[..] else {
        return None;
    };
    Some(ViewBoxSize {
        width: Pixels(width),
        height: Pixels(height),
    })
}

#[cfg(test)]
mod tests;
