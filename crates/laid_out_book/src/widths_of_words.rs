use std::collections::HashMap;
use std::ops::Range;
use std::sync::{PoisonError, RwLock};

use layout::{Measurer, Pixels, TextStyle, Typeface};

use crate::{FontFamiliesOfThePage, SettingsOfTheLayout};

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
struct LookOfAWord {
    bits_of_the_size: u32,
    is_italic: bool,
    is_bold: bool,
    typeface: Typeface,
}

impl LookOfAWord {
    fn of(style: TextStyle) -> LookOfAWord {
        LookOfAWord {
            bits_of_the_size: style.size.0.to_bits(),
            is_italic: style.is_italic,
            is_bold: style.is_bold,
            typeface: style.typeface,
        }
    }
}

#[derive(PartialEq)]
struct WhatWidthsDependOn {
    fonts: FontFamiliesOfThePage,
    text_size: Pixels,
}

impl WhatWidthsDependOn {
    fn of(settings: &SettingsOfTheLayout) -> WhatWidthsDependOn {
        WhatWidthsDependOn {
            fonts: settings.fonts.clone(),
            text_size: settings.text_size,
        }
    }
}

pub(crate) struct WidthsOfWords {
    measured_with: WhatWidthsDependOn,
    widths_of_each_look: RwLock<HashMap<LookOfAWord, HashMap<Box<str>, Pixels>>>,
}

impl WidthsOfWords {
    pub(crate) fn none_yet_for(settings: &SettingsOfTheLayout) -> WidthsOfWords {
        WidthsOfWords {
            measured_with: WhatWidthsDependOn::of(settings),
            widths_of_each_look: RwLock::default(),
        }
    }

    pub(crate) fn remembering<'work>(
        &'work self,
        measurer: &'work dyn Measurer,
    ) -> MeasurerThatRemembers<'work> {
        MeasurerThatRemembers {
            widths: self,
            measurer,
        }
    }

    pub(crate) fn hold_for(&self, settings: &SettingsOfTheLayout) -> bool {
        self.measured_with == WhatWidthsDependOn::of(settings)
    }

    fn remembered(&self, text: &str, look: LookOfAWord) -> Option<Pixels> {
        self.widths_of_each_look
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .get(&look)?
            .get(text)
            .copied()
    }

    fn remember(&self, text: &str, look: LookOfAWord, width: Pixels) {
        self.widths_of_each_look
            .write()
            .unwrap_or_else(PoisonError::into_inner)
            .entry(look)
            .or_default()
            .insert(Box::from(text), width);
    }
}

pub(crate) struct MeasurerThatRemembers<'work> {
    widths: &'work WidthsOfWords,
    measurer: &'work dyn Measurer,
}

impl Measurer for MeasurerThatRemembers<'_> {
    fn width_of(&self, text: &str, style: TextStyle) -> Pixels {
        let look = LookOfAWord::of(style);
        if let Some(width) = self.widths.remembered(text, look) {
            return width;
        }
        let width = self.measurer.width_of(text, style);
        self.widths.remember(text, look, width);
        width
    }

    fn edges_of_characters(
        &self,
        text: &str,
        style: TextStyle,
        characters_of_the_text: Range<usize>,
    ) -> Range<Pixels> {
        self.measurer
            .edges_of_characters(text, style, characters_of_the_text)
    }
}
