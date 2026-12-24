use content::{Length, PictureSize, PictureStyle};

use crate::Pixels;

const NO_LIMIT: Pixels = Pixels(f32::INFINITY);

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Extent {
    pub(crate) width: Pixels,
    pub(crate) height: Pixels,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Lengths {
    pub(crate) text_size: Pixels,
    pub(crate) percent_base: Option<Pixels>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct GivenSides {
    pub(crate) width: Option<Pixels>,
    pub(crate) height: Option<Pixels>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct Limits {
    min_width: Pixels,
    max_width: Pixels,
    min_height: Pixels,
    max_height: Pixels,
}

pub(crate) fn extent_of(own_size: PictureSize, style: &PictureStyle, lengths: Lengths) -> Extent {
    let own = Extent {
        width: Pixels(own_size.width.max(1) as f32),
        height: Pixels(own_size.height.max(1) as f32),
    };
    let limits = Limits::of(style, lengths);
    match (lengths.width(style.width), lengths.height(style.height)) {
        (Some(width), Some(height)) => Extent {
            width: limits.width(width),
            height: limits.height(height),
        },
        (Some(width), None) => {
            let width = limits.width(width);
            Extent {
                width,
                height: limits.height(width * (own.height / own.width)),
            }
        }
        (None, Some(height)) => {
            let height = limits.height(height);
            Extent {
                width: limits.width(height * (own.width / own.height)),
                height,
            }
        }
        (None, None) => limits.keeping_shape_of(own),
    }
}

pub(crate) fn empty_extent(style: &PictureStyle, own: Extent, lengths: Lengths) -> Extent {
    let limits = Limits::of(style, lengths);
    Extent {
        width: limits.width(lengths.width(style.width).unwrap_or(own.width)),
        height: limits.height(lengths.height(style.height).unwrap_or(own.height)),
    }
}

pub(crate) fn given_sides(style: &PictureStyle, lengths: Lengths) -> GivenSides {
    let limits = Limits::of(style, lengths);
    GivenSides {
        width: lengths.width(style.width).map(|width| limits.width(width)),
        height: lengths
            .height(style.height)
            .map(|height| limits.height(height)),
    }
}

impl Extent {
    pub(crate) const EMPTY: Extent = Extent {
        width: Pixels::ZERO,
        height: Pixels::ZERO,
    };

    pub(crate) fn shrunk_to(self, room_width: Pixels, room_height: Pixels) -> Extent {
        let share_of = |length: Pixels, room: Pixels| {
            let room = room.max(Pixels::ZERO);
            if length > room { room / length } else { 1.0 }
        };
        let share = share_of(self.width, room_width).min(share_of(self.height, room_height));
        Extent {
            width: self.width * share,
            height: self.height * share,
        }
    }
}

impl Lengths {
    pub(crate) fn width(self, length: Length) -> Option<Pixels> {
        match length {
            Length::Pixels(pixels) => Some(pixels),
            Length::TextSizes(text_sizes) => Some(self.text_size * text_sizes),
            Length::Percent(share) => self.percent_base.map(|base| base * share),
            Length::Auto => None,
        }
    }

    pub(crate) fn height(self, length: Length) -> Option<Pixels> {
        match length {
            Length::Percent(_) => None,
            length => self.width(length),
        }
    }
}

impl Limits {
    fn of(style: &PictureStyle, lengths: Lengths) -> Limits {
        let min_width = lengths.width(style.min_width).unwrap_or(Pixels::ZERO);
        let min_height = lengths.height(style.min_height).unwrap_or(Pixels::ZERO);
        Limits {
            min_width,
            max_width: style
                .max_width
                .and_then(|width| lengths.width(width))
                .map_or(NO_LIMIT, |width| width.max(min_width)),
            min_height,
            max_height: style
                .max_height
                .and_then(|height| lengths.height(height))
                .map_or(NO_LIMIT, |height| height.max(min_height)),
        }
    }

    fn width(self, width: Pixels) -> Pixels {
        width.min(self.max_width).max(self.min_width)
    }

    fn height(self, height: Pixels) -> Pixels {
        height.min(self.max_height).max(self.min_height)
    }

    fn keeping_shape_of(self, own: Extent) -> Extent {
        let Limits {
            min_width,
            max_width,
            min_height,
            max_height,
        } = self;
        let Extent { width, height } = own;
        let height_for = |width: Pixels| width * (own.height / own.width);
        let width_for = |height: Pixels| height * (own.width / own.height);
        let (width, height) = if width > max_width && height > max_height {
            if max_width / width <= max_height / height {
                (max_width, min_height.max(height_for(max_width)))
            } else {
                (min_width.max(width_for(max_height)), max_height)
            }
        } else if width < min_width && height < min_height {
            if min_width / width <= min_height / height {
                (max_width.min(width_for(min_height)), min_height)
            } else {
                (min_width, max_height.min(height_for(min_width)))
            }
        } else if width < min_width && height > max_height {
            (min_width, max_height)
        } else if width > max_width && height < min_height {
            (max_width, min_height)
        } else if width > max_width {
            (max_width, min_height.max(height_for(max_width)))
        } else if width < min_width {
            (min_width, max_height.min(height_for(min_width)))
        } else if height > max_height {
            (min_width.max(width_for(max_height)), max_height)
        } else if height < min_height {
            (max_width.min(width_for(min_height)), min_height)
        } else {
            (width, height)
        };
        Extent { width, height }
    }
}

#[cfg(test)]
mod tests;
