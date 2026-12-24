use std::ops::RangeInclusive;

use laid_out_book::Direction;
use layout::{CharacterWidths, LineHeights, LineSpacing, ParagraphAlignment, Pixels};

use crate::InterfaceScale;
use crate::book_look::BookLook;
use crate::config::{
    ALIGNMENT_KEY, CODE_FONT_KEY, COLUMN_WIDTH_KEY, COLUMN_WIDTH_LIMITS, DEFAULT_LINE_SPACING,
    INTERFACE_FONT_KEY, INTERFACE_SCALE_KEY, INTERFACE_SCALE_LIMITS, LINE_SPACING_KEY,
    LINE_SPACING_LIMITS, LONG_WORDS_KEY, PICTURES_KEY, READING_FONT_KEY, Settings, TEXT_SIZE_KEY,
    TEXT_SIZE_LIMITS, THEME_KEY, VERTICAL_MARGIN_KEY, VERTICAL_MARGIN_LIMITS,
};
use crate::jump_list::StepCount;
use crate::named_value::NamedValue;
use crate::offered_fonts::OfferedFonts;
use crate::search::Step;

const NUMBERS_IN_SIGHT: usize = 5;
const HUNDREDTHS_IN_ONE: f32 = 100.0;
const INDEX_BETWEEN_TWO: f32 = 0.5;
const BOOK_CHOICE_NAME: &str = "the book’s";
const TEXT_SIZES: Numbers = Numbers::Evenly {
    limits: TEXT_SIZE_LIMITS,
    distance: 2.0,
};
const LINE_SPACINGS: Numbers = Numbers::Evenly {
    limits: LINE_SPACING_LIMITS,
    distance: 0.05,
};
const COLUMN_WIDTHS: Numbers = Numbers::Evenly {
    limits: COLUMN_WIDTH_LIMITS,
    distance: 1.0,
};
const VERTICAL_MARGINS: Numbers = Numbers::Evenly {
    limits: VERTICAL_MARGIN_LIMITS,
    distance: 1.0,
};

const INTERFACE_SCALES: Numbers = Numbers::Listed(&[
    *INTERFACE_SCALE_LIMITS.start(),
    90.0,
    100.0,
    110.0,
    125.0,
    150.0,
    175.0,
    *INTERFACE_SCALE_LIMITS.end(),
]);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Setting {
    ReadingFont,
    TextSize,
    CodeFont,
    LineSpacing,
    Alignment,
    LongWords,
    ColumnWidth,
    VerticalMargin,
    Theme,
    Pictures,
    InterfaceFont,
    InterfaceScale,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Choice {
    pub name: String,
    pub is_chosen: bool,
}

#[derive(Debug, Clone, Default)]
pub(crate) struct Offer {
    pub(crate) book_look: BookLook,
    pub(crate) reading_fonts: OfferedFonts,
    pub(crate) code_fonts: OfferedFonts,
    pub(crate) interface_fonts: OfferedFonts,
}

enum Numbers {
    Evenly {
        limits: RangeInclusive<f32>,
        distance: f32,
    },
    Listed(&'static [f32]),
}

impl Setting {
    pub(crate) fn name(self) -> &'static str {
        match self {
            Setting::ReadingFont | Setting::InterfaceFont => "Font",
            Setting::TextSize => "Size",
            Setting::CodeFont => "Code font",
            Setting::LineSpacing => "Spacing",
            Setting::Alignment => "Alignment",
            Setting::LongWords => "Long words",
            Setting::ColumnWidth => "Width",
            Setting::VerticalMargin => "Margin",
            Setting::Theme => "Theme",
            Setting::Pictures => "Pictures",
            Setting::InterfaceScale => "Scale",
        }
    }

    pub(crate) fn key(self) -> &'static str {
        match self {
            Setting::ReadingFont => READING_FONT_KEY,
            Setting::TextSize => TEXT_SIZE_KEY,
            Setting::CodeFont => CODE_FONT_KEY,
            Setting::LineSpacing => LINE_SPACING_KEY,
            Setting::Alignment => ALIGNMENT_KEY,
            Setting::LongWords => LONG_WORDS_KEY,
            Setting::ColumnWidth => COLUMN_WIDTH_KEY,
            Setting::VerticalMargin => VERTICAL_MARGIN_KEY,
            Setting::Theme => THEME_KEY,
            Setting::Pictures => PICTURES_KEY,
            Setting::InterfaceFont => INTERFACE_FONT_KEY,
            Setting::InterfaceScale => INTERFACE_SCALE_KEY,
        }
    }

    pub(crate) fn book_choice(self, settings: &Settings) -> Option<Choice> {
        let is_chosen = match self {
            Setting::ReadingFont => settings.picked_reading_font.is_none(),
            Setting::CodeFont => settings.picked_code_font.is_none(),
            Setting::LineSpacing => {
                matches!(settings.line_spacing, LineSpacing::WhereBookSetsNone(_))
            }
            Setting::Alignment => settings.picked_alignment.is_none(),
            Setting::TextSize
            | Setting::LongWords
            | Setting::ColumnWidth
            | Setting::VerticalMargin
            | Setting::Theme
            | Setting::Pictures
            | Setting::InterfaceFont
            | Setting::InterfaceScale => return None,
        };
        Some(Choice {
            name: BOOK_CHOICE_NAME.to_string(),
            is_chosen,
        })
    }

    pub(crate) fn choices_in_sight(self, settings: &Settings, offer: &Offer) -> Vec<Choice> {
        match self {
            Setting::ReadingFont => offer.reading_fonts.in_sight(
                settings.picked_reading_font.as_ref(),
                offer.book_look.reading_font.as_deref(),
            ),
            Setting::TextSize => TEXT_SIZES.choices_around(settings.text_size.0),
            Setting::CodeFont => offer.code_fonts.in_sight(
                settings.picked_code_font.as_ref(),
                offer.book_look.code_font.as_deref(),
            ),
            Setting::LineSpacing => match settings.line_spacing {
                LineSpacing::WhereBookSetsNone(_) => {
                    let nearest = LINE_SPACINGS.nearest_to(offer.book_look.line_spacing);
                    let choices = LINE_SPACINGS.choices_around(nearest).into_iter();
                    choices.map(Choice::not_chosen).collect()
                }
                LineSpacing::InEveryBook(factor) => LINE_SPACINGS.choices_around(factor),
            },
            Setting::Alignment => every_choice(settings.picked_alignment),
            Setting::LongWords => every_choice(Some(settings.long_words)),
            Setting::ColumnWidth => COLUMN_WIDTHS.choices_around(settings.column_width.0 as f32),
            Setting::VerticalMargin => VERTICAL_MARGINS.choices_around(settings.vertical_margin.0),
            Setting::Theme => every_choice(Some(settings.theme)),
            Setting::Pictures => every_choice(Some(settings.pictures)),
            Setting::InterfaceFont => offer
                .interface_fonts
                .in_sight(Some(&settings.interface_font), None),
            Setting::InterfaceScale => INTERFACE_SCALES.choices_around(settings.interface_scale.0),
        }
    }

    pub(crate) fn chosen_name(self, settings: &Settings) -> String {
        self.choices_in_sight(settings, &Offer::default())
            .into_iter()
            .find(|choice| choice.is_chosen)
            .map(|choice| choice.name)
            .unwrap_or_default()
    }

    pub(crate) fn step(self, settings: &mut Settings, step: Step, offer: &Offer) {
        match self {
            Setting::ReadingFont => {
                settings.picked_reading_font = offer.reading_fonts.after_step(
                    settings.picked_reading_font.as_ref(),
                    step,
                    offer.book_look.reading_font.as_deref(),
                );
            }
            Setting::TextSize => {
                settings.text_size = Pixels(TEXT_SIZES.after_step(settings.text_size.0, step));
            }
            Setting::CodeFont => {
                settings.picked_code_font = offer.code_fonts.after_step(
                    settings.picked_code_font.as_ref(),
                    step,
                    offer.book_look.code_font.as_deref(),
                );
            }
            Setting::LineSpacing => {
                settings.line_spacing =
                    line_spacing_after_step(settings.line_spacing, step, &offer.book_look);
            }
            Setting::Alignment => {
                settings.picked_alignment =
                    alignment_after_step(settings.picked_alignment, step, &offer.book_look);
            }
            Setting::LongWords => settings.long_words = after_step(settings.long_words, step),
            Setting::ColumnWidth => {
                let width = COLUMN_WIDTHS.after_step(settings.column_width.0 as f32, step);
                settings.column_width = CharacterWidths(width as usize);
            }
            Setting::VerticalMargin => {
                let margin = VERTICAL_MARGINS.after_step(settings.vertical_margin.0, step);
                settings.vertical_margin = LineHeights(margin);
            }
            Setting::Theme => settings.theme = after_step(settings.theme, step),
            Setting::Pictures => settings.pictures = after_step(settings.pictures, step),
            Setting::InterfaceFont => {
                settings.interface_font = offer
                    .interface_fonts
                    .after_step_within(&settings.interface_font, step);
            }
            Setting::InterfaceScale => {
                let scale = INTERFACE_SCALES.after_step(settings.interface_scale.0, step);
                settings.interface_scale = InterfaceScale(scale);
            }
        }
    }

    pub(crate) fn reset(self, settings: &mut Settings) {
        let default = Settings::default();
        match self {
            Setting::ReadingFont => settings.picked_reading_font = default.picked_reading_font,
            Setting::TextSize => settings.text_size = default.text_size,
            Setting::CodeFont => settings.picked_code_font = default.picked_code_font,
            Setting::LineSpacing => settings.line_spacing = default.line_spacing,
            Setting::Alignment => settings.picked_alignment = default.picked_alignment,
            Setting::LongWords => settings.long_words = default.long_words,
            Setting::ColumnWidth => settings.column_width = default.column_width,
            Setting::VerticalMargin => settings.vertical_margin = default.vertical_margin,
            Setting::Theme => settings.theme = default.theme,
            Setting::Pictures => settings.pictures = default.pictures,
            Setting::InterfaceFont => settings.interface_font = default.interface_font,
            Setting::InterfaceScale => settings.interface_scale = default.interface_scale,
        }
    }
}

impl Offer {
    pub(crate) fn fonts_of(&self, setting: Setting) -> Option<&OfferedFonts> {
        match setting {
            Setting::ReadingFont => Some(&self.reading_fonts),
            Setting::CodeFont => Some(&self.code_fonts),
            Setting::InterfaceFont => Some(&self.interface_fonts),
            _ => None,
        }
    }

    pub(crate) fn fonts_to_change_of(&mut self, setting: Setting) -> Option<&mut OfferedFonts> {
        match setting {
            Setting::ReadingFont => Some(&mut self.reading_fonts),
            Setting::CodeFont => Some(&mut self.code_fonts),
            Setting::InterfaceFont => Some(&mut self.interface_fonts),
            _ => None,
        }
    }
}

impl Choice {
    fn not_chosen(self) -> Choice {
        Choice {
            is_chosen: false,
            ..self
        }
    }
}

fn line_spacing_after_step(chosen: LineSpacing, step: Step, book_look: &BookLook) -> LineSpacing {
    let StepCount(count) = step.count;
    match (chosen, step.direction) {
        (LineSpacing::WhereBookSetsNone(_), Direction::Back) => chosen,
        (LineSpacing::WhereBookSetsNone(_), Direction::Forward) => {
            let nearest = LINE_SPACINGS.nearest_to(book_look.line_spacing);
            LineSpacing::InEveryBook(LINE_SPACINGS.after_step(nearest, after_first(step)))
        }
        (LineSpacing::InEveryBook(factor), Direction::Back)
            if LINE_SPACINGS.index_of(factor).ceil() < count as f32 =>
        {
            DEFAULT_LINE_SPACING
        }
        (LineSpacing::InEveryBook(factor), _) => {
            LineSpacing::InEveryBook(LINE_SPACINGS.after_step(factor, step))
        }
    }
}

fn alignment_after_step(
    picked: Option<ParagraphAlignment>,
    step: Step,
    book_look: &BookLook,
) -> Option<ParagraphAlignment> {
    let StepCount(count) = step.count;
    match (picked, step.direction) {
        (None, Direction::Back) => None,
        (None, Direction::Forward) => Some(after_step(book_look.alignment, after_first(step))),
        (Some(alignment), Direction::Back) if index_of(alignment) < count => None,
        (Some(alignment), _) => Some(after_step(alignment, step)),
    }
}

pub(crate) fn after_first(step: Step) -> Step {
    let StepCount(count) = step.count;
    Step {
        count: StepCount(count.saturating_sub(1)),
        ..step
    }
}

pub(crate) fn around<Value>(place: usize, count: usize, values: &[Value]) -> &[Value] {
    let count = count.min(values.len());
    let first = place.saturating_sub(count / 2).min(values.len() - count);
    &values[first..first + count]
}

fn rounded_to_hundredths(number: f32) -> f32 {
    (number * HUNDREDTHS_IN_ONE).round() / HUNDREDTHS_IN_ONE
}

fn every_choice<Value: NamedValue>(chosen: Option<Value>) -> Vec<Choice> {
    Value::ALL
        .iter()
        .map(|value| Choice {
            name: value.name().to_string(),
            is_chosen: Some(*value) == chosen,
        })
        .collect()
}

fn index_of<Value: NamedValue>(value: Value) -> usize {
    let mut values = Value::ALL.iter();
    values.position(|other| *other == value).unwrap_or_default()
}

fn after_step<Value: NamedValue>(chosen: Value, step: Step) -> Value {
    let Step {
        direction,
        count: StepCount(count),
    } = step;
    let values = Value::ALL;
    let index = index_of(chosen);
    let index_after_step = match direction {
        Direction::Forward => index.saturating_add(count).min(values.len() - 1),
        Direction::Back => index.saturating_sub(count),
    };
    values[index_after_step]
}

impl Numbers {
    fn at(&self, index: f32) -> f32 {
        match self {
            Numbers::Evenly { limits, distance } => {
                rounded_to_hundredths(limits.start() + index * distance)
                    .clamp(*limits.start(), *limits.end())
            }
            Numbers::Listed(numbers) => numbers[(index as usize).min(numbers.len() - 1)],
        }
    }

    fn index_of(&self, number: f32) -> f32 {
        match self {
            Numbers::Evenly { limits, distance } => {
                rounded_to_hundredths((number - limits.start()) / distance)
            }
            Numbers::Listed(numbers) => {
                let place = numbers.partition_point(|listed| *listed < number);
                match numbers.get(place) == Some(&number) {
                    true => place as f32,
                    false => place as f32 - INDEX_BETWEEN_TWO,
                }
            }
        }
    }

    fn last_index(&self) -> usize {
        match self {
            Numbers::Evenly { limits, .. } => self.index_of(*limits.end()) as usize,
            Numbers::Listed(numbers) => numbers.len() - 1,
        }
    }

    fn nearest_to(&self, number: f32) -> f32 {
        self.at(self.index_of(number).round())
    }

    fn after_step(&self, number: f32, step: Step) -> f32 {
        let Step {
            direction,
            count: StepCount(count),
        } = step;
        let index = self.index_of(number);
        self.at(match direction {
            Direction::Forward => index.floor() + count as f32,
            Direction::Back => index.ceil() - count as f32,
        })
    }

    fn choices_around(&self, chosen: f32) -> Vec<Choice> {
        let mut numbers: Vec<f32> = (0..=self.last_index())
            .map(|index| self.at(index as f32))
            .collect();
        let place = numbers.partition_point(|number| *number < chosen);
        if numbers.get(place) != Some(&chosen) {
            numbers.insert(place, chosen);
        }
        around(place, NUMBERS_IN_SIGHT, &numbers)
            .iter()
            .map(|number| Choice {
                name: number.to_string(),
                is_chosen: *number == chosen,
            })
            .collect()
    }
}

#[cfg(test)]
mod tests;
