use gpui::{Hsla, Rgba, rgb};
use layout::Tone;
use session::Theme;

#[derive(Clone, Copy)]
pub(crate) struct Colours {
    pub(crate) ground: Rgba,
    pub(crate) text: Rgba,
    pub(crate) grey_text: Rgba,
    pub(crate) box_fill: Rgba,
    pub(crate) hairline: Rgba,
    pub(crate) selected_row: Rgba,
    pub(crate) accent: Rgba,
    pub(crate) other_matches: Rgba,
    pub(crate) error: Rgba,
    pub(crate) book_icon: Rgba,
    pub(crate) share_of_ground_over_a_picture: f32,
}

const DARK_GROUND: u32 = 0x1e2227;
const DARK_TEXT: u32 = 0xc9ced6;
const DARK_GREY_TEXT: u32 = 0x7c8187;
const DARK_BOX_FILL: u32 = 0x2a2e33;
const DARK_HAIRLINE: u32 = 0x44484e;
const DARK_SELECTED_ROW: u32 = 0x383c41;
const DARK_ACCENT: u32 = 0xd8a657;
const DARK_OTHER_MATCHES: u32 = 0x5a4a22;
const DARK_ERROR: u32 = 0xe0876a;
const DARK_BOOK_ICON: u32 = 0x7f9cb8;
const DARK_SHARE_OF_GROUND_OVER_A_PICTURE: f32 = 0.3;
const LIGHT_GROUND: u32 = 0xd3ccbc;
const LIGHT_TEXT: u32 = 0x2b2722;
const LIGHT_GREY_TEXT: u32 = 0x5e574b;
const LIGHT_BOX_FILL: u32 = 0xc7bfad;
const LIGHT_HAIRLINE: u32 = 0xa39a86;
const LIGHT_SELECTED_ROW: u32 = 0xb8af9b;
const LIGHT_ACCENT: u32 = 0xa8690a;
const LIGHT_OTHER_MATCHES: u32 = 0xc9b27a;
const LIGHT_ERROR: u32 = 0xa23b1f;
const LIGHT_BOOK_ICON: u32 = 0x3f6183;
const LIGHT_SHARE_OF_GROUND_OVER_A_PICTURE: f32 = 0.0;
const SHARE_OF_GROUND_OVER_THE_PAGE_UNDER_A_BOX: f32 = 0.6;

impl Colours {
    pub(crate) fn of(theme: Theme) -> Colours {
        match theme {
            Theme::Dark => Colours {
                ground: rgb(DARK_GROUND),
                text: rgb(DARK_TEXT),
                grey_text: rgb(DARK_GREY_TEXT),
                box_fill: rgb(DARK_BOX_FILL),
                hairline: rgb(DARK_HAIRLINE),
                selected_row: rgb(DARK_SELECTED_ROW),
                accent: rgb(DARK_ACCENT),
                other_matches: rgb(DARK_OTHER_MATCHES),
                error: rgb(DARK_ERROR),
                book_icon: rgb(DARK_BOOK_ICON),
                share_of_ground_over_a_picture: DARK_SHARE_OF_GROUND_OVER_A_PICTURE,
            },
            Theme::Light => Colours {
                ground: rgb(LIGHT_GROUND),
                text: rgb(LIGHT_TEXT),
                grey_text: rgb(LIGHT_GREY_TEXT),
                box_fill: rgb(LIGHT_BOX_FILL),
                hairline: rgb(LIGHT_HAIRLINE),
                selected_row: rgb(LIGHT_SELECTED_ROW),
                accent: rgb(LIGHT_ACCENT),
                other_matches: rgb(LIGHT_OTHER_MATCHES),
                error: rgb(LIGHT_ERROR),
                book_icon: rgb(LIGHT_BOOK_ICON),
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

    pub(crate) fn dimming_of_the_page_under_a_box(&self) -> Hsla {
        Hsla::from(self.ground).opacity(SHARE_OF_GROUND_OVER_THE_PAGE_UNDER_A_BOX)
    }

    pub(crate) fn dimming_of_a_picture(&self) -> Hsla {
        Hsla::from(self.ground).opacity(self.share_of_ground_over_a_picture)
    }
}
