use laid_out_book::Direction;
use layout::Pixels;

use crate::config::{Limits, Settings, TEXT_SIZE_LIMITS};
use crate::jump_list::StepCount;
use crate::search::Step;

const NUMBERS_IN_SIGHT: usize = 5;
const TEXT_SIZES: Numbers = Numbers {
    limits: TEXT_SIZE_LIMITS,
    distance: 2.0,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Setting {
    TextSize,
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
        }
    }

    pub(crate) fn choices_in_sight(self, settings: &Settings) -> Vec<Choice> {
        match self {
            Setting::TextSize => TEXT_SIZES.in_sight_around(settings.text_size.0),
        }
    }

    pub(crate) fn step(self, settings: &mut Settings, step: Step) {
        match self {
            Setting::TextSize => {
                settings.text_size = Pixels(TEXT_SIZES.after_step(settings.text_size.0, step));
            }
        }
    }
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
