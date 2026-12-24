use laid_out_book::Direction;

use crate::Key;
use crate::config::FontFamily;
use crate::jump_list::StepCount;
use crate::narrowed_rows::Narrowing;
use crate::search::Step;
use crate::setting::{Choice, after_first, around};

const FONTS_IN_SIGHT: usize = 3;
const FIRST_PLACE: usize = 0;

#[derive(Debug, Clone, Default)]
pub(crate) struct OfferedFonts {
    families: Vec<FontFamily>,
    font_where_book_sets_none: Option<&'static str>,
    narrowing: Option<Narrowing>,
}

fn place_in(families: &[&FontFamily], name: &str) -> Option<usize> {
    let lowercase = name.to_lowercase();
    families
        .iter()
        .position(|family| family.0.to_lowercase() == lowercase)
}

impl OfferedFonts {
    pub(crate) fn of(
        mut families: Vec<FontFamily>,
        font_where_book_sets_none: Option<&'static str>,
    ) -> OfferedFonts {
        families.sort_by_cached_key(|family| family.0.to_lowercase());
        OfferedFonts {
            families,
            font_where_book_sets_none,
            narrowing: None,
        }
    }

    fn place_nearest_to(&self, font_in_book: Option<&str>, families: &[&FontFamily]) -> usize {
        [font_in_book, self.font_where_book_sets_none]
            .into_iter()
            .flatten()
            .find_map(|name| place_in(families, name))
            .unwrap_or(FIRST_PLACE)
    }

    fn left_with<'a>(&'a self, picked: Option<&'a FontFamily>) -> Vec<&'a FontFamily> {
        let mut families: Vec<&FontFamily> = self.families.iter().collect();
        if let Some(picked) = picked
            && !families.contains(&picked)
        {
            let lowercase = picked.0.to_lowercase();
            let place = families.partition_point(|family| family.0.to_lowercase() < lowercase);
            families.insert(place, picked);
        }
        families.retain(|family| {
            self.narrowing
                .as_ref()
                .is_none_or(|narrowing| narrowing.leaves(&family.0))
        });
        families
    }

    pub(crate) fn in_sight(
        &self,
        picked: Option<&FontFamily>,
        font_in_book: Option<&str>,
    ) -> Vec<Choice> {
        let families = self.left_with(picked);
        let middle = match picked {
            Some(picked) => families.iter().position(|family| *family == picked),
            None => Some(self.place_nearest_to(font_in_book, &families)),
        };
        around(middle.unwrap_or(FIRST_PLACE), FONTS_IN_SIGHT, &families)
            .iter()
            .map(|family| Choice {
                name: family.0.clone(),
                is_chosen: Some(*family) == picked,
            })
            .collect()
    }

    pub(crate) fn after_step(
        &self,
        picked: Option<&FontFamily>,
        step: Step,
        font_in_book: Option<&str>,
    ) -> Option<FontFamily> {
        let families = self.left_with(picked);
        let place = picked.and_then(|picked| families.iter().position(|family| *family == picked));
        let StepCount(count) = step.count;
        let place_after_step = match (step.direction, place) {
            (Direction::Back, place) => place?.checked_sub(count)?,
            (Direction::Forward, Some(place)) => place.saturating_add(count),
            (Direction::Forward, None) => {
                let nearest = match picked {
                    Some(_) => FIRST_PLACE,
                    None => self.place_nearest_to(font_in_book, &families),
                };
                let StepCount(count) = after_first(step).count;
                nearest.saturating_add(count)
            }
        };
        families
            .get(place_after_step)
            .or(families.last())
            .copied()
            .or(picked)
            .cloned()
    }

    pub(crate) fn after_step_within(&self, picked: &FontFamily, step: Step) -> FontFamily {
        self.after_step(Some(picked), step, None)
            .or_else(|| self.left_with(Some(picked)).first().copied().cloned())
            .unwrap_or_else(|| picked.clone())
    }

    pub(crate) fn narrowing(&self) -> Option<&Narrowing> {
        self.narrowing.as_ref()
    }

    pub(crate) fn start_narrowing(&mut self) {
        self.narrowing = Some(Narrowing::started());
    }

    pub(crate) fn end_narrowing(&mut self) {
        self.narrowing = None;
    }

    pub(crate) fn takes_key_into_narrowing(&mut self, key: Key) -> bool {
        match &self.narrowing {
            Some(narrowing) if narrowing.is_being_typed => {
                self.narrowing = narrowing.after_key(key);
                true
            }
            _ => false,
        }
    }
}

#[cfg(test)]
mod tests;
