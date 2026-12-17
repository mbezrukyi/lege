use gpui::{Hsla, Rgba};
use layout::Tone;
use session::Theme;
use session::config::{Colour, Settings};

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
    pub(crate) picture_ground_share: f32,
}

const DARK_PICTURE_GROUND_SHARE: f32 = 0.3;
const LIGHT_PICTURE_GROUND_SHARE: f32 = 0.0;
const COVERED_PAGE_GROUND_SHARE: f32 = 0.6;
const LARGEST_CHANNEL: f32 = 255.0;
const OPAQUE: f32 = 1.0;

fn rgba_of(colour: Colour) -> Rgba {
    Rgba {
        r: f32::from(colour.red) / LARGEST_CHANNEL,
        g: f32::from(colour.green) / LARGEST_CHANNEL,
        b: f32::from(colour.blue) / LARGEST_CHANNEL,
        a: OPAQUE,
    }
}

impl Colours {
    pub(crate) fn of(theme: Theme, settings: &Settings) -> Colours {
        let colours = settings.colours_of(theme);
        Colours {
            ground: rgba_of(colours.ground),
            text: rgba_of(colours.text),
            grey_text: rgba_of(colours.grey_text),
            box_fill: rgba_of(colours.box_fill),
            hairline: rgba_of(colours.hairline),
            selected_row: rgba_of(colours.selected_row),
            accent: rgba_of(colours.accent),
            other_matches: rgba_of(colours.other_matches),
            error: rgba_of(colours.error),
            book_icon: rgba_of(colours.book_icon),
            picture_ground_share: match theme {
                Theme::Dark => DARK_PICTURE_GROUND_SHARE,
                Theme::Light => LIGHT_PICTURE_GROUND_SHARE,
            },
        }
    }

    pub(crate) fn colour_of(&self, tone: Tone) -> Hsla {
        Hsla::from(match tone {
            Tone::Text => self.text,
            Tone::Grey => self.grey_text,
        })
    }

    pub(crate) fn page_dimming(&self) -> Hsla {
        Hsla::from(self.ground).opacity(COVERED_PAGE_GROUND_SHARE)
    }

    pub(crate) fn picture_dimming(&self) -> Hsla {
        Hsla::from(self.ground).opacity(self.picture_ground_share)
    }
}
