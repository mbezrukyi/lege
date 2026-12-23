use std::ops::Range;

use content::{BorderStyle, Decoration, Length, PaintedPicturesIndex, Sides};

use crate::Pixels;
use crate::pages::{Border, Corners, Fill, Ground, Side};
use crate::painting::{Area, Painting, Whole};
use crate::picture_size::Lengths;
use crate::wide_tables::Part;

const THINNEST_BORDER: Pixels = Pixels(1.0);
pub(crate) const NO_SIDES: Sides<Pixels> = Sides {
    top: Pixels::ZERO,
    right: Pixels::ZERO,
    bottom: Pixels::ZERO,
    left: Pixels::ZERO,
};

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Edge {
    pub(crate) width: Pixels,
    pub(crate) style: BorderStyle,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Look {
    pub(crate) edges: Sides<Edge>,
    pub(crate) has_ground: bool,
    pub(crate) painted_pictures: Option<PaintedPicturesIndex>,
}

pub(crate) struct DecoratedPart<'a> {
    pub(crate) area: Area,
    pub(crate) cut_sides: Sides<bool>,
    pub(crate) padding: Sides<Pixels>,
    pub(crate) whole: Whole,
    pub(crate) wide_table_part: Option<&'a Part>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Surround {
    pub(crate) margin: Sides<Pixels>,
    pub(crate) padding: Sides<Pixels>,
    pub(crate) look: Look,
}

impl Edge {
    pub(crate) const NONE: Edge = Edge {
        width: Pixels::ZERO,
        style: BorderStyle::None,
    };

    pub(crate) fn of(border: content::Border, text_size: Pixels) -> Edge {
        let lengths = Lengths {
            text_size,
            percent_base: None,
        };
        Edge {
            width: match lengths.width(border.width.into()) {
                Some(Pixels(width)) if width > 0.0 => Pixels(width.floor()).max(THINNEST_BORDER),
                _ => Pixels::ZERO,
            },
            style: border.style,
        }
    }

    pub(crate) fn is_drawn(self) -> bool {
        self.width > Pixels::ZERO
    }
}

impl Look {
    pub(crate) fn of(decoration: Decoration, text_size: Pixels) -> Look {
        Look {
            edges: decoration.border.map(|border| Edge::of(border, text_size)),
            has_ground: decoration.has_ground,
            painted_pictures: decoration.painted_pictures,
        }
    }

    pub(crate) fn is_visible(&self) -> bool {
        let Sides {
            top,
            right,
            bottom,
            left,
        } = self.edges;
        self.has_ground
            || self.painted_pictures.is_some()
            || [top, right, bottom, left].into_iter().any(Edge::is_drawn)
    }

    pub(crate) fn border_widths(&self) -> Sides<Pixels> {
        self.edges.map(|edge| edge.width)
    }

    pub(crate) fn grounds_of(&self, part: DecoratedPart) -> impl Iterator<Item = Ground> + use<> {
        let DecoratedPart {
            area,
            padding,
            whole,
            wide_table_part,
            ..
        } = part;
        let grey = self
            .has_ground
            .then(|| ground_in(&area, Fill::Grey, wide_table_part));
        let pictures = self.painted_pictures.map(|pictures| {
            let painting = Painting {
                pictures,
                borders: self.border_widths(),
                padding,
                part: area.at_own_corner(),
                whole,
                copies: Vec::new(),
            };
            ground_in(&area, Fill::Pictures(painting), wide_table_part)
        });
        grey.into_iter().chain(pictures)
    }

    pub(crate) fn borders_of(&self, part: &DecoratedPart) -> impl Iterator<Item = Border> + use<> {
        let edge = |edge: Edge, is_cut: bool| match is_cut {
            true => Edge::NONE,
            false => edge,
        };
        let cut = &part.cut_sides;
        let edges = Sides {
            top: edge(self.edges.top, cut.top),
            right: edge(self.edges.right, cut.right),
            bottom: edge(self.edges.bottom, cut.bottom),
            left: edge(self.edges.left, cut.left),
        };
        let Area { sides, heights } = &part.area;
        borders_around(&edges, sides, heights, part.wide_table_part)
    }
}

impl<'a> DecoratedPart<'a> {
    pub(crate) fn whole(area: Area, padding: Sides<Pixels>) -> DecoratedPart<'a> {
        DecoratedPart {
            area,
            cut_sides: Sides::all(false),
            padding,
            whole: Whole::ThisPart,
            wide_table_part: None,
        }
    }
}

impl Surround {
    pub(crate) const NONE: Surround = Surround {
        margin: NO_SIDES,
        padding: NO_SIDES,
        look: Look {
            edges: Sides {
                top: Edge::NONE,
                right: Edge::NONE,
                bottom: Edge::NONE,
                left: Edge::NONE,
            },
            has_ground: false,
            painted_pictures: None,
        },
    };

    pub(crate) fn of(
        margin: Sides<Length>,
        padding: Sides<Length>,
        decoration: Decoration,
        lengths: Lengths,
    ) -> Surround {
        let resolved = |side: Length| lengths.width(side).unwrap_or(Pixels::ZERO);
        Surround {
            margin: margin.map(resolved),
            padding: padding.map(resolved),
            look: Look::of(decoration, lengths.text_size),
        }
    }

    pub(crate) fn inside_margin(&self) -> Sides<Pixels> {
        sum_of(self.padding, self.look.border_widths())
    }

    pub(crate) fn insets(&self) -> Sides<Pixels> {
        sum_of(self.margin, self.inside_margin())
    }
}

pub(crate) fn sum_of(one: Sides<Pixels>, other: Sides<Pixels>) -> Sides<Pixels> {
    Sides {
        top: one.top + other.top,
        right: one.right + other.right,
        bottom: one.bottom + other.bottom,
        left: one.left + other.left,
    }
}

pub(crate) fn ground_in(area: &Area, fill: Fill, wide_table_part: Option<&Part>) -> Ground {
    Ground {
        left: area.sides.start,
        top: area.heights.start,
        width: area.width(),
        height: area.height(),
        fill,
        wide_table_part: wide_table_part.cloned(),
    }
}

pub(crate) fn border_in(
    side: Side,
    edge: Edge,
    corners: Corners,
    sides: Range<Pixels>,
    heights: Range<Pixels>,
    wide_table_part: Option<&Part>,
) -> Option<Border> {
    edge.is_drawn().then(|| Border {
        left: sides.start,
        top: heights.start,
        width: sides.end - sides.start,
        height: heights.end - heights.start,
        side,
        style: edge.style,
        corners,
        wide_table_part: wide_table_part.cloned(),
    })
}

pub(crate) fn borders_around(
    edges: &Sides<Edge>,
    sides: &Range<Pixels>,
    heights: &Range<Pixels>,
    wide_table_part: Option<&Part>,
) -> impl Iterator<Item = Border> + use<> {
    let left_and_right = Corners {
        start: edges.left.width,
        end: edges.right.width,
    };
    let top_and_bottom = Corners {
        start: edges.top.width,
        end: edges.bottom.width,
    };
    let across = |side: Side, edge: Edge, heights: Range<Pixels>| {
        border_in(
            side,
            edge,
            left_and_right,
            sides.clone(),
            heights,
            wide_table_part,
        )
    };
    let down = |side: Side, edge: Edge, sides: Range<Pixels>| {
        border_in(
            side,
            edge,
            top_and_bottom,
            sides,
            heights.clone(),
            wide_table_part,
        )
    };
    let Sides {
        top,
        right,
        bottom,
        left,
    } = *edges;
    [
        across(Side::Top, top, heights.start..heights.start + top.width),
        across(
            Side::Bottom,
            bottom,
            heights.end - bottom.width..heights.end,
        ),
        down(Side::Left, left, sides.start..sides.start + left.width),
        down(Side::Right, right, sides.end - right.width..sides.end),
    ]
    .into_iter()
    .flatten()
}
