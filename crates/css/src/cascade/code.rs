use super::{Display, Length, Sides, Size, Style};
use crate::fonts::GenericFamily;

const CODE_ELEMENTS: [&str; 8] = [
    "pre",
    "listing",
    "xmp",
    "plaintext",
    "code",
    "kbd",
    "samp",
    "tt",
];
const EMS_BESIDE_INLINE_CODE: f32 = 0.2;
const EMS_BESIDE_CODE_BLOCK: f32 = 0.8;
const EMS_ABOVE_AND_BELOW_CODE_BLOCK: f32 = 0.6;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Code {
    Inline,
    Block,
}

impl Code {
    fn of(element_name: &str, style: &Style) -> Option<Code> {
        if !CODE_ELEMENTS.contains(&element_name) {
            return None;
        }
        match style.display {
            Display::Block | Display::ListItem => {
                let has_code_font =
                    style.font_families.generic != Some(GenericFamily::Proportional);
                has_code_font.then_some(Code::Block)
            }
            _ => Some(Code::Inline),
        }
    }

    fn padding(self, font_size: Size) -> Sides<Length> {
        let (beside, above_and_below) = match self {
            Code::Inline => (EMS_BESIDE_INLINE_CODE, 0.0),
            Code::Block => (EMS_BESIDE_CODE_BLOCK, EMS_ABOVE_AND_BELOW_CODE_BLOCK),
        };
        Sides {
            top: above_and_below,
            right: beside,
            bottom: above_and_below,
            left: beside,
        }
        .map(|ems| (font_size * ems).into())
    }
}

impl Style {
    pub(super) fn with_code_ground(mut self, element_name: &str) -> Style {
        let Some(code) = Code::of(element_name, &self) else {
            return self;
        };
        let stands_on_code_ground = match self.code_around {
            None => false,
            Some(Code::Inline) => code == Code::Inline,
            Some(Code::Block) => true,
        };
        if stands_on_code_ground {
            return self;
        }
        self.code_around = Some(code);
        self.has_background_colour = true;
        self.padding = self.padding.or(code.padding(self.font_size));
        self
    }

    pub(super) fn with_code_font(mut self) -> Style {
        let families = &mut self.font_families;
        if self.code_around.is_some() && !families.names.is_empty() {
            families.generic.get_or_insert(GenericFamily::Monospace);
        }
        self
    }
}

impl Sides<Length> {
    fn or(self, other: Sides<Length>) -> Sides<Length> {
        let chosen = |length: Length, other: Length| match length.is_zero() {
            true => other,
            false => length,
        };
        Sides {
            top: chosen(self.top, other.top),
            right: chosen(self.right, other.right),
            bottom: chosen(self.bottom, other.bottom),
            left: chosen(self.left, other.left),
        }
    }
}
