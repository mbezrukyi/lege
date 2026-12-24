use gpui::{BoxShadow, Hsla, Pixels, Rems, rems};

use crate::theme::Colours;

#[derive(Clone, Copy)]
struct Reach {
    drop: Rems,
    blur: Rems,
}

const WIDE_HAZE: Reach = Reach {
    drop: rems(18.0),
    blur: rems(28.0),
};
const WIDE_EDGE: Reach = Reach {
    drop: rems(3.0),
    blur: rems(5.0),
};
const NARROW_HAZE: Reach = Reach {
    drop: rems(4.0),
    blur: rems(8.0),
};
const NARROW_EDGE: Reach = Reach {
    drop: rems(1.0),
    blur: rems(1.5),
};

pub(crate) fn wide(colours: &Colours, window: &gpui::Window) -> Vec<BoxShadow> {
    vec![
        layer(WIDE_HAZE, colours.shadow_haze, window),
        layer(WIDE_EDGE, colours.shadow_edge, window),
    ]
}

pub(crate) fn narrow(colours: &Colours, window: &gpui::Window) -> Vec<BoxShadow> {
    vec![
        layer(NARROW_HAZE, colours.shadow_haze, window),
        layer(NARROW_EDGE, colours.shadow_edge, window),
    ]
}

fn layer(reach: Reach, colour: Hsla, window: &gpui::Window) -> BoxShadow {
    let rem_size = window.rem_size();
    BoxShadow::new(Pixels::ZERO, reach.drop.to_pixels(rem_size), colour)
        .blur_radius(reach.blur.to_pixels(rem_size))
}
