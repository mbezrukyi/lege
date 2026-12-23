use crate::cascade::{Length, Url};
use crate::colour::Colour;
use crate::properties::{
    AutoValue, Dimension, NONE, Property, Signs, Specified, Value, arguments_of, dimension, url_of,
    words_of,
};
use crate::scanner::Scanner;

const FUNCTION_END: char = ')';
const FUNCTION_START: char = '(';
const URL_FUNCTION: &str = "url";
const SIZE_SIGN: char = '/';
const PERCENT: f32 = 100.0;
const IMAGE_FUNCTIONS: [&str; 10] = [
    "url",
    "image",
    "image-set",
    "cross-fade",
    "linear-gradient",
    "radial-gradient",
    "conic-gradient",
    "repeating-linear-gradient",
    "repeating-radial-gradient",
    "repeating-conic-gradient",
];
const ATTACHMENTS: [&str; 3] = ["scroll", "fixed", "local"];

#[derive(Debug, Clone, PartialEq)]
pub struct PaintedPicture {
    pub url: Url,
    pub size: PaintedSize<Length>,
    pub position: PaintedPosition<Length>,
    pub repeat: Repeats,
    pub origin: BoxArea,
    pub clip: BoxArea,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum PaintedSize<L> {
    Contain,
    Cover,
    Given { width: L, height: L },
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PaintedPosition<L> {
    pub horizontal: Offset<L>,
    pub vertical: Offset<L>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Offset<L> {
    pub percent: f32,
    pub distance: L,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Repeats {
    pub horizontal: Repeat,
    pub vertical: Repeat,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Repeat {
    Repeat,
    Space,
    Round,
    Once,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BoxArea {
    Border,
    Padding,
    Content,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub(crate) struct Backgrounds {
    pub(crate) images: Vec<Option<Url>>,
    pub(crate) positions: Vec<PaintedPosition<Length>>,
    pub(crate) sizes: Vec<PaintedSize<Length>>,
    pub(crate) repeats: Vec<Repeats>,
    pub(crate) origins: Vec<BoxArea>,
    pub(crate) clips: Vec<BoxArea>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Axis {
    Horizontal,
    Vertical,
    Either,
}

#[derive(Clone, Copy)]
struct Placement {
    axis: Axis,
    offset: Offset<Dimension>,
}

#[derive(Default)]
struct Layer {
    colour: Option<Colour>,
    image: Option<Option<Url>>,
    position: Option<PaintedPosition<Dimension>>,
    size: Option<PaintedSize<Dimension>>,
    repeat: Option<Repeats>,
    has_attachment: bool,
    areas: Vec<BoxArea>,
}

impl PaintedSize<Dimension> {
    const AUTO: PaintedSize<Dimension> = PaintedSize::Given {
        width: Dimension::Auto,
        height: Dimension::Auto,
    };
}

impl<L> PaintedSize<L> {
    pub(crate) fn map<M>(self, change: impl Fn(L) -> M) -> PaintedSize<M> {
        match self {
            PaintedSize::Contain => PaintedSize::Contain,
            PaintedSize::Cover => PaintedSize::Cover,
            PaintedSize::Given { width, height } => PaintedSize::Given {
                width: change(width),
                height: change(height),
            },
        }
    }
}

impl<L> PaintedPosition<L> {
    pub(crate) fn map<M>(self, change: impl Fn(L) -> M) -> PaintedPosition<M> {
        PaintedPosition {
            horizontal: self.horizontal.map(&change),
            vertical: self.vertical.map(&change),
        }
    }
}

impl<L> Offset<L> {
    fn map<M>(self, change: impl Fn(L) -> M) -> Offset<M> {
        Offset {
            percent: self.percent,
            distance: change(self.distance),
        }
    }
}

impl Offset<Dimension> {
    const START: Offset<Dimension> = Offset::at(0.0);
    const CENTRE: Offset<Dimension> = Offset::at(PERCENT / 2.0);
    const END: Offset<Dimension> = Offset::at(PERCENT);

    const fn at(percent: f32) -> Offset<Dimension> {
        Offset {
            percent,
            distance: Dimension::Pixels(0.0),
        }
    }

    fn from_start(dimension: Dimension) -> Offset<Dimension> {
        match dimension {
            Dimension::Percent(percent) => Offset::at(percent),
            distance => Offset {
                percent: 0.0,
                distance,
            },
        }
    }

    fn moved_inwards_by(self, dimension: Dimension) -> Offset<Dimension> {
        if self == Offset::START {
            return Offset::from_start(dimension);
        }
        match dimension {
            Dimension::Pixels(pixels) => Offset {
                distance: Dimension::Pixels(-pixels),
                ..self
            },
            Dimension::Ems(ems) => Offset {
                distance: Dimension::Ems(-ems),
                ..self
            },
            Dimension::Rems(rems) => Offset {
                distance: Dimension::Rems(-rems),
                ..self
            },
            Dimension::Percent(percent) => Offset::at(self.percent - percent),
            Dimension::Auto => self,
        }
    }
}

impl PaintedPosition<Dimension> {
    const START: PaintedPosition<Dimension> = PaintedPosition {
        horizontal: Offset::START,
        vertical: Offset::START,
    };
}

impl Repeats {
    const BOTH: Repeats = Repeats {
        horizontal: Repeat::Repeat,
        vertical: Repeat::Repeat,
    };
}

impl Backgrounds {
    pub(crate) fn painted_pictures(&self) -> Vec<PaintedPicture> {
        let no_length = |_| Length::ZERO;
        let auto = |_| Length::Auto;
        self.images
            .iter()
            .enumerate()
            .filter_map(|(layer, image)| {
                Some(PaintedPicture {
                    url: image.clone()?,
                    size: value_at(layer, &self.sizes, PaintedSize::AUTO.map(auto)),
                    position: value_at(
                        layer,
                        &self.positions,
                        PaintedPosition::START.map(no_length),
                    ),
                    repeat: value_at(layer, &self.repeats, Repeats::BOTH),
                    origin: value_at(layer, &self.origins, BoxArea::Padding),
                    clip: value_at(layer, &self.clips, BoxArea::Border),
                })
            })
            .collect()
    }
}

impl Layer {
    fn read(value: &Value) -> Option<Layer> {
        let mut layer = Layer::default();
        let words = words_around_size_sign(value);
        let mut index = 0;
        while let Some(word) = words.get(index) {
            let lowercase = word.lowercase;
            index += 1;
            if let Some(image) = image(word) {
                set_once(&mut layer.image, image)?;
            } else if let Some(area) = box_area(lowercase) {
                layer.areas.push(area);
            } else if ATTACHMENTS.contains(&lowercase) {
                let had_attachment = std::mem::replace(&mut layer.has_attachment, true);
                (!had_attachment).then_some(())?;
            } else if let Some(colour) = Colour::written_as(lowercase) {
                set_once(&mut layer.colour, colour)?;
            } else if let Some((repeat, word_count)) = longest(&words[index - 1..], 2, repeats) {
                set_once(&mut layer.repeat, repeat)?;
                index += word_count - 1;
            } else {
                let (position, word_count) = longest(&words[index - 1..], 4, painted_position)?;
                set_once(&mut layer.position, position)?;
                index += word_count - 1;
                let has_size = words
                    .get(index)
                    .is_some_and(|next| next.lowercase.starts_with(SIZE_SIGN));
                if has_size {
                    let (size, word_count) = longest(&words[index + 1..], 2, painted_size)?;
                    layer.size = Some(size);
                    index += 1 + word_count;
                }
            }
        }
        let is_read = !words.is_empty() && layer.areas.len() <= 2;
        is_read.then_some(layer)
    }
}

pub(crate) fn shorthand(value: &Value) -> Vec<(Property, Specified)> {
    let layers: Option<Vec<Layer>> = layers_in(value).iter().map(Layer::read).collect();
    let Some(layers) = layers else {
        return Vec::new();
    };
    let Some((last, layers_above)) = layers.split_last() else {
        return Vec::new();
    };
    if layers_above.iter().any(|layer| layer.colour.is_some()) {
        return Vec::new();
    }
    let colour = last.colour.unwrap_or(Colour::Transparent);
    let origins = layers
        .iter()
        .map(|layer| layer.areas.first().copied().unwrap_or(BoxArea::Padding));
    let clips = layers
        .iter()
        .map(|layer| layer.areas.last().copied().unwrap_or(BoxArea::Border));
    let positions = layers
        .iter()
        .map(|layer| layer.position.unwrap_or(PaintedPosition::START));
    let sizes = layers
        .iter()
        .map(|layer| layer.size.unwrap_or(PaintedSize::AUTO));
    let repeats = layers
        .iter()
        .map(|layer| layer.repeat.unwrap_or(Repeats::BOTH));
    let images = layers.iter().map(|layer| layer.image.clone().flatten());
    vec![
        (
            Property::BackgroundColour,
            Specified::BackgroundColour(colour),
        ),
        (
            Property::BackgroundImage,
            Specified::BackgroundImages(images.collect()),
        ),
        (
            Property::BackgroundPosition,
            Specified::BackgroundPositions(positions.collect()),
        ),
        (
            Property::BackgroundSize,
            Specified::BackgroundSizes(sizes.collect()),
        ),
        (
            Property::BackgroundRepeat,
            Specified::BackgroundRepeats(repeats.collect()),
        ),
        (
            Property::BackgroundOrigin,
            Specified::BoxAreas(origins.collect()),
        ),
        (
            Property::BackgroundClip,
            Specified::BoxAreas(clips.collect()),
        ),
    ]
}

pub(crate) fn images(value: &Value) -> Option<Specified> {
    every_layer(value, |layer| match words_of(layer).as_slice() {
        [word] => image(word),
        _ => None,
    })
    .map(Specified::BackgroundImages)
}

pub(crate) fn positions(value: &Value) -> Option<Specified> {
    every_layer(value, |layer| painted_position(&words_of(layer)))
        .map(Specified::BackgroundPositions)
}

pub(crate) fn sizes(value: &Value) -> Option<Specified> {
    every_layer(value, |layer| painted_size(&words_of(layer))).map(Specified::BackgroundSizes)
}

pub(crate) fn repeats_by_layer(value: &Value) -> Option<Specified> {
    every_layer(value, |layer| repeats(&words_of(layer))).map(Specified::BackgroundRepeats)
}

pub(crate) fn box_areas(value: &Value) -> Option<Specified> {
    every_layer(value, |layer| box_area(layer.lowercase)).map(Specified::BoxAreas)
}

fn value_at<T: Copy>(layer: usize, values: &[T], initial: T) -> T {
    match values.len() {
        0 => initial,
        count => values[layer % count],
    }
}

fn set_once<T>(place: &mut Option<T>, value: T) -> Option<()> {
    place.replace(value).is_none().then_some(())
}

fn every_layer<T>(value: &Value, read: impl Fn(&Value) -> Option<T>) -> Option<Vec<T>> {
    layers_in(value).iter().map(read).collect()
}

fn layers_in<'a>(value: &Value<'a>) -> Vec<Value<'a>> {
    arguments_of(value.lowercase)
        .into_iter()
        .zip(arguments_of(value.written))
        .map(|(lowercase, written)| Value {
            lowercase,
            written,
            referrer: value.referrer,
        })
        .collect()
}

fn words_around_size_sign<'a>(value: &Value<'a>) -> Vec<Value<'a>> {
    let mut words = Vec::new();
    for word in words_of(value) {
        let mut scanner = Scanner::new(word.written);
        let sign_start = scanner.until(&[SIZE_SIGN]).len();
        let sign_end = match sign_start < word.written.len() {
            true => sign_start + SIZE_SIGN.len_utf8(),
            false => sign_start,
        };
        let parts = [
            0..sign_start,
            sign_start..sign_end,
            sign_end..word.written.len(),
        ];
        words.extend(
            parts
                .into_iter()
                .filter(|part| !part.is_empty())
                .map(|part| Value {
                    lowercase: &word.lowercase[part.clone()],
                    written: &word.written[part],
                    referrer: word.referrer,
                }),
        );
    }
    words
}

fn longest<T>(words: &[Value], most: usize, read: fn(&[Value]) -> Option<T>) -> Option<(T, usize)> {
    (1..=most.min(words.len()))
        .rev()
        .find_map(|word_count| Some((read(&words[..word_count])?, word_count)))
}

fn image(word: &Value) -> Option<Option<Url>> {
    if word.lowercase == NONE {
        return Some(None);
    }
    let (function, _) = word
        .lowercase
        .strip_suffix(FUNCTION_END)?
        .split_once(FUNCTION_START)?;
    match function {
        URL_FUNCTION => url_of(word).map(Some),
        _ => IMAGE_FUNCTIONS.contains(&function).then_some(None),
    }
}

fn box_area(word: &str) -> Option<BoxArea> {
    match word {
        "border-box" => Some(BoxArea::Border),
        "padding-box" => Some(BoxArea::Padding),
        "content-box" => Some(BoxArea::Content),
        _ => None,
    }
}

fn repeat(word: &str) -> Option<Repeat> {
    match word {
        "repeat" => Some(Repeat::Repeat),
        "space" => Some(Repeat::Space),
        "round" => Some(Repeat::Round),
        "no-repeat" => Some(Repeat::Once),
        _ => None,
    }
}

fn repeats(words: &[Value]) -> Option<Repeats> {
    let (horizontal, vertical) = match words {
        [word] => match word.lowercase {
            "repeat-x" => (Repeat::Repeat, Repeat::Once),
            "repeat-y" => (Repeat::Once, Repeat::Repeat),
            both => (repeat(both)?, repeat(both)?),
        },
        [horizontal, vertical] => (repeat(horizontal.lowercase)?, repeat(vertical.lowercase)?),
        _ => return None,
    };
    Some(Repeats {
        horizontal,
        vertical,
    })
}

fn painted_size(words: &[Value]) -> Option<PaintedSize<Dimension>> {
    let side = |word: &Value| dimension(word.lowercase, Signs::NotNegative, AutoValue::Allowed);
    match words {
        [word] if word.lowercase == "contain" => Some(PaintedSize::Contain),
        [word] if word.lowercase == "cover" => Some(PaintedSize::Cover),
        [width] => Some(PaintedSize::Given {
            width: side(width)?,
            height: Dimension::Auto,
        }),
        [width, height] => Some(PaintedSize::Given {
            width: side(width)?,
            height: side(height)?,
        }),
        _ => None,
    }
}

fn distance(word: &Value) -> Option<Dimension> {
    dimension(word.lowercase, Signs::Any, AutoValue::Refused)
}

fn edge(word: &Value) -> Option<Placement> {
    let (axis, offset) = match word.lowercase {
        "left" => (Axis::Horizontal, Offset::START),
        "right" => (Axis::Horizontal, Offset::END),
        "top" => (Axis::Vertical, Offset::START),
        "bottom" => (Axis::Vertical, Offset::END),
        "center" => (Axis::Either, Offset::CENTRE),
        _ => return None,
    };
    Some(Placement { axis, offset })
}

fn edge_or_distance(word: &Value, axis_of_distance: Axis) -> Option<Placement> {
    match distance(word) {
        Some(distance) => Some(Placement {
            axis: axis_of_distance,
            offset: Offset::from_start(distance),
        }),
        None => edge(word),
    }
}

fn painted_position(words: &[Value]) -> Option<PaintedPosition<Dimension>> {
    let (first, second) = match words {
        [word] => (
            edge_or_distance(word, Axis::Horizontal)?,
            Placement {
                axis: Axis::Either,
                offset: Offset::CENTRE,
            },
        ),
        [first, second] => (
            edge_or_distance(first, Axis::Horizontal)?,
            edge_or_distance(second, Axis::Vertical)?,
        ),
        _ => {
            let (first, after_first) = edge_with_distance(words)?;
            let (second, []) = edge_with_distance(after_first)? else {
                return None;
            };
            (first, second)
        }
    };
    let (horizontal, vertical) = match (first.axis, second.axis) {
        (Axis::Horizontal, Axis::Horizontal) | (Axis::Vertical, Axis::Vertical) => return None,
        (Axis::Vertical, _) | (_, Axis::Horizontal) => (second.offset, first.offset),
        _ => (first.offset, second.offset),
    };
    Some(PaintedPosition {
        horizontal,
        vertical,
    })
}

fn edge_with_distance<'a, 'v>(words: &'a [Value<'v>]) -> Option<(Placement, &'a [Value<'v>])> {
    let (word, rest) = words.split_first()?;
    let edge = edge(word)?;
    let next = rest.split_first().filter(|_| edge.axis != Axis::Either);
    let Some((distance, after_distance)) =
        next.and_then(|(next, after_next)| Some((distance(next)?, after_next)))
    else {
        return Some((edge, rest));
    };
    let moved = Placement {
        offset: edge.offset.moved_inwards_by(distance),
        ..edge
    };
    Some((moved, after_distance))
}
