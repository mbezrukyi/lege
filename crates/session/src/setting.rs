use laid_out_book::Direction;
use layout::{CharacterWidths, LineHeights, Pixels};

use crate::config::{
    COLUMN_WIDTH_KEY, COLUMN_WIDTH_LIMITS, Limits, PICTURES_KEY, Settings, TEXT_SIZE_KEY,
    TEXT_SIZE_LIMITS, THEME_KEY, VERTICAL_MARGIN_KEY, VERTICAL_MARGIN_LIMITS,
};
use crate::jump_list::StepCount;
use crate::named_value::NamedValue;
use crate::search::Step;

const NUMBERS_IN_SIGHT: usize = 5;
const TEXT_SIZES: Numbers = Numbers {
    limits: TEXT_SIZE_LIMITS,
    distance: 2.0,
};
const COLUMN_WIDTHS: Numbers = Numbers {
    limits: COLUMN_WIDTH_LIMITS,
    distance: 1.0,
};
const VERTICAL_MARGINS: Numbers = Numbers {
    limits: VERTICAL_MARGIN_LIMITS,
    distance: 1.0,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Setting {
    TextSize,
    ColumnWidth,
    VerticalMargin,
    Theme,
    Pictures,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Choice {
    pub name: String,
    pub is_chosen: bool,
}

struct Numbers {
    limits: Limits,
    distance: f32,
}

impl Setting {
    pub(crate) fn name(self) -> &'static str {
        match self {
            Setting::TextSize => "Size",
            Setting::ColumnWidth => "Width",
            Setting::VerticalMargin => "Margin",
            Setting::Theme => "Theme",
            Setting::Pictures => "Pictures",
        }
    }

    pub(crate) fn key(self) -> &'static str {
        match self {
            Setting::TextSize => TEXT_SIZE_KEY,
            Setting::ColumnWidth => COLUMN_WIDTH_KEY,
            Setting::VerticalMargin => VERTICAL_MARGIN_KEY,
            Setting::Theme => THEME_KEY,
            Setting::Pictures => PICTURES_KEY,
        }
    }

    pub(crate) fn choices_in_sight(self, settings: &Settings) -> Vec<Choice> {
        match self {
            Setting::TextSize => TEXT_SIZES.in_sight_around(settings.text_size.0),
            Setting::ColumnWidth => COLUMN_WIDTHS.in_sight_around(settings.column_width.0 as f32),
            Setting::VerticalMargin => VERTICAL_MARGINS.in_sight_around(settings.vertical_margin.0),
            Setting::Theme => every_choice(settings.theme),
            Setting::Pictures => every_choice(settings.pictures),
        }
    }

    pub(crate) fn chosen_name(self, settings: &Settings) -> String {
        self.choices_in_sight(settings)
            .into_iter()
            .find(|choice| choice.is_chosen)
            .map(|choice| choice.name)
            .unwrap_or_default()
    }

    pub(crate) fn step(self, settings: &mut Settings, step: Step) {
        match self {
            Setting::TextSize => {
                settings.text_size = Pixels(TEXT_SIZES.after_step(settings.text_size.0, step));
            }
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
        }
    }

    pub(crate) fn reset(self, settings: &mut Settings) {
        let default = Settings::default();
        match self {
            Setting::TextSize => settings.text_size = default.text_size,
            Setting::ColumnWidth => settings.column_width = default.column_width,
            Setting::VerticalMargin => settings.vertical_margin = default.vertical_margin,
            Setting::Theme => settings.theme = default.theme,
            Setting::Pictures => settings.pictures = default.pictures,
        }
    }
}

fn every_choice<Value: NamedValue>(chosen: Value) -> Vec<Choice> {
    Value::ALL
        .iter()
        .map(|value| Choice {
            name: value.name().to_string(),
            is_chosen: *value == chosen,
        })
        .collect()
}

fn after_step<Value: NamedValue>(chosen: Value, step: Step) -> Value {
    let Step {
        direction,
        count: StepCount(count),
    } = step;
    let values = Value::ALL;
    let index = values
        .iter()
        .position(|value| *value == chosen)
        .unwrap_or_default();
    let index_after_step = match direction {
        Direction::Forward => index.saturating_add(count).min(values.len() - 1),
        Direction::Back => index.saturating_sub(count),
    };
    values[index_after_step]
}

impl Numbers {
    fn at(&self, index: f32) -> f32 {
        (self.limits.least + index * self.distance).clamp(self.limits.least, self.limits.most)
    }

    fn index_of(&self, number: f32) -> f32 {
        (number - self.limits.least) / self.distance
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

    fn in_sight_around(&self, chosen: f32) -> Vec<Choice> {
        let last_index = self.index_of(self.limits.most) as usize;
        let mut numbers: Vec<f32> = (0..=last_index)
            .map(|index| self.at(index as f32))
            .collect();
        let place = numbers.partition_point(|number| *number < chosen);
        if numbers.get(place) != Some(&chosen) {
            numbers.insert(place, chosen);
        }
        let first_in_sight = place
            .saturating_sub(NUMBERS_IN_SIGHT / 2)
            .min(numbers.len().saturating_sub(NUMBERS_IN_SIGHT));
        numbers
            .iter()
            .skip(first_in_sight)
            .take(NUMBERS_IN_SIGHT)
            .map(|number| Choice {
                name: number.to_string(),
                is_chosen: *number == chosen,
            })
            .collect()
    }
}

#[cfg(test)]
mod tests;
