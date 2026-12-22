use gpui::{Hsla, Rgba, rgba};
use layout::Tone;
use session::Theme;
use session::config::{Colour, Settings};

#[derive(Clone, Copy)]
pub(crate) struct Colours {
    pub(crate) ground: Rgba,
    pub(crate) text: Rgba,
    pub(crate) grey_text: Rgba,
    pub(crate) grey_ground: Rgba,
    pub(crate) shadowed_border: Rgba,
    pub(crate) lit_border: Rgba,
    pub(crate) box_fill: Rgba,
    pub(crate) grey_fill: Rgba,
    pub(crate) selected_row: Rgba,
    pub(crate) accent: Rgba,
    pub(crate) other_matches: Rgba,
    pub(crate) error: Rgba,
    pub(crate) book_icon: Rgba,
    pub(crate) picture_ground_share: f32,
    pub(crate) shadow_haze: Hsla,
    pub(crate) shadow_edge: Hsla,
}

#[derive(Debug, PartialEq)]
struct BorderShades {
    shadowed: Colour,
    lit: Colour,
}

const DARK_PICTURE_GROUND_SHARE: f32 = 0.3;
const LIGHT_PICTURE_GROUND_SHARE: f32 = 0.0;
const DARK_SHADOW_HAZE: u32 = 0x000000bf;
const DARK_SHADOW_EDGE: u32 = 0x00000099;
const LIGHT_SHADOW_HAZE: u32 = 0x3a2e1866;
const LIGHT_SHADOW_EDGE: u32 = 0x3a2e1847;
const COVERED_PAGE_GROUND_SHARE: f32 = 0.6;
const BLACK: Colour = Colour::of(0x000000);
const SHADES_OF_BLACK_BORDER: BorderShades = BorderShades {
    shadowed: Colour::of(0x4c4c4c),
    lit: Colour::of(0xb2b2b2),
};
const LARGEST_CHANNEL: f32 = 255.0;
const OPAQUE: f32 = 1.0;

impl BorderShades {
    fn of(grey: Colour) -> BorderShades {
        if grey == BLACK {
            return SHADES_OF_BLACK_BORDER;
        }
        let two_thirds_of = |channel: u8| channel - channel.div_ceil(3);
        BorderShades {
            shadowed: Colour {
                red: two_thirds_of(grey.red),
                green: two_thirds_of(grey.green),
                blue: two_thirds_of(grey.blue),
            },
            lit: grey,
        }
    }
}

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
        let border_shades = BorderShades::of(colours.grey_text);
        let (picture_ground_share, shadow_haze, shadow_edge) = match theme {
            Theme::Dark => (
                DARK_PICTURE_GROUND_SHARE,
                DARK_SHADOW_HAZE,
                DARK_SHADOW_EDGE,
            ),
            Theme::Light => (
                LIGHT_PICTURE_GROUND_SHARE,
                LIGHT_SHADOW_HAZE,
                LIGHT_SHADOW_EDGE,
            ),
        };
        Colours {
            ground: rgba_of(colours.ground),
            text: rgba_of(colours.text),
            grey_text: rgba_of(colours.grey_text),
            grey_ground: rgba_of(colours.grey_ground),
            shadowed_border: rgba_of(border_shades.shadowed),
            lit_border: rgba_of(border_shades.lit),
            box_fill: rgba_of(colours.box_fill),
            grey_fill: rgba_of(colours.grey_fill),
            selected_row: rgba_of(colours.selected_row),
            accent: rgba_of(colours.accent),
            other_matches: rgba_of(colours.other_matches),
            error: rgba_of(colours.error),
            book_icon: rgba_of(colours.book_icon),
            picture_ground_share,
            shadow_haze: rgba(shadow_haze).into(),
            shadow_edge: rgba(shadow_edge).into(),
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

    pub(crate) fn picture_dimming(&self, ground: Hsla) -> Hsla {
        ground.opacity(self.picture_ground_share)
    }
}

#[cfg(test)]
mod tests;
