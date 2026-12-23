use std::collections::HashMap;
use std::ops::Range;

use content::{
    BoxArea, DecoratedRunIndex, Offset, PaintedPicture, PaintedPicturesIndex, PaintedSize,
    PictureHref, PictureSize, Repeat, Repeats, Sides,
};

use crate::pages::{Fill, Ground, Line, Page};
use crate::picture_size::{Extent, Lengths};
use crate::{Pixels, TextDirection};

const LEAST_COPY_LENGTH: Pixels = Pixels(1.0);
const LEAST_SPACED_COPIES: f32 = 2.0;
const ROUNDING_ERROR: f32 = 0.001;

#[derive(Debug, Clone, PartialEq)]
pub struct Painting {
    pub(crate) pictures: PaintedPicturesIndex,
    pub(crate) borders: Sides<Pixels>,
    pub(crate) padding: Sides<Pixels>,
    pub(crate) part: Area,
    pub(crate) whole: Whole,
    pub(crate) copies: Vec<PictureCopies>,
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Whole {
    ThisPart,
    PartsOnPages(PartsKey),
    PartsOnLines {
        run: DecoratedRunIndex,
        text_direction: TextDirection,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) struct PartsKey {
    pub(crate) drawing: usize,
    pub(crate) layer: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Area {
    pub sides: Range<Pixels>,
    pub heights: Range<Pixels>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PictureCopies {
    pub href: PictureHref,
    pub across: CopiesInRow,
    pub down: CopiesInRow,
    pub shown: Area,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CopiesInRow {
    pub start: Pixels,
    pub length: Pixels,
    pub step: Option<Pixels>,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
struct RunOnPages {
    run: DecoratedRunIndex,
    repeated_on: Option<usize>,
}

#[derive(Default)]
struct PartLengths {
    heights_by_page: HashMap<PartsKey, Vec<(usize, Pixels)>>,
    widths_by_line: HashMap<RunOnPages, Vec<Pixels>>,
}

struct Around {
    before: Pixels,
    after: Pixels,
}

impl Area {
    pub(crate) fn width(&self) -> Pixels {
        self.sides.end - self.sides.start
    }

    pub(crate) fn height(&self) -> Pixels {
        self.heights.end - self.heights.start
    }

    pub(crate) fn at_own_corner(&self) -> Area {
        self.moved_by(-self.sides.start, -self.heights.start)
    }

    pub(crate) fn moved_by(&self, right: Pixels, down: Pixels) -> Area {
        Area {
            sides: self.sides.start + right..self.sides.end + right,
            heights: self.heights.start + down..self.heights.end + down,
        }
    }

    fn inset_by(&self, insets: Sides<Pixels>) -> Area {
        Area {
            sides: self.sides.start + insets.left..self.sides.end - insets.right,
            heights: self.heights.start + insets.top..self.heights.end - insets.bottom,
        }
    }

    fn shared_with(&self, other: &Area) -> Area {
        let shared = |one: &Range<Pixels>, other: &Range<Pixels>| {
            one.start.max(other.start)..one.end.min(other.end)
        };
        Area {
            sides: shared(&self.sides, &other.sides),
            heights: shared(&self.heights, &other.heights),
        }
    }

    fn is_empty(&self) -> bool {
        self.sides.start >= self.sides.end || self.heights.start >= self.heights.end
    }
}

impl CopiesInRow {
    pub fn are_side_by_side(&self) -> bool {
        self.step == Some(self.length)
    }

    pub fn joined_by(&self, count: usize) -> CopiesInRow {
        let length = self.length * count as f32;
        CopiesInRow {
            length,
            step: self.step.map(|_| length),
            ..*self
        }
    }

    pub fn starts_within(&self, shown: &Range<Pixels>) -> impl Iterator<Item = Pixels> + use<> {
        let CopiesInRow {
            start,
            length,
            step,
        } = *self;
        let shown = shown.clone();
        let first = step.map_or(0.0, |step| {
            ((shown.start - start - length) / step).floor() + 1.0
        });
        let does_repeat = step.is_some();
        let step = step.unwrap_or(Pixels::ZERO);
        let starts = (0..).map(move |index| start + step * (first + index as f32));
        let end = shown.end;
        starts
            .take(match does_repeat {
                true => usize::MAX,
                false => 1,
            })
            .take_while(move |start| *start < end)
            .filter(move |start| *start + length > shown.start)
    }

    fn along(
        origin: &Range<Pixels>,
        length: Pixels,
        offset: Offset,
        repeat: Repeat,
        text_size: Pixels,
    ) -> CopiesInRow {
        let room = origin.end - origin.start;
        let lengths = Lengths {
            text_size,
            percent_base: Some(room),
        };
        let distance = lengths.width(offset.distance).unwrap_or(Pixels::ZERO);
        let start = origin.start + (room - length) * offset.share_of_free_room + distance;
        let copy_count = (room / length + ROUNDING_ERROR).floor();
        match repeat {
            Repeat::Space if copy_count >= LEAST_SPACED_COPIES => CopiesInRow {
                start: origin.start,
                length,
                step: Some((room - length) / (copy_count - 1.0)),
            },
            Repeat::Once | Repeat::Space => CopiesInRow {
                start,
                length,
                step: None,
            },
            Repeat::Repeat | Repeat::Round => CopiesInRow {
                start,
                length,
                step: Some(length),
            },
        }
    }

    fn moved_by(self, distance: Pixels) -> CopiesInRow {
        CopiesInRow {
            start: self.start + distance,
            ..self
        }
    }
}

impl PictureCopies {
    fn of(
        picture: &PaintedPicture,
        painting: &Painting,
        whole: &Area,
        ground: &Area,
        text_size: Pixels,
    ) -> Option<PictureCopies> {
        let area = |area: BoxArea| {
            let without_borders = whole.inset_by(painting.borders);
            match area {
                BoxArea::Border => whole.clone(),
                BoxArea::Padding => without_borders,
                BoxArea::Content => without_borders.inset_by(painting.padding),
            }
        };
        let origin = area(picture.origin);
        let shown = area(picture.clip).shared_with(ground);
        let copy = copy_extent(
            picture.file.size,
            picture.size,
            picture.repeat,
            &origin,
            text_size,
        )?;
        let along = CopiesInRow::along;
        let Repeats {
            horizontal,
            vertical,
        } = picture.repeat;
        (!shown.is_empty()).then(|| PictureCopies {
            href: picture.file.href.clone(),
            across: along(
                &origin.sides,
                copy.width,
                picture.position.horizontal,
                horizontal,
                text_size,
            ),
            down: along(
                &origin.heights,
                copy.height,
                picture.position.vertical,
                vertical,
                text_size,
            ),
            shown,
        })
    }

    pub(crate) fn moved_by(&self, right: Pixels, down: Pixels) -> PictureCopies {
        PictureCopies {
            href: self.href.clone(),
            across: self.across.moved_by(right),
            down: self.down.moved_by(down),
            shown: self.shown.moved_by(right, down),
        }
    }
}

impl PartLengths {
    fn of(pages: &[Page]) -> PartLengths {
        let mut lengths = PartLengths::default();
        for (index, page) in pages.iter().enumerate() {
            for painting in page.grounds.iter().filter_map(Ground::painting) {
                if let Whole::PartsOnPages(key) = painting.whole {
                    let heights = lengths.heights_by_page.entry(key).or_default();
                    if heights.last().is_none_or(|(last, _)| *last != index) {
                        heights.push((index, painting.part.height()));
                    }
                }
            }
            for (lines, repeated_on) in [(&page.lines, None), (&page.repeated_lines, Some(index))] {
                let grounds = lines.iter().flat_map(|line| &line.grounds);
                for painting in grounds.filter_map(Ground::painting) {
                    if let Whole::PartsOnLines { run, .. } = painting.whole {
                        lengths
                            .widths_by_line
                            .entry(RunOnPages { run, repeated_on })
                            .or_default()
                            .push(painting.part.width());
                    }
                }
            }
        }
        lengths
    }

    fn heights_around(&self, key: PartsKey, page: usize) -> Around {
        let heights = self.heights_by_page.get(&key);
        let sum_where = |is_counted: &dyn Fn(usize) -> bool| {
            heights
                .into_iter()
                .flatten()
                .filter(|(part_page, _)| is_counted(*part_page))
                .fold(Pixels::ZERO, |sum, (_, height)| sum + *height)
        };
        Around {
            before: sum_where(&|part_page| part_page < page),
            after: sum_where(&|part_page| part_page > page),
        }
    }

    fn widths_around(&self, run: RunOnPages, line: usize) -> Around {
        let widths = self.widths_by_line.get(&run).map_or(&[][..], Vec::as_slice);
        let sum = |widths: &[Pixels]| widths.iter().fold(Pixels::ZERO, |sum, width| sum + *width);
        let (before, after) = widths.split_at(line.min(widths.len()));
        Around {
            before: sum(before),
            after: sum(after.get(1..).unwrap_or_default()),
        }
    }
}

pub(crate) fn lay_out_painted_pictures(
    pages: &mut [Page],
    pictures: &[Vec<PaintedPicture>],
    text_size: Pixels,
) {
    if pictures.is_empty() {
        return;
    }
    let lengths = PartLengths::of(pages);
    let mut lines_passed: HashMap<RunOnPages, usize> = HashMap::new();
    let mut lay_out_line = |line: &mut Line, repeated_on: Option<usize>| {
        for ground in &mut line.grounds {
            let whole = ground.painting().map(|painting| match painting.whole {
                Whole::PartsOnLines {
                    run,
                    text_direction,
                } => {
                    let run = RunOnPages { run, repeated_on };
                    let passed = lines_passed.entry(run).or_default();
                    let around = lengths.widths_around(run, *passed);
                    *passed += 1;
                    let [left, right] = match text_direction {
                        TextDirection::LeftToRight => [around.before, around.after],
                        TextDirection::RightToLeft => [around.after, around.before],
                    };
                    let part = &painting.part;
                    Area {
                        sides: part.sides.start - left..part.sides.end + right,
                        ..part.clone()
                    }
                }
                Whole::ThisPart | Whole::PartsOnPages(_) => painting.part.clone(),
            });
            if let Some(whole) = whole {
                ground.lay_out_copies(&whole, pictures, text_size);
            }
        }
    };
    for (index, page) in pages.iter_mut().enumerate() {
        for line in &mut page.lines {
            lay_out_line(line, None);
        }
        for line in &mut page.repeated_lines {
            lay_out_line(line, Some(index));
        }
        for ground in &mut page.grounds {
            let whole = ground.painting().map(|painting| {
                let part = &painting.part;
                match painting.whole {
                    Whole::PartsOnPages(key) => {
                        let around = lengths.heights_around(key, index);
                        Area {
                            heights: part.heights.start - around.before
                                ..part.heights.end + around.after,
                            ..part.clone()
                        }
                    }
                    Whole::ThisPart | Whole::PartsOnLines { .. } => part.clone(),
                }
            });
            if let Some(whole) = whole {
                ground.lay_out_copies(&whole, pictures, text_size);
            }
        }
    }
}

impl Ground {
    fn painting(&self) -> Option<&Painting> {
        match &self.fill {
            Fill::Grey => None,
            Fill::Pictures(painting) => Some(painting),
        }
    }

    fn lay_out_copies(
        &mut self,
        whole: &Area,
        pictures: &[Vec<PaintedPicture>],
        text_size: Pixels,
    ) {
        let ground = Area {
            sides: Pixels::ZERO..self.width,
            heights: Pixels::ZERO..self.height,
        };
        if let Fill::Pictures(painting) = &mut self.fill
            && let Some(pictures) = pictures.get(painting.pictures.0)
        {
            painting.copies = pictures
                .iter()
                .rev()
                .filter_map(|picture| {
                    PictureCopies::of(picture, painting, whole, &ground, text_size)
                })
                .collect();
        }
    }
}

fn copy_extent(
    own_size: PictureSize,
    size: PaintedSize,
    repeat: Repeats,
    origin: &Area,
    text_size: Pixels,
) -> Option<Extent> {
    let own = Extent {
        width: Pixels(own_size.width.max(1) as f32),
        height: Pixels(own_size.height.max(1) as f32),
    };
    let room = Extent {
        width: origin.width(),
        height: origin.height(),
    };
    let own_by = |share: f32| Extent {
        width: own.width * share,
        height: own.height * share,
    };
    let (share_of_width, share_of_height) = (room.width / own.width, room.height / own.height);
    let given_along = |length: content::Length, room: Pixels| {
        let percent_base = Some(room);
        Lengths {
            text_size,
            percent_base,
        }
        .width(length)
    };
    let (extent, has_auto_width, has_auto_height) = match size {
        PaintedSize::Contain => (own_by(share_of_width.min(share_of_height)), false, false),
        PaintedSize::Cover => (own_by(share_of_width.max(share_of_height)), false, false),
        PaintedSize::Given { width, height } => {
            let width = given_along(width, room.width);
            let height = given_along(height, room.height);
            let extent = match (width, height) {
                (Some(width), Some(height)) => Extent { width, height },
                (Some(width), None) => own_by(width / own.width),
                (None, Some(height)) => own_by(height / own.height),
                (None, None) => own,
            };
            (extent, width.is_none(), height.is_none())
        }
    };
    let is_shown = |extent: &Extent| extent.width > Pixels::ZERO && extent.height > Pixels::ZERO;
    if !is_shown(&extent) {
        return None;
    }
    let rounded = |length: Pixels, room: Pixels| room / (room / length).round().max(1.0);
    let is_width_rounded = repeat.horizontal == Repeat::Round;
    let is_height_rounded = repeat.vertical == Repeat::Round;
    let mut copy = extent;
    if is_width_rounded {
        copy.width = rounded(extent.width, room.width);
    }
    if is_height_rounded {
        copy.height = rounded(extent.height, room.height);
    }
    if is_width_rounded && !is_height_rounded && has_auto_height {
        copy.height = copy.width * (own.height / own.width);
    }
    if is_height_rounded && !is_width_rounded && has_auto_width {
        copy.width = copy.height * (own.width / own.height);
    }
    is_shown(&copy).then(|| Extent {
        width: copy.width.max(LEAST_COPY_LENGTH),
        height: copy.height.max(LEAST_COPY_LENGTH),
    })
}

#[cfg(test)]
mod tests;
