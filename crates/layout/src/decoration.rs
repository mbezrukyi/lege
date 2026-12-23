use std::ops::Range;

use content::{BorderStyle, Decoration, Length, Sides};

use crate::Pixels;
use crate::pages::{Border, Corners, Ground, Side};
use crate::picture_size::Lengths;
use crate::wide_tables::Part;

const THINNEST_BORDER: Pixels = Pixels(1.0);
const NO_SIDES: Sides<Pixels> = Sides {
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
        }
    }

    pub(crate) fn is_visible(&self) -> bool {
        let Sides {
            top,
            right,
            bottom,
            left,
        } = self.edges;
        self.has_ground || [top, right, bottom, left].into_iter().any(Edge::is_drawn)
    }

    pub(crate) fn border_widths(&self) -> Sides<Pixels> {
        self.edges.map(|edge| edge.width)
    }

    pub(crate) fn draw(
        &self,
        sides: &Range<Pixels>,
        heights: &Range<Pixels>,
        wide_table_part: Option<&Part>,
        grounds: &mut Vec<Ground>,
        borders: &mut Vec<Border>,
    ) {
        if self.has_ground {
            grounds.push(ground_in(sides, heights, wide_table_part));
        }
        borders.extend(borders_around(&self.edges, sides, heights, wide_table_part));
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

pub(crate) fn ground_in(
    sides: &Range<Pixels>,
    heights: &Range<Pixels>,
    wide_table_part: Option<&Part>,
) -> Ground {
    Ground {
        left: sides.start,
        top: heights.start,
        width: sides.end - sides.start,
        height: heights.end - heights.start,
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
