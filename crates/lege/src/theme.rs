use gpui::{Rgba, rgb};

pub(crate) struct Theme {
    pub(crate) ground: Rgba,
    pub(crate) text: Rgba,
}

const DARK_GROUND: u32 = 0x1e2227;
const DARK_TEXT: u32 = 0xc9ced6;

impl Theme {
    pub(crate) fn dark() -> Theme {
        Theme {
            ground: rgb(DARK_GROUND),
            text: rgb(DARK_TEXT),
        }
    }
}
