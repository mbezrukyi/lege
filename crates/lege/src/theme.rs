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
    pub(crate) share_of_ground_over_a_picture: f32,
}

const DARK_SHARE_OF_GROUND_OVER_A_PICTURE: f32 = 0.3;
const LIGHT_SHARE_OF_GROUND_OVER_A_PICTURE: f32 = 0.0;
const SHARE_OF_GROUND_OVER_THE_PAGE_UNDER_A_BOX: f32 = 0.6;
const MOST_OF_A_PART_OF_A_COLOUR: f32 = 255.0;
const OPAQUE: f32 = 1.0;

fn rgba_of(colour: Colour) -> Rgba {
    Rgba {
        r: f32::from(colour.red) / MOST_OF_A_PART_OF_A_COLOUR,
        g: f32::from(colour.green) / MOST_OF_A_PART_OF_A_COLOUR,
        b: f32::from(colour.blue) / MOST_OF_A_PART_OF_A_COLOUR,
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
            share_of_ground_over_a_picture: match theme {
                Theme::Dark => DARK_SHARE_OF_GROUND_OVER_A_PICTURE,
                Theme::Light => LIGHT_SHARE_OF_GROUND_OVER_A_PICTURE,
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
