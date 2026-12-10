use gpui::{Hsla, Rgba, rgb};
use layout::Tone;
use session::Theme;

pub(crate) struct Colours {
    pub(crate) ground: Rgba,
    pub(crate) text: Rgba,
    pub(crate) grey_text: Rgba,
    pub(crate) share_of_ground_over_a_picture: f32,
}

const DARK_GROUND: u32 = 0x1e2227;
const DARK_TEXT: u32 = 0xc9ced6;
const DARK_GREY_TEXT: u32 = 0x7c8187;
const DARK_SHARE_OF_GROUND_OVER_A_PICTURE: f32 = 0.3;
const LIGHT_GROUND: u32 = 0xd3ccbc;
const LIGHT_TEXT: u32 = 0x2b2722;
const LIGHT_GREY_TEXT: u32 = 0x5e574b;
const LIGHT_SHARE_OF_GROUND_OVER_A_PICTURE: f32 = 0.0;

impl Colours {
    pub(crate) fn of(theme: Theme) -> Colours {
        match theme {
            Theme::Dark => Colours {
                ground: rgb(DARK_GROUND),
                text: rgb(DARK_TEXT),
                grey_text: rgb(DARK_GREY_TEXT),
                share_of_ground_over_a_picture: DARK_SHARE_OF_GROUND_OVER_A_PICTURE,
            },
            Theme::Light => Colours {
                ground: rgb(LIGHT_GROUND),
                text: rgb(LIGHT_TEXT),
                grey_text: rgb(LIGHT_GREY_TEXT),
                share_of_ground_over_a_picture: LIGHT_SHARE_OF_GROUND_OVER_A_PICTURE,
            },
        }
    }

    pub(crate) fn color_of(&self, tone: Tone) -> Hsla {
        Hsla::from(match tone {
            Tone::Text => self.text,
            Tone::Grey => self.grey_text,
        })
    }

    pub(crate) fn dimming_of_a_picture(&self) -> Hsla {
        Hsla::from(self.ground).opacity(self.share_of_ground_over_a_picture)
    }
}
