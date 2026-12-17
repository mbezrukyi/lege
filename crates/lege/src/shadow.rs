use gpui::{BoxShadow, Hsla, Pixels, px};

use crate::theme::Colours;

#[derive(Clone, Copy)]
struct Reach {
    drop: Pixels,
    blur: Pixels,
}

const WIDE_HAZE: Reach = Reach {
    drop: px(18.0),
    blur: px(28.0),
};
const WIDE_EDGE: Reach = Reach {
    drop: px(3.0),
    blur: px(5.0),
};
const NARROW_HAZE: Reach = Reach {
    drop: px(4.0),
    blur: px(8.0),
};
const NARROW_EDGE: Reach = Reach {
    drop: px(1.0),
    blur: px(1.5),
};

pub(crate) fn wide(colours: &Colours) -> Vec<BoxShadow> {
    vec![
        layer(WIDE_HAZE, colours.shadow_haze),
        layer(WIDE_EDGE, colours.shadow_edge),
    ]
}

pub(crate) fn narrow(colours: &Colours) -> Vec<BoxShadow> {
    vec![
        layer(NARROW_HAZE, colours.shadow_haze),
        layer(NARROW_EDGE, colours.shadow_edge),
    ]
}

fn layer(reach: Reach, colour: Hsla) -> BoxShadow {
    BoxShadow::new(Pixels::ZERO, reach.drop, colour).blur_radius(reach.blur)
}
