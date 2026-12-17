use std::fmt;

use serde::{Deserialize, Serialize};

pub(crate) const WORDS_FOR_WRONG_PERCENT: &str = "a percent is a number from 0 to 100";
const SIGN: char = '%';

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default, Serialize, Deserialize)]
#[serde(try_from = "usize", into = "usize")]
pub struct Percent(usize);

impl Percent {
    pub const ZERO: Percent = Percent(0);
    pub const WHOLE: Percent = Percent(100);

    pub fn of(number: usize) -> Option<Percent> {
        (number <= Percent::WHOLE.0).then_some(Percent(number))
    }

    pub fn share(self) -> f32 {
        self.0 as f32 / Percent::WHOLE.0 as f32
    }

    pub(crate) fn from_part(part: usize, whole: usize) -> Percent {
        (part.min(whole) * Percent::WHOLE.0)
            .checked_div(whole)
            .map_or(Percent::ZERO, Percent)
    }

    pub(crate) fn part_of(self, whole: usize) -> usize {
        whole * self.0 / Percent::WHOLE.0
    }
}

impl TryFrom<usize> for Percent {
    type Error = &'static str;

    fn try_from(number: usize) -> Result<Percent, &'static str> {
        Percent::of(number).ok_or(WORDS_FOR_WRONG_PERCENT)
    }
}

impl From<Percent> for usize {
    fn from(percent: Percent) -> usize {
        percent.0
    }
}

impl fmt::Display for Percent {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}{SIGN}", self.0)
    }
}

#[cfg(test)]
mod tests;
